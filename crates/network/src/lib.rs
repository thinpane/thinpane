//! Sends HTTP requests and opens WebSockets, on a thread of its own.

mod body;
mod cookies;
mod socket;

use std::{
    error::Error as _,
    fmt, io,
    pin::pin,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use bytes::Bytes;
use reqwest::{
    Method, StatusCode, Url,
    header::{
        AUTHORIZATION, CONTENT_LENGTH, COOKIE, HeaderMap, HeaderName, HeaderValue, LOCATION,
        PROXY_AUTHORIZATION,
    },
    redirect::Policy,
};
use tokio::{
    runtime::{Builder, Runtime},
    task::AbortHandle,
};

use crate::cookies::Cookies;
pub use crate::{
    body::Body,
    socket::{Message, Socket, SocketEvent, SocketRequest},
};

/// As many as browsers follow.
const MAX_REDIRECTS: usize = 20;

/// Some servers refuse requests without one.
const USER_AGENT: &str = concat!("Thinpane/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
    /// For all of it, until the last byte of the response.
    pub timeout: Option<Duration>,
    /// Whether it sends the cookies that were set before, and keeps new ones.
    pub uses_cookies: bool,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".to_owned(),
            url: url.into(),
            headers: Vec::new(),
            body: Body::default(),
            timeout: None,
            uses_cookies: true,
        }
    }
}

/// What happens to a request. While it sends a body there's `Sent`. Then comes
/// `Response`, then the `Data`, and `Done` is last. `Failed` can come at any point,
/// and nothing follows it.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// How many bytes of the body the connection has taken. It only goes up, also
    /// when a redirect wants the body again.
    Sent {
        sent: u64,
        total: u64,
    },
    Response(Response),
    /// The next part of the body, decompressed.
    Data(Bytes),
    Done,
    Failed(Error),
}

/// The start of a response. It can also say that something went wrong, like 404.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub status: u16,
    /// Where the redirects led.
    pub url: String,
    /// The names are in lowercase, and can repeat.
    pub headers: Vec<(String, String)>,
    /// How many bytes of data there will be, if that's known.
    pub length: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    TimedOut,
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::TimedOut => f.write_str("the request timed out"),
            Self::Other(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            return Self::TimedOut;
        }
        // The address can have secrets in it, and errors end up in logs.
        let error = error.without_url();
        // Only the last ones say what really happened.
        let mut reason = error.to_string();
        let mut source = error.source();
        while let Some(error) = source {
            reason = format!("{reason}: {error}");
            source = error.source();
        }
        Self::Other(reason)
    }
}

/// Sends requests. They share connections and cookies, and WebSockets the cookies.
#[derive(Default)]
pub struct Client {
    /// Starts with the first request.
    running: OnceLock<Running>,
    cookies: Arc<Cookies>,
}

struct Running {
    /// Only empty while it's dropped.
    runtime: Option<Runtime>,
    with_cookies: reqwest::Client,
    without_cookies: reqwest::Client,
    /// Few apps have any.
    for_sockets: OnceLock<reqwest::Client>,
}

impl Client {
    /// `on_event` is called on another thread, and has to be quick: all other
    /// requests wait for it.
    pub fn send(
        &self,
        request: Request,
        mut on_event: impl FnMut(Event) + Send + 'static,
    ) -> Sending {
        let running = self.running.get_or_init(|| Running::start(&self.cookies));
        let client = if request.uses_cookies {
            &running.with_cookies
        } else {
            &running.without_cookies
        };
        let client = client.clone();
        let task = running.runtime().spawn(async move {
            let last = match send(&client, request, &mut on_event).await {
                Ok(()) => Event::Done,
                Err(error) => Event::Failed(error),
            };
            on_event(last);
        });
        Sending(task.abort_handle())
    }

    /// Opens a WebSocket. `on_event` is the same as for [`Client::send`].
    pub fn connect(
        &self,
        request: SocketRequest,
        on_event: impl FnMut(SocketEvent) + Send + 'static,
    ) -> Socket {
        let running = self.running.get_or_init(|| Running::start(&self.cookies));
        let client = running.for_sockets.get_or_init(|| {
            let builder = reqwest::Client::builder()
                .cookie_provider(self.cookies.clone())
                // Only this version of HTTP can turn into a socket.
                .http1_only();
            // Browsers don't follow redirects here.
            build(builder, Policy::none())
        });
        Socket::new(client.clone(), running.runtime(), request, on_event)
    }

    /// Forgets all cookies. Returns whether there were any.
    pub fn clear_cookies(&self) -> bool {
        self.cookies.clear()
    }
}

impl Running {
    fn start(cookies: &Arc<Cookies>) -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("network")
            .enable_all()
            .build()
            .expect("failed to start a thread");
        let redirects = || Policy::limited(MAX_REDIRECTS);
        Self {
            runtime: Some(runtime),
            with_cookies: build(
                reqwest::Client::builder().cookie_provider(cookies.clone()),
                redirects(),
            ),
            without_cookies: build(reqwest::Client::builder(), redirects()),
            for_sockets: OnceLock::new(),
        }
    }

    fn runtime(&self) -> &Runtime {
        self.runtime.as_ref().expect("it's only taken by `drop`")
    }
}

