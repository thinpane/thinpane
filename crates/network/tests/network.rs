//! Sends requests to servers on this computer.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    thread,
    time::{Duration, Instant},
};

use rustls::{
    ServerConfig, ServerConnection, StreamOwned,
    crypto::aws_lc_rs::default_provider,
    pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
};
use thinpane_network::{Body, Client, Error, Event, Request, Response, Sending};

/// Longer than anything here takes.
const LONG: Duration = Duration::from_secs(20);

/// Answers each request on a connection of its own. Returns its address.
fn serve(answer: impl Fn(&str, TcpStream) + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let answer = Arc::new(answer);
    thread::spawn(move || {
        for connection in listener.incoming() {
            let connection = connection.unwrap();
            let answer = answer.clone();
            thread::spawn(move || answer(&read_request(&connection), connection));
        }
    });
    format!("http://{address}")
}

/// The headers, in lowercase, and the body after an empty line.
fn read_request(connection: &TcpStream) -> String {
    let mut reader = BufReader::new(connection);
    let mut request = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap() == 0 {
            return request;
        }
        let (name, value) = line.split_once(": ").unwrap_or((&line, ""));
        let name = name.to_lowercase();
        if name == "content-length" {
            length = value.trim().parse().unwrap();
        }
        let is_last = line.trim().is_empty();
        request += &if value.is_empty() {
            line
        } else {
            format!("{name}: {value}")
        };
        if is_last {
            break;
        }
    }
    let mut body = vec![0; length];
    // The client can leave before it has sent everything.
    let _ = reader.read_exact(&mut body);
    request + &String::from_utf8(body).unwrap()
}

fn write(mut connection: impl Write, headers: &str, body: &[u8]) {
    let length = body.len();
    let start =
        format!("HTTP/1.1 {headers}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n");
    connection.write_all(start.as_bytes()).unwrap();
    connection.write_all(body).unwrap();
}

fn send(client: &Client, request: Request) -> (Sending, Receiver<Event>) {
    let (sender, events) = channel();
    let sending = client.send(request, move |event| {
        let _ = sender.send(event);
    });
    (sending, events)
}

/// Waits for the whole response.
fn fetch(client: &Client, request: Request) -> Result<(Response, Vec<u8>), Error> {
    let (_sending, events) = send(client, request);
    let mut response = None;
    let mut body = Vec::new();
    loop {
        match events.recv_timeout(LONG).unwrap() {
            Event::Sent { .. } => assert!(response.is_none()),
            Event::Response(start) => assert!(response.replace(start).is_none()),
            Event::Data(data) => body.extend_from_slice(&data),
            Event::Done => return Ok((response.unwrap(), body)),
            Event::Failed(error) => return Err(error),
        }
    }
}

fn text(client: &Client, request: Request) -> String {
    String::from_utf8(fetch(client, request).unwrap().1).unwrap()
}

#[test]
fn sends_requests() {
    let server = serve(|request, connection| {
        write(
            connection,
            "404 Not Found\r\nX-Twice: 1\r\nX-Twice: 2",
            request.as_bytes(),
        );
    });
    let request = Request {
        method: "PUT".to_owned(),
        headers: vec![("X-Name".to_owned(), "Zoë".to_owned())],
        body: "a body".into(),
        ..Request::get(format!("{server}/path?a=b#part"))
    };
    let (response, body) = fetch(&Client::default(), request).unwrap();
    let body = String::from_utf8(body).unwrap();
    assert!(body.starts_with("PUT /path?a=b HTTP/1.1\r\n"), "{body}");
    assert!(body.contains("x-name: Zoë\r\n"), "{body}");
    assert!(body.contains("user-agent: Thinpane/"), "{body}");
    assert!(body.ends_with("\r\n\r\na body"), "{body}");
    assert_eq!(response.status, 404);
    assert_eq!(response.length, Some(body.len() as u64));
    let twice: Vec<_> = response
        .headers
        .iter()
        .filter(|(name, _)| name == "x-twice")
        .collect();
    assert_eq!(twice.len(), 2);
}

