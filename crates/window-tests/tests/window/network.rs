//! Checks apps that load something from a server on this computer.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::Command,
    sync::{Arc, mpsc::channel},
    thread,
    time::{Duration, Instant},
};

use rustls::{
    ServerConfig, ServerConnection, StreamOwned,
    crypto::aws_lc_rs::default_provider,
    pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer},
};
use thinpane_testing::{App, Picture};

use crate::{BUNDLE, output};

/// Answers each request on a thread of its own. A request is its first line and
/// headers in lowercase. Returns the server's address.
fn serve(answer: impl Fn(&str, TcpStream) + Clone + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for connection in listener.incoming() {
            let connection = connection.unwrap();
            let answer = answer.clone();
            thread::spawn(move || {
                // An empty line ends it.
                let request: Vec<_> = BufReader::new(&connection)
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|line| !line.is_empty())
                    .collect();
                answer(&request.join("\n").to_lowercase(), connection);
            });
        }
    });
    format!("http://{address}")
}

/// Opens an app that uses the server.
fn open(name: &str, width: i32, height: i32, server: &str) -> App {
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&*BUNDLE).arg(name).env("SERVER", server);
    // Its images stay out of the user's folder.
    command.env("XDG_CACHE_HOME", output(&format!("{name}-cache")));
    App::launch(command, width, height, 1.0)
}

fn small_image() -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("app/images/small.png")).unwrap()
}

fn write(mut connection: TcpStream, headers: &str, body: &[u8]) {
    let length = body.len();
    write!(
        connection,
        "HTTP/1.1 {headers}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n"
    )
    .unwrap();
    connection.write_all(body).unwrap();
}

