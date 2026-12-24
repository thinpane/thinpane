//! Checks apps that load something from a server on this computer.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    process::Command,
    thread,
    time::Duration,
};

use test_compositor::App;

use crate::{BUNDLE, output};

/// Opens an app that finds the server's address in `global.server`. Each request
/// is answered on a thread of its own, and is its first line and headers in lowercase.
fn open(
    name: &str,
    width: i32,
    height: i32,
    answer: impl Fn(&str, TcpStream) + Clone + Send + 'static,
) -> App {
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

    let bundle = output(&format!("{name}.js"));
    let script = fs::read_to_string(&*BUNDLE).unwrap();
    fs::write(
        &bundle,
        format!("globalThis.server = 'http://{address}';\n{script}"),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&bundle).arg(name);
    App::launch(command, width, height, 1.0)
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
    open("Fetching", 100, 100, |_, connection| {
        write(connection, "200 OK", br##"{"color": "#00ff00"}"##);
    })
    .wait_for(|picture| picture.pixel(50, 50) == [0, 255, 0]);
}

#[test]
fn shows_images_from_the_web() {
    let image = Path::new(env!("CARGO_MANIFEST_DIR")).join("app/images/small.png");
    let image = fs::read(image).unwrap();
    let mut app = open("WebImages", 600, 50, move |request, mut connection| {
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
    app.wait_for(|picture| {
        // One square for each thing the app expects, and one with an image.
        (1..11).all(|index| picture.pixel(index * 50 + 40, 40) == [0, 255, 0])
            && picture.pixel(565, 15) != [255; 3]
    });
}