/// Servers close connections that aren't used for some time, maybe just as the next request comes.
#[test]
fn asks_again_if_the_connection_closes() {
    for (method, body, is_reset, is_repeated) in [
        ("GET", "", false, true),
        ("GET", "", true, true),
        ("PUT", "a body", false, true),
        // The server may already have done it.
        ("POST", "a body", false, false),
    ] {
        let count = AtomicUsize::new(0);
        let server = serve(move |_, mut connection| {
            connection
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n")
                .unwrap();
            let index = count.fetch_add(1, Ordering::Relaxed);
            connection.write_all(&[b'0' + index as u8]).unwrap();
            if is_reset {
                // Closing it with something unread resets it.
                connection.peek(&mut [0]).unwrap();
            } else {
                read_request(&connection);
            }
        });
        let client = Client::default();
        assert_eq!(text(&client, Request::get(&server)), "0");
        let request = Request {
            method: method.to_owned(),
            body: body.into(),
            ..Request::get(&server)
        };
        let result = fetch(&client, request).map(|(_, body)| body);
        if is_repeated {
            assert_eq!(result, Ok(b"1".to_vec()), "{method}");
        } else {
            assert!(result.is_err(), "{method}");
        }
    }

    // It isn't asked forever.
    let count = Arc::new(AtomicUsize::new(0));
    let server = serve({
        let count = Arc::clone(&count);
        move |_, _| {
            count.fetch_add(1, Ordering::Relaxed);
        }
    });
    assert!(fetch(&Client::default(), Request::get(server)).is_err());
    assert_eq!(count.load(Ordering::Relaxed), 2);
}

#[test]
fn decompresses() {
    let server = serve(|request, connection| {
        assert!(request.contains("gzip"), "{request}");
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(&[b'a'; 10_000]).unwrap();
        write(
            connection,
            "200 OK\r\nContent-Encoding: gzip",
            &encoder.finish().unwrap(),
        );
    });
    let (response, body) = fetch(&Client::default(), Request::get(server)).unwrap();
    assert_eq!(body, [b'a'; 10_000]);
    // The server only says how long it is compressed.
    assert_eq!(response.length, None);
}

#[test]
fn follows_redirects() {
    let server = serve(|request, connection| {
        if request.starts_with("GET /end ") {
            write(connection, "200 OK", request.as_bytes());
        } else if request.starts_with("GET /start ") {
            write(connection, "302 Found\r\nLocation: /end", b"");
        } else {
            write(connection, "302 Found\r\nLocation: /loop", b"");
        }
    });
    let client = Client::default();
    let (response, body) = fetch(&client, Request::get(format!("{server}/start"))).unwrap();
    assert_eq!(response.url, format!("{server}/end"));
    assert!(!String::from_utf8(body).unwrap().contains("referer"));
    let error = fetch(&client, Request::get(format!("{server}/loop"))).unwrap_err();
    assert!(error.to_string().contains("too many redirects"), "{error}");
}

#[test]
fn keeps_passwords_from_other_servers() {
    let other = serve(|request, connection| write(connection, "200 OK", request.as_bytes()));
    let server = serve(move |_, connection| {
        write(connection, &format!("302 Found\r\nLocation: {other}"), b"");
    });
    let request = Request {
        headers: vec![("Authorization".to_owned(), "secret".to_owned())],
        ..Request::get(server)
    };
    let received = text(&Client::default(), request);
    assert!(!received.contains("secret"), "{received}");
}

#[test]
fn keeps_cookies() {
    let server = serve(|request, connection| {
        write(
            connection,
            "200 OK\r\nSet-Cookie: name=value",
            request.as_bytes(),
        );
    });
    let client = Client::default();
    let with = || text(&client, Request::get(&*server)).contains("cookie: name=value");
    let without = || {
        let request = Request {
            uses_cookies: false,
            ..Request::get(&*server)
        };
        text(&client, request).contains("cookie:")
    };
    assert!(!client.clear_cookies());
    assert!(!without());
    assert!(!with());
    assert!(with());
    assert!(!without());
    assert!(client.clear_cookies());
    assert!(!with());
}