#[test]
fn shows_what_it_fetches() {
    let server = serve(|_, connection| {
        write(connection, "200 OK", br##"{"color": "#00ff00"}"##);
    });
    open("Fetching", 100, 100, &server).wait_for(|picture| picture.pixel(50, 50) == [0, 255, 0]);
}

/// The app links C++ that the tests of `thinpane-network` don't have, and which can clash with
/// the C code of the encryption.
#[test]
fn shows_what_it_fetches_encrypted() {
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
    thread::spawn(move || {
        let (connection, _) = listener.accept().unwrap();
        let session = ServerConnection::new(config).unwrap();
        let mut stream = BufReader::new(StreamOwned::new(session, connection));
        let mut line = String::new();
        // An empty line ends the request.
        while line != "\r\n" {
            line.clear();
            assert_ne!(stream.read_line(&mut line).unwrap(), 0);
        }
        let body = r##"{"color": "#00ff00"}"##;
        let length = body.len();
        let stream = stream.get_mut();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        stream.flush().unwrap();
    });

    let trusted = output("trusted.pem");
    fs::write(&trusted, certificate.cert.pem()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command
        .arg(&*BUNDLE)
        .arg("Fetching")
        .env("SERVER", format!("https://localhost:{port}"))
        .env("SSL_CERT_FILE", trusted);
    App::launch(command, 100, 100, 1.0).wait_for(|picture| picture.pixel(50, 50) == [0, 255, 0]);
}

#[test]
fn saves_after_closing() {
    let server = serve(|request, connection| {
        if request.starts_with("get /never") {
            loop {
                thread::park();
            }
        }
        assert!(request.starts_with("post"), "{request}");
        thread::sleep(Duration::from_millis(500));
        write(connection, "200 OK", b"on the server");
    });
    let notes = output("saves_after_closing");
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command
        .arg(&*BUNDLE)
        .arg("SavesInSteps")
        .env("SERVER", server)
        .env("NOTES", &notes);
    let mut app = App::launch(command, 100, 100, 1.0);
    app.wait_for(|picture| picture.pixel(50, 50) == [255, 0, 0]);
    let start = Instant::now();
    assert!(app.close().success());
    // Otherwise it was only ended.
    let duration = start.elapsed();
    assert!(duration < Duration::from_secs(4), "{duration:?}");
    assert_eq!(fs::read_to_string(notes).unwrap(), "on the server");
}

#[test]
fn closes_even_if_it_never_finishes() {
    let mut app = open("NeverSaves", 100, 100, "");
    app.wait_for(|picture| picture.pixel(50, 50) == [255, 0, 0]);
    let start = Instant::now();
    assert!(app.close().success());
    let duration = start.elapsed().as_secs();
    assert!((4..10).contains(&duration), "{duration} s");
}

#[test]
fn shows_images_from_the_web() {
    let image = small_image();
    let server = serve(move |request, mut connection| {
        let has = |header| request.lines().any(|line| line == header);
        let path = request.split(' ').nth(1).unwrap();
        let (headers, body) = match path {
            "/login" => ("200 OK\r\nSet-Cookie: a=b", &b""[..]),
            "/private" if has("cookie: a=b") && has("x-name: value") => ("200 OK", &*image),
            "/moved" => ("302 Found\r\nLocation: /picture", &b""[..]),
            "/picture" => ("200 OK", &*image),
            "/broken" => ("200 OK", &b"not an image"[..]),
            "/token" if has("authorization: new") => ("200 OK", &*image),
            "/token" => ("401 Unauthorized", &b""[..]),
            "/halves" => {
                let start = b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n";
                connection.write_all(start).unwrap();
                for _ in 0..2 {
                    // Longer than between two reports.
                    thread::sleep(Duration::from_millis(300));
                    connection.write_all(&[0; 500]).unwrap();
                }
                return;
            }
            path if path.starts_with("/never") => loop {
                thread::park();
            },
            _ => ("404 Not Found", &b""[..]),
        };
        write(connection, headers, body);
    });
    open("WebImages", 650, 50, &server).wait_for(|picture| {
        // One square for each thing the app expects, and one with an image.
        (1..12).all(|index| picture.pixel(index * 50 + 40, 40) == [0, 255, 0])
            && picture.pixel(615, 15) != [255; 3]
    });
}

#[test]
fn controls_which_images_are_on_disk() {
    let server = serve(move |request, connection| {
        let headers = match request.split(' ').nth(1).unwrap() {
            "/kept" => "200 OK\r\nCache-Control: max-age=1000",
            "/old" => "200 OK\r\nCache-Control: max-age=0\r\nETag: \"1\"",
            "/private" => "200 OK\r\nCache-Control: no-store",
            _ => return write(connection, "404 Not Found", b""),
        };
        write(connection, headers, &small_image());
    });
    let _ = fs::remove_dir_all(output("CachedImages-cache"));
    open("CachedImages", 200, 50, &server).wait_for(|picture| {
        // One square for each thing the app expects.
        (0..4).all(|index| picture.pixel(index * 50 + 40, 40) == [0, 255, 0])
    });
}

#[test]
fn shows_images_again_without_the_server() {
    let (sender, requests) = channel();
    let server = serve(move |request, connection| {
        sender.send(request.to_owned()).unwrap();
        let headers = "200 OK\r\nCache-Control: max-age=1000";
        write(connection, headers, &small_image());
    });
    let is_shown = |picture: &Picture| !picture.is_blank() && picture.pixel(10, 10) != [255; 3];
    let _ = fs::remove_dir_all(output("WebImage-cache"));
    let mut app = open("WebImage", 100, 100, &server);
    app.wait_for(is_shown);
    // It's stored after it's shown.
    let folder = output("WebImage-cache/org.thinpane.window-tests/images");
    let is_stored = || {
        let mut files = fs::read_dir(&folder).into_iter().flatten().flatten();
        files.any(|file| file.path().extension().is_none())
    };
    let start = Instant::now();
    while !is_stored() {
        assert!(start.elapsed() < Duration::from_secs(20));
        thread::sleep(Duration::from_millis(10));
    }
    app.close();
    open("WebImage", 100, 100, &server).wait_for(is_shown);
    assert_eq!(requests.try_iter().count(), 1);
}

#[test]
fn asks_for_visible_images_first() {
    let (sender, requests) = channel();
    let server = serve(move |request, connection| {
        let path = request.split(' ').nth(1).unwrap().to_owned();
        sender.send((path, connection)).unwrap();
    });
    let mut app = open("ManyWebImages", 100, 100, &server);
    app.wait_for(|picture| picture.pixel(50, 50) == [0, 0, 255]);
    let next = || requests.recv_timeout(Duration::from_secs(10)).unwrap();
    // It isn't asked for more at once.
    let mut running: Vec<_> = (0..6).map(|_| next()).collect();
    running.sort_by(|(one, _), (other, _)| one.cmp(other));
    let paths: Vec<_> = running.iter().map(|(path, _)| path).collect();
    assert_eq!(paths, ["/0", "/1", "/2", "/3", "/4", "/5"]);

    let (_, connection) = running.pop().unwrap();
    write(connection, "404 Not Found", b"");
    let (path, connection) = next();
    assert_eq!(path, "/9");
    write(connection, "200 OK", &small_image());
    app.wait_for(|picture| picture.pixel(50, 50) != [0, 0, 255]);
    assert_eq!(next().0, "/6");
}