fn build(builder: reqwest::ClientBuilder, redirects: Policy) -> reqwest::Client {
    builder
        .user_agent(USER_AGENT)
        .redirect(redirects)
        // Servers don't have to know where a redirect came from.
        .referer(false)
        .build()
        .expect("the options are always the same")
}

impl Drop for Running {
    fn drop(&mut self) {
        // Looking up an address can take long and can't be stopped.
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

/// A request on its way. Dropping this cancels it, but an event that's already being
/// handled on the other thread still is.
#[must_use]
pub struct Sending(AbortHandle);

impl Drop for Sending {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn send(
    client: &reqwest::Client,
    request: Request,
    on_event: &mut impl FnMut(Event),
) -> Result<(), Error> {
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| Error::Other(format!("`{}` isn't a method", request.method)))?;
    let mut headers = to_headers(&request.headers)?;
    let start = Instant::now();
    let mut url = Url::parse(&request.url).map_err(|error| Error::Other(error.to_string()))?;
    let mut redirects = 0;
    // Once, and only what does the same when it's sent twice: the server may have done it already.
    let mut can_repeat = method.is_idempotent();
    let mut reported = 0;
    let mut response = loop {
        let body = request.body.open().await?;
        let has_body = !body.is_empty();
        let total = body.len();
        let mut progress = body.sent();
        let mut builder = client.request(method.clone(), url.clone());
        if has_body {
            builder = builder.body(reqwest::Body::wrap(body));
        } else if matches!(method, Method::POST | Method::PUT) {
            // Some servers refuse these without a length, so browsers send it too.
            headers.insert(CONTENT_LENGTH, HeaderValue::from_static("0"));
        }
        if let Some(timeout) = request.timeout {
            builder = builder.timeout(timeout.saturating_sub(start.elapsed()));
        }
        let mut response = pin!(builder.headers(headers.clone()).send());
        let response = loop {
            tokio::select! {
                // All that was sent is reported before the response.
                biased;
                Ok(()) = progress.changed() => {
                    let sent = *progress.borrow_and_update();
                    if sent > reported {
                        reported = sent;
                        on_event(Event::Sent { sent, total });
                    }
                }
                response = &mut response => break response,
            }
        };
        let response = match response {
            Err(error) if can_repeat && is_disconnected(&error) => {
                can_repeat = false;
                continue;
            }
            response => response?,
        };
        // `reqwest` follows the others, such as those that turn `POST` into `GET`.
        let Some(next) = has_body.then(|| asks_for_body(&response)).flatten() else {
            break response;
        };
        redirects += 1;
        if redirects > MAX_REDIRECTS {
            return Err(Error::Other("too many redirects".to_owned()));
        }
        if next.origin() != response.url().origin() {
            for secret in [AUTHORIZATION, COOKIE, PROXY_AUTHORIZATION] {
                headers.remove(secret);
            }
        }
        url = next;
    };
    on_event(Event::Response(Response {
        status: response.status().as_u16(),
        url: response.url().to_string(),
        headers: response
            .headers()
            .iter()
            .map(|(name, value)| {
                let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
                (name.to_string(), value)
            })
            .collect(),
        length: response.content_length(),
    }));
    while let Some(data) = response.chunk().await? {
        on_event(Event::Data(data));
    }
    Ok(())
}

/// Whether the connection was there, but closed before a response. Servers close those that
/// weren't used for some time, maybe just as the next request comes. `reqwest` doesn't say
/// whether it was a new one, so that's asked again too.
fn is_disconnected(error: &reqwest::Error) -> bool {
    if error.is_connect() {
        return false;
    }
    let mut source = error.source();
    while let Some(error) = source {
        if let Some(error) = error.downcast_ref::<hyper::Error>()
            && error.is_incomplete_message()
        {
            return true;
        }
        if let Some(error) = error.downcast_ref::<io::Error>() {
            return matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
            );
        }
        source = error.source();
    }
    false
}

/// Where a redirect wants the body sent again. `reqwest` can't do that, since it
/// doesn't keep what it has sent.
fn asks_for_body(response: &reqwest::Response) -> Option<Url> {
    if !matches!(
        response.status(),
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    ) {
        return None;
    }
    let location = response.headers().get(LOCATION)?.to_str().ok()?;
    response.url().join(location).ok()
}

fn to_headers(headers: &[(String, String)]) -> Result<HeaderMap, Error> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        // The value isn't in the errors, because it can be a password.
        let wrong = || Error::Other(format!("the header `{name}` has characters it can't have"));
        let key = HeaderName::from_bytes(name.as_bytes()).map_err(|_| wrong())?;
        let value = HeaderValue::from_bytes(value.as_bytes()).map_err(|_| wrong())?;
        map.append(key, value);
    }
    Ok(map)
}