#[test]
fn reports_data_as_it_comes() {
    let (next, waiting) = channel();
    let waiting = Mutex::new(waiting);
    let server = serve(move |_, mut connection| {
        connection
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\n")
            .unwrap();
        for part in [b"ab", b"cd"] {
            waiting.lock().unwrap().recv().unwrap();
            connection.write_all(part).unwrap();
        }
    });
    let client = Client::default();
    let (_sending, events) = send(&client, Request::get(server));
    let receive = || events.recv_timeout(LONG).unwrap();
    assert!(matches!(
        receive(),
        Event::Response(Response {
            length: Some(4),
            ..
        })
    ));
    for part in ["ab", "cd"] {
        next.send(()).unwrap();
        assert_eq!(receive(), Event::Data(part.into()));
    }
    assert_eq!(receive(), Event::Done);
}

#[test]
fn stops_when_cancelled() {
    let (stopped, has_stopped) = channel();
    let server = serve(move |_, mut connection| {
        connection.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        while connection.write_all(&[0; 1000]).is_ok() {
            thread::sleep(Duration::from_millis(1));
        }
        stopped.send(()).unwrap();
    });
    let client = Client::default();
    let (sending, events) = send(&client, Request::get(server));
    assert!(matches!(
        events.recv_timeout(LONG).unwrap(),
        Event::Response(_)
    ));
    assert!(matches!(events.recv_timeout(LONG).unwrap(), Event::Data(_)));
    drop(sending);
    // The connection is closed, and `on_event` is gone.
    has_stopped.recv_timeout(LONG).unwrap();
    loop {
        match events.recv_timeout(LONG) {
            Ok(event) => assert!(matches!(event, Event::Data(_)), "{event:?}"),
            Err(error) => {
                assert_eq!(error, RecvTimeoutError::Disconnected);
                break;
            }
        }
    }
}

#[test]
fn times_out() {
    // One never answers, and the other never ends.
    let silent = serve(|_, _connection| thread::sleep(LONG));
    let endless = serve(|_, mut connection| {
        connection.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        while connection.write_all(b"a").is_ok() {
            thread::sleep(Duration::from_millis(10));
        }
    });
    for server in [silent, endless] {
        let request = Request {
            timeout: Some(Duration::from_millis(200)),
            ..Request::get(server)
        };
        let start = Instant::now();
        assert_eq!(
            fetch(&Client::default(), request).unwrap_err(),
            Error::TimedOut
        );
        assert!(start.elapsed() < LONG / 2);
    }
}

#[test]
fn says_what_went_wrong() {
    let garbage = serve(|_, mut connection| connection.write_all(b"hello\r\n\r\n").unwrap());
    let cut_off = serve(|_, mut connection| {
        connection
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc")
            .unwrap();
    });
    // The system never gives this port to anyone, such as another test.
    let closed = "127.0.0.1:1";
    let client = Client::default();
    for (url, reason) in [
        (garbage, "HTTP version"),
        (cut_off, "end of file"),
        (format!("http://{closed}/?token=secret"), "refused"),
        ("no address".to_owned(), "relative URL"),
        ("file:///etc/passwd".to_owned(), "scheme"),
    ] {
        let error = fetch(&client, Request::get(&*url)).unwrap_err().to_string();
        assert!(error.contains(reason), "{url}: {error}");
        assert!(!error.contains("secret"), "{error}");
    }
    let request = Request {
        headers: vec![("X-Token".to_owned(), "secret\n".to_owned())],
        ..Request::get("http://127.0.0.1")
    };
    let error = fetch(&client, request).unwrap_err().to_string();
    assert!(
        error.contains("`X-Token`") && !error.contains("secret"),
        "{error}"
    );
}

#[test]
fn refuses_certificates_nobody_trusts() {
    let certificate = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
    let key = PrivatePkcs8KeyDer::from(certificate.signing_key.serialize_der());
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.cert.der().clone()],
            PrivateKeyDer::Pkcs8(key),
        )
        .unwrap();
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (connection, _) = listener.accept().unwrap();
        let session = ServerConnection::new(config).unwrap();
        // Fails, because the client leaves before it asks for anything.
        StreamOwned::new(session, connection).read(&mut [0; 100])
    });
    let request = Request::get(format!("https://localhost:{port}"));
    let error = fetch(&Client::default(), request).unwrap_err().to_string();
    assert!(error.contains("certificate"), "{error}");
    assert!(!matches!(server.join().unwrap(), Ok(1..)));
}

