//! Exchanges messages with a server over a WebSocket.

use std::{future::pending, time::Duration};

use bytes::Bytes;
use futures_util::{SinkExt, Stream, StreamExt};
use reqwest::{
    StatusCode, Upgraded, Url,
    header::{
        CONNECTION, HeaderName, HeaderValue, ORIGIN, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY,
        SEC_WEBSOCKET_PROTOCOL, SEC_WEBSOCKET_VERSION, UPGRADE,
    },
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::AbortHandle,
    time::{sleep, timeout},
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        self,
        handshake::{client::generate_key, derive_accept_key},
        protocol::{CloseFrame, Role, WebSocketConfig, frame::coding::CloseCode},
    },
};

use crate::{Error, to_headers};

/// How long the server has to agree to close.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a reason for closing can be, in bytes.
const MAX_REASON: usize = 123;

/// Large enough for anything sensible, so that a server can't fill the memory.
const MAX_MESSAGE_SIZE: usize = 64 * 1024 * 1024;

/// What JavaScript is told when a server closes without a code, and when there was
/// no proper end.
const NO_CODE: u16 = 1005;
const NO_CLOSE: u16 = 1006;

#[derive(Debug, Clone, Default)]
pub struct SocketRequest {
    pub url: String,
    /// Ways to use the socket that the app knows. The server picks one.
    pub protocols: Vec<String>,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Text(String),
    Binary(Bytes),
    /// The server only answers the connection, not the app.
    Ping,
}

/// What happens to a socket. `Closed` or `Failed` is last.
#[derive(Debug, Clone, PartialEq)]
pub enum SocketEvent {
    /// Messages can be sent from now on.
    Opened {
        /// The one that the server picked, or empty.
        protocol: String,
    },
    Text(String),
    Binary(Bytes),
    Closed {
        code: u16,
        reason: String,
    },
    Failed(Error),
}

/// An open socket. Dropping this ends the connection at once.
#[must_use]
pub struct Socket {
    commands: UnboundedSender<Command>,
    task: AbortHandle,
}

enum Command {
    Send(Message),
    Close { code: u16, reason: String },
}

impl Socket {
    pub(crate) fn new(
        client: reqwest::Client,
        runtime: &tokio::runtime::Runtime,
        request: SocketRequest,
        mut on_event: impl FnMut(SocketEvent) + Send + 'static,
    ) -> Self {
        let (commands, mut received) = unbounded_channel();
        let task = runtime.spawn(async move {
            let last = match run(&client, request, &mut received, &mut on_event).await {
                Ok((code, reason)) => SocketEvent::Closed { code, reason },
                Err(error) => SocketEvent::Failed(error),
            };
            on_event(last);
        });
        Self {
            commands,
            task: task.abort_handle(),
        }
    }

    /// Does nothing once the socket is closed. The order is kept.
    pub fn send(&self, message: Message) {
        let _ = self.commands.send(Command::Send(message));
    }

    /// Closes it once everything has been sent, and says why to the server. If it
    /// isn't open yet, it fails.
    pub fn close(&self, code: u16, reason: String) {
        let _ = self.commands.send(Command::Close { code, reason });
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Returns why it was closed.
async fn run(
    client: &reqwest::Client,
    request: SocketRequest,
    commands: &mut UnboundedReceiver<Command>,
    on_event: &mut impl FnMut(SocketEvent),
) -> Result<(u16, String), Error> {
    let (connection, protocol) = tokio::select! {
        connected = connect(client, request) => connected?,
        _ = commands.recv() => {
            return Err(Error::Other("closed before it was connected".to_owned()));
        }
    };
    on_event(SocketEvent::Opened { protocol });
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_SIZE))
        .max_frame_size(Some(MAX_MESSAGE_SIZE));
    let socket = WebSocketStream::from_raw_socket(connection, Role::Client, Some(config)).await;
    let (mut sink, mut stream) = socket.split();
    let mut is_closing = false;
    let end = tokio::select! {
        end = receive(&mut stream, on_event) => end,
        end = send(&mut sink, commands, &mut is_closing) => end,
    };
    match end {
        // Nothing more was wanted from the server.
        Err(_) if is_closing => Ok((NO_CLOSE, String::new())),
        end => end,
    }
}

