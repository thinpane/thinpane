//! Measures the memory of the whole process, so nothing else can run in it.
#![cfg(target_os = "linux")]

use std::{
    fs::{self, File},
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    sync::mpsc::channel,
    thread,
    time::Duration,
};

use thinpane_network::{Body, Client, Event, Request};

/// How much this process has had at most.
fn peak_memory() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmHWM:"));
    let kilobytes = line.unwrap().split_whitespace().nth(1).unwrap();
    kilobytes.parse::<u64>().unwrap() * 1024
}

#[test]
fn keeps_large_files_out_of_memory() {
    const SIZE: u64 = 500_000_000;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        let mut buffer = vec![0; 100_000];
        let mut received = 0;
        while received < SIZE {
            let read = connection.read(&mut buffer).unwrap();
            assert!(read > 0, "it ended after {received} bytes");
            received += read as u64;
        }
        connection
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
    });
    // It takes no space on the disk.
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("large-upload");
    File::create(&path).unwrap().set_len(SIZE).unwrap();
    let mut body = Body::default();
    body.push_file(&path);
    let request = Request {
        method: "POST".to_owned(),
        body,
        ..Request::get(format!("http://{address}"))
    };
    let (sender, events) = channel();
    let client = Client::default();
    let _sending = client.send(request, move |event| {
        let _ = sender.send(event);
    });
    loop {
        match events.recv_timeout(Duration::from_secs(20)).unwrap() {
            Event::Done => break,
            Event::Failed(error) => panic!("{error}"),
            _ => {}
        }
    }
    server.join().unwrap();
    fs::remove_file(path).unwrap();
    assert!(peak_memory() < SIZE / 10, "{}", peak_memory());
}