/// Makes a file for a test, and returns its path.
fn file(name: &str, content: &[u8]) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, content).unwrap();
    path
}

fn post(url: impl Into<String>, body: impl Into<Body>) -> Request {
    Request {
        method: "POST".to_owned(),
        body: body.into(),
        ..Request::get(url)
    }
}

#[test]
fn sends_files() {
    let server = serve(|request, connection| write(connection, "200 OK", request.as_bytes()));
    let mut body = Body::from("<");
    // Longer than what's read at once.
    let long = "0123456789".repeat(20_000);
    body.push_file(file("long.txt", long.as_bytes()));
    body.push_file(file("empty.txt", b""));
    body.push(">");
    let client = Client::default();
    let received = text(&client, post(&*server, body));
    assert!(
        received.contains("\r\ncontent-length: 200002\r\n"),
        "{received}"
    );
    assert!(received.ends_with(&format!("\r\n\r\n<{long}>")));

    let mut body = Body::default();
    body.push_part_of_file(file("part.txt", b"0123456789"), 2..5);
    let received = text(&client, post(&*server, body));
    assert!(received.ends_with("\r\n\r\n234"), "{received}");
    let mut body = Body::default();
    body.push_part_of_file(file("part.txt", b"0123"), 2..5);
    let error = fetch(&client, post(&*server, body)).unwrap_err();
    assert!(error.to_string().contains("became shorter"), "{error}");

    let mut body = Body::default();
    body.push_file(file("empty.txt", b""));
    let received = text(&client, post(&*server, body));
    assert!(received.contains("\r\ncontent-length: 0\r\n"), "{received}");

    let directory = env!("CARGO_TARGET_TMPDIR");
    for path in [format!("{directory}/missing.txt"), directory.to_owned()] {
        // Windows doesn't open directories, and has its own messages.
        let reason = match fs::File::open(&path) {
            Ok(_) => "it isn't a file".to_owned(),
            Err(error) => error.to_string(),
        };
        let mut body = Body::default();
        body.push_file(&path);
        let error = fetch(&client, post(&*server, body))
            .unwrap_err()
            .to_string();
        assert!(error.contains(&path) && error.contains(&reason), "{error}");
    }
}

#[test]
fn stops_uploads_when_cancelled() {
    // More than the system keeps for a slow server.
    const SIZE: usize = 100_000_000;
    let (started, has_started) = channel();
    let (cancelled, is_cancelled) = channel();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        connection.read_exact(&mut [0; 1000]).unwrap();
        started.send(()).unwrap();
        is_cancelled.recv_timeout(LONG).unwrap();
        // It ends with an error if the client didn't say goodbye.
        let mut rest = Vec::new();
        let _ = connection.read_to_end(&mut rest);
        rest.len()
    });
    let client = Client::default();
    let (sending, events) = send(&client, post(format!("http://{address}"), vec![0; SIZE]));
    has_started.recv_timeout(LONG).unwrap();
    drop(sending);
    let end = loop {
        match events.recv_timeout(LONG) {
            Ok(Event::Sent { .. }) => {}
            end => break end,
        }
    };
    assert_eq!(end, Err(RecvTimeoutError::Disconnected));
    cancelled.send(()).unwrap();
    assert!(server.join().unwrap() < SIZE);
}

