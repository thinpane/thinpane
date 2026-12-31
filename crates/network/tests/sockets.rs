//! Opens WebSockets to servers on this computer.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};

use bytes::Bytes;
use thinpane_network::{Client, Error, Message, Request, Socket, SocketEvent, SocketRequest};
use tungstenite::{
    WebSocket, accept_hdr,
    handshake::server,
    protocol::{CloseFrame, frame::coding::CloseCode},
};

/// Longer than anything here takes.
const LONG: Duration = Duration::from_secs(20);

/// Gives each connection a thread. Returns the address without its scheme.
fn listen(answer: impl Fn(TcpStream) + Clone + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for connection in listener.incoming() {
            let connection = connection.unwrap();
            let answer = answer.clone();
            thread::spawn(move || answer(connection));
        }
    });
    address.to_string()
}

fn serve(talk: impl Fn(WebSocket<TcpStream>) + Clone + Send + 'static) -> String {
    let address = listen(move |connection| talk(tungstenite::accept(connection).unwrap()));
    format!("ws://{address}")
}

fn open(client: &Client, request: SocketRequest) -> (Socket, Receiver<SocketEvent>) {
    let (sender, events) = channel();
    let socket = client.connect(request, move |event| {
        let _ = sender.send(event);
    });
    (socket, events)
}

fn to(url: impl Into<String>) -> SocketRequest {
    SocketRequest {
        url: url.into(),
        ..SocketRequest::default()
    }
}

fn next(events: &Receiver<SocketEvent>) -> SocketEvent {
    events.recv_timeout(LONG).unwrap()
}

fn opened() -> SocketEvent {
    SocketEvent::Opened {
        protocol: String::new(),
    }
}

fn closed(code: u16, reason: &str) -> SocketEvent {
    SocketEvent::Closed {
        code,
        reason: reason.to_owned(),
    }
}

#[track_caller]
fn assert_fails(events: &Receiver<SocketEvent>, expected: &str) {
    match next(events) {
        SocketEvent::Failed(Error::Other(reason)) => {
            assert!(reason.contains(expected), "{reason}");
        }
        event => panic!("{event:?}"),
    }
    assert!(events.recv_timeout(LONG).is_err());
}

/// Sends back what it receives until the other side closes.
fn echo(mut socket: WebSocket<TcpStream>) {
    while let Ok(message) = socket.read() {
        if message.is_text() || message.is_binary() {
            socket.send(message).unwrap();
        }
    }
}

#[test]
fn exchanges_messages() {
    let client = Client::default();
    let (socket, events) = open(&client, to(serve(echo)));
    assert_eq!(next(&events), opened());
    // Much more than the connection takes at once, in both directions.
    let long = Bytes::from(vec![7; 10_000_000]);
    socket.send(Message::Text("ciào".to_owned()));
    socket.send(Message::Binary(long.clone()));
    socket.send(Message::Ping);
    socket.send(Message::Text(String::new()));
    socket.close(4000, "bye".to_owned());
    socket.send(Message::Text("too late".to_owned()));
    assert_eq!(next(&events), SocketEvent::Text("ciào".to_owned()));
    assert!(next(&events) == SocketEvent::Binary(long));
    assert_eq!(next(&events), SocketEvent::Text(String::new()));
    assert_eq!(next(&events), closed(4000, "bye"));
    assert!(events.recv_timeout(LONG).is_err());
}

#[test]
fn is_told_why_the_server_closes() {
    let client = Client::default();
    let server = serve(|mut socket| {
        let frame = CloseFrame {
            code: CloseCode::Away,
            reason: "restarting".into(),
        };
        socket.close(Some(frame)).unwrap();
        while socket.read().is_ok() {}
    });
    let (_socket, events) = open(&client, to(server));
    assert_eq!(next(&events), opened());
    assert_eq!(next(&events), closed(1001, "restarting"));

    let server = serve(|mut socket| {
        socket.close(None).unwrap();
        while socket.read().is_ok() {}
    });
    let (_socket, events) = open(&client, to(server));
    assert_eq!(next(&events), opened());
    assert_eq!(next(&events), closed(1005, ""));

    let (_socket, events) = open(&client, to(serve(drop)));
    assert_eq!(next(&events), opened());
    assert_fails(&events, "the connection was lost");
}