/// Asks a server to turn a request into a socket, like RFC 6455 says. Returns the
/// protocol it picked too.
async fn connect(
    client: &reqwest::Client,
    request: SocketRequest,
) -> Result<(Upgraded, String), Error> {
    let url = to_http(&request.url)?;
    let mut headers = to_headers(&request.headers)?;
    let key = generate_key();
    let to_value = |text: &str| {
        HeaderValue::from_str(text)
            .map_err(|_| Error::Other(format!("`{text}` has characters it can't have")))
    };
    // Servers can refuse a socket that has none, since browsers always say it.
    if !headers.contains_key(ORIGIN) {
        headers.insert(ORIGIN, to_value(&url.origin().ascii_serialization())?);
    }
    headers.insert(CONNECTION, HeaderValue::from_static("Upgrade"));
    headers.insert(UPGRADE, HeaderValue::from_static("websocket"));
    headers.insert(SEC_WEBSOCKET_VERSION, HeaderValue::from_static("13"));
    headers.insert(SEC_WEBSOCKET_KEY, to_value(&key)?);
    if !request.protocols.is_empty() {
        let protocols = to_value(&request.protocols.join(", "))?;
        headers.insert(SEC_WEBSOCKET_PROTOCOL, protocols);
    }

    let response = client.get(url).headers(headers).send().await?;
    if response.status() != StatusCode::SWITCHING_PROTOCOLS {
        let status = response.status();
        return Err(Error::Other(format!(
            "the server didn't open a WebSocket, but answered {status}"
        )));
    }
    let header = |name: HeaderName| response.headers().get(name)?.to_str().ok();
    if header(SEC_WEBSOCKET_ACCEPT) != Some(&*derive_accept_key(key.as_bytes())) {
        return Err(Error::Other("the server isn't a WebSocket one".to_owned()));
    }
    let protocol = header(SEC_WEBSOCKET_PROTOCOL)
        .unwrap_or_default()
        .to_owned();
    if !protocol.is_empty() && !request.protocols.contains(&protocol) {
        return Err(Error::Other(format!(
            "the server picked the protocol `{protocol}`, which wasn't offered"
        )));
    }
    Ok((response.upgrade().await?, protocol))
}

/// The address of the request that a socket starts as. It's also what cookies are
/// kept for.
fn to_http(url: &str) -> Result<Url, Error> {
    let mut url = Url::parse(url).map_err(|error| Error::Other(error.to_string()))?;
    let scheme = match url.scheme() {
        "ws" | "http" => "http",
        "wss" | "https" => "https",
        other => {
            return Err(Error::Other(format!(
                "WebSockets have `ws:` or `wss:` addresses, not `{other}:`"
            )));
        }
    };
    url.set_scheme(scheme)
        .expect("these can replace each other");
    Ok(url)
}

/// Passes on messages until the server closes the socket, and returns why it did.
async fn receive(
    stream: &mut (impl Stream<Item = tungstenite::Result<tungstenite::Message>> + Unpin),
    on_event: &mut impl FnMut(SocketEvent),
) -> Result<(u16, String), Error> {
    while let Some(message) = stream.next().await {
        match message.map_err(to_error)? {
            tungstenite::Message::Text(text) => {
                on_event(SocketEvent::Text(text.as_str().to_owned()));
            }
            tungstenite::Message::Binary(data) => on_event(SocketEvent::Binary(data)),
            tungstenite::Message::Close(frame) => {
                // This also sends the answer. Then the server disconnects.
                let _ = timeout(CLOSE_TIMEOUT, async {
                    while let Some(Ok(_)) = stream.next().await {}
                })
                .await;
                return Ok(frame.map_or((NO_CODE, String::new()), |frame| {
                    (frame.code.into(), frame.reason.as_str().to_owned())
                }));
            }
            // Pings are answered already.
            _ => {}
        }
    }
    Err(to_error(tungstenite::Error::ConnectionClosed))
}

/// Sends what the app wants until it closes the socket and the server doesn't react.
async fn send(
    sink: &mut (impl SinkExt<tungstenite::Message> + Unpin),
    commands: &mut UnboundedReceiver<Command>,
    is_closing: &mut bool,
) -> Result<(u16, String), Error> {
    while let Some(command) = commands.recv().await {
        let message = match command {
            Command::Send(Message::Text(text)) => tungstenite::Message::Text(text.into()),
            Command::Send(Message::Binary(data)) => tungstenite::Message::Binary(data),
            Command::Send(Message::Ping) => tungstenite::Message::Ping(Bytes::new()),
            Command::Close { code, reason } => {
                let code = to_code(code)?;
                if reason.len() > MAX_REASON {
                    return Err(Error::Other(format!(
                        "the reason for closing is longer than {MAX_REASON} bytes"
                    )));
                }
                *is_closing = true;
                let frame = CloseFrame {
                    code,
                    reason: reason.into(),
                };
                let _ = sink.send(tungstenite::Message::Close(Some(frame))).await;
                sleep(CLOSE_TIMEOUT).await;
                return Ok((NO_CLOSE, String::new()));
            }
        };
        if sink.send(message).await.is_err() {
            break;
        }
    }
    // Receiving finds out why.
    pending().await
}

fn to_code(code: u16) -> Result<CloseCode, Error> {
    let converted = CloseCode::from(code);
    if converted.is_allowed() {
        Ok(converted)
    } else {
        Err(Error::Other(format!(
            "a socket can't be closed with {code}"
        )))
    }
}

fn to_error(error: tungstenite::Error) -> Error {
    use tungstenite::{Error as Socket, error::ProtocolError};
    Error::Other(match error {
        Socket::ConnectionClosed
        | Socket::AlreadyClosed
        | Socket::Protocol(ProtocolError::ResetWithoutClosingHandshake) => {
            "the connection was lost".to_owned()
        }
        error => error.to_string(),
    })
}