#[test]
fn sends_bodies_again_after_redirects() {
    let echo = |request: &str, connection: TcpStream| {
        write(connection, "200 OK", request.as_bytes());
    };
    let other = serve(echo);
    let server = serve(move |request, connection| {
        let status = match request.split(' ').nth(1).unwrap() {
            "/same" => "307 Temporary Redirect\r\nLocation: /end".to_owned(),
            "/other" => format!("308 Permanent Redirect\r\nLocation: {other}/end"),
            "/moved" => "302 Found\r\nLocation: /end".to_owned(),
            "/get" => "303 See Other\r\nLocation: /end".to_owned(),
            "/loop" => "307 Temporary Redirect\r\nLocation: /loop".to_owned(),
            _ => return echo(request, connection),
        };
        write(connection, &status, b"");
    });
    let client = Client::default();
    let request = |path: &str| {
        let mut body = Body::from("a ");
        body.push_file(file(&format!("redirected-{}", &path[1..]), b"file"));
        Request {
            headers: vec![
                ("Authorization".to_owned(), "secret".to_owned()),
                ("X-Name".to_owned(), "value".to_owned()),
            ],
            ..post(format!("{server}{path}"), body)
        }
    };

    let received = text(&client, request("/same"));
    assert!(received.starts_with("POST /end "), "{received}");
    assert!(received.contains("secret"), "{received}");
    assert!(received.ends_with("\r\n\r\na file"), "{received}");

    let received = text(&client, request("/other"));
    assert!(received.starts_with("POST /end "), "{received}");
    assert!(received.contains("x-name: value"), "{received}");
    assert!(!received.contains("secret"), "{received}");
    assert!(received.ends_with("\r\n\r\na file"), "{received}");

    // Only `POST` becomes `GET` here.
    let received = text(
        &client,
        Request {
            method: "PUT".to_owned(),
            ..request("/moved")
        },
    );
    assert!(received.starts_with("PUT /end "), "{received}");
    assert!(received.ends_with("\r\n\r\na file"), "{received}");
    let received = text(&client, request("/moved"));
    assert!(received.starts_with("GET /end "), "{received}");

    let received = text(&client, request("/get"));
    assert!(received.starts_with("GET /end "), "{received}");
    assert!(received.ends_with("\r\n\r\n"), "{received}");

    let error = fetch(&client, request("/loop")).unwrap_err().to_string();
    assert!(error.contains("too many redirects"), "{error}");
}

/// Waits for the response. Returns how much was sent each time that was reported.
fn uploaded(events: &Receiver<Event>, size: usize) -> Vec<u64> {
    let mut reports = Vec::new();
    loop {
        match events.recv_timeout(LONG).unwrap() {
            Event::Sent { sent, total } => {
                assert_eq!(total, size as u64);
                reports.push(sent);
            }
            Event::Response(_) => break,
            event => panic!("{event:?}"),
        }
    }
    assert!(reports.is_sorted_by(|a, b| a < b), "{reports:?}");
    assert_eq!(reports.last(), Some(&(size as u64)));
    reports
}

#[test]
fn reports_uploads() {
    // More than the system keeps for a slow server.
    const SIZE: usize = 100_000_000;
    let (read, may_read) = channel::<()>();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (connection, _) = listener.accept().unwrap();
        may_read.recv_timeout(LONG).unwrap();
        read_request(&connection);
        write(connection, "200 OK", b"");
    });
    let client = Client::default();
    let (_sending, events) = send(&client, post(format!("http://{address}"), vec![0; SIZE]));
    // It stops when nobody reads.
    let mut stuck_at = 0;
    while let Ok(event) = events.recv_timeout(Duration::from_millis(300)) {
        let Event::Sent { sent, .. } = event else {
            panic!("{event:?}");
        };
        stuck_at = sent;
    }
    assert!(stuck_at > 0 && stuck_at < SIZE as u64, "{stuck_at}");
    read.send(()).unwrap();
    assert!(uploaded(&events, SIZE)[0] > stuck_at);
}

#[test]
fn reports_uploads_once_when_redirected() {
    const SIZE: usize = 1_000_000;
    let server = serve(|request, connection| {
        let status = if request.starts_with("POST /start ") {
            "307 Temporary Redirect\r\nLocation: /end"
        } else {
            "200 OK"
        };
        write(connection, status, b"");
    });
    let mut body = Body::from(vec![b'a'; SIZE / 2]);
    body.push_file(file("uploaded", &[b'b'; SIZE / 2]));
    let client = Client::default();
    let (_sending, events) = send(&client, post(format!("{server}/start"), body));
    uploaded(&events, SIZE);
}
