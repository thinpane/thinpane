//! Checks apps that load something from a server on this computer.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    process::Command,
    thread,
};

use test_compositor::App;

use crate::{BUNDLE, output};

#[test]
fn shows_what_it_fetches() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        let request = BufReader::new(&connection).lines();
        // An empty line ends it.
        let _ = request
            .take_while(|line| line.as_ref().is_ok_and(|line| !line.is_empty()))
            .count();
        let body = r##"{"color": "#00ff00"}"##;
        let length = body.len();
        write!(
            connection,
            "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
    });

    // The app has to know where the server is.
    let bundle = output("fetching.js");
    let script = fs::read_to_string(&*BUNDLE).unwrap();
    fs::write(
        &bundle,
        format!("globalThis.server = 'http://{address}';\n{script}"),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_window-tests"));
    command.arg(&bundle).arg("Fetching");
    App::launch(command, 100, 100, 1.0).wait_for(|picture| picture.pixel(50, 50) == [0, 255, 0]);
}