#[test]
fn closes_without_the_server() {
    let client = Client::default();
    // It doesn't read, so it can't agree.
    let server = serve(|_socket| thread::sleep(LONG));
    let (socket, events) = open(&client, to(server));
    assert_eq!(next(&events), opened());
    let start = Instant::now();
    socket.close(1000, String::new());
    assert_eq!(next(&events), closed(1006, ""));
    assert!(start.elapsed() < Duration::from_secs(10));

    // Before it's open.
    let address = listen(|_connection| thread::sleep(LONG));
    let (socket, events) = open(&client, to(format!("ws://{address}")));
    socket.close(1000, String::new());
    assert_fails(&events, "closed before it was connected");
}

#[test]
fn refuses_to_close_in_ways_the_server_cannot_read() {
    let client = Client::default();
    let server = serve(echo);
    for (code, reason, expected) in [
        (1005, String::new(), "can't be closed with 1005"),
        (5, String::new(), "can't be closed with 5"),
        (1000, "è".repeat(62), "longer than 123 bytes"),
    ] {
        let (socket, events) = open(&client, to(&*server));
        assert_eq!(next(&events), opened());
        socket.close(code, reason);
        assert_fails(&events, expected);
    }
}

#[test]
fn shares_cookies_and_picks_protocols() {
    // Requests get a cookie, and sockets send back the headers of theirs.
    let address = listen(|connection| {
        let mut start = [0; 6];
        connection.peek(&mut start).unwrap();
        if &start != b"GET /s" {
            let mut connection = connection;
            let _ = connection.read(&mut [0; 1000]);
            let answer = "HTTP/1.1 200 OK\r\nSet-Cookie: a=b\r\nContent-Length: 0\r\n\r\n";
            connection.write_all(answer.as_bytes()).unwrap();
            return;
        }
        let mut headers = String::new();
        let answer = |request: &server::Request, mut response: server::Response| {
            for (name, value) in request.headers() {
                headers += &format!("{name}: {}\n", value.to_str().unwrap());
            }
            let name = "sec-websocket-protocol";
            if request.headers().contains_key(name) {
                response
                    .headers_mut()
                    .insert(name, "chat2".parse().unwrap());
            }
            Ok(response)
        };
        let mut socket = accept_hdr(connection, answer).unwrap();
        let _ = socket.send(headers.into());
        while socket.read().is_ok() {}
    });
    let client = Client::default();
    let (sender, events) = channel();
    let _sending = client.send(Request::get(format!("http://{address}/")), move |event| {
        let _ = sender.send(event);
    });
    while events.recv_timeout(LONG).unwrap() != thinpane_network::Event::Done {}

    let request = SocketRequest {
        url: format!("ws://{address}/socket"),
        protocols: vec!["chat1".to_owned(), "chat2".to_owned()],
        headers: vec![("X-Name".to_owned(), "value".to_owned())],
    };
    let (_socket, events) = open(&client, request.clone());
    let protocol = "chat2".to_owned();
    assert_eq!(next(&events), SocketEvent::Opened { protocol });
    let SocketEvent::Text(headers) = next(&events) else {
        panic!("it isn't text");
    };
    for header in [
        "cookie: a=b\n",
        &format!("origin: http://{address}\n"),
        "sec-websocket-protocol: chat1, chat2\n",
        "x-name: value\n",
    ] {
        assert!(headers.contains(header), "{headers}");
    }

    let request = SocketRequest {
        protocols: vec!["chat1".to_owned()],
        ..request
    };
    let (_socket, events) = open(&client, request);
    assert_fails(&events, "the protocol `chat2`, which wasn't offered");
}

#[test]
fn says_why_it_cannot_open() {
    let client = Client::default();
    let (_socket, events) = open(&client, to("nowhere"));
    assert_fails(&events, "relative URL");
    let (_socket, events) = open(&client, to("ftp://localhost"));
    assert_fails(&events, "not `ftp:`");
    // Nothing listens there.
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let (_socket, events) = open(&client, to(format!("ws://127.0.0.1:{port}")));
    assert_fails(&events, "refused");
    let address = listen(|mut connection| {
        let _ = connection.read(&mut [0; 1000]);
        let answer = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n";
        connection.write_all(answer.as_bytes()).unwrap();
    });
    let (_socket, events) = open(&client, to(format!("ws://{address}")));
    assert_fails(&events, "answered 403 Forbidden");
}

#[test]
fn disconnects_when_dropped() {
    let (sender, ended) = channel();
    let server = serve(move |mut socket| {
        while socket.read().is_ok() {}
        sender.send(()).unwrap();
    });
    let client = Client::default();
    let (socket, events) = open(&client, to(server));
    assert_eq!(next(&events), opened());
    drop(socket);
    ended.recv_timeout(LONG).unwrap();
}
