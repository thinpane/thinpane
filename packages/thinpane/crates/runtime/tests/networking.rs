//! Sends requests from JavaScript to servers on this computer.

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, LazyLock, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use thinpane_native::Native;
use thinpane_runtime::{
    ClipboardRequest, ColorScheme, Delegate, ImageRequest, JsError, LayoutDirection, LinkRequest,
    LogLevel, Preferences, Runtime, ShortcutOptions, WindowMetrics, WindowRequest,
};
use url::Url;

/// Longer than anything here takes.
const LONG: Duration = Duration::from_secs(20);

/// Any app sets up `XMLHttpRequest`.
static BUNDLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("networking.bundle");
    test_bundle::bundle(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        "crates/runtime/tests/app/index.js",
        &bundle,
    );
    fs::read(bundle).unwrap()
});

/// Sends a request, and logs how it ends.
const PRELUDE: &str = "
    function send(method, url, {body, headers = {}, ...options} = {}) {
        const request = new XMLHttpRequest();
        request.open(method, url);
        for (const name in headers) {
            request.setRequestHeader(name, headers[name]);
        }
        Object.assign(request, options);
        ['load', 'error', 'timeout', 'abort'].forEach(event => {
            request.addEventListener(event, () => {
                const {response} = request;
                const text = response instanceof ArrayBuffer
                    ? `bytes ${new Uint8Array(response)}`
                    : typeof response === 'string' ? response : JSON.stringify(response);
                console.log(`${event} ${request.status} ${text}`);
            });
        });
        request.send(body);
        return request;
    }
";

struct Recorder(Sender<String>);

impl Delegate for Recorder {
    fn log(&self, _: LogLevel, message: String) {
        let _ = self.0.send(message);
    }

    fn error(&self, error: JsError) {
        let _ = self.0.send(format!("uncaught: {}", error.message));
    }

    fn transaction_ready(&self, _: i32) {}

    fn frame_requested(&self) {}

    fn finished(&self) {}

    fn image_requested(&self, _: ImageRequest) {
        unreachable!("no app here asks for one");
    }

    fn color_scheme_chosen(&self, _: Option<ColorScheme>) {}

    fn announcement_requested(&self, _: String, _: bool) {}

    fn reload_requested(&self) {}

    fn errors_requested(&self) {}

    fn add_shortcut(&self, _: i32, _: i32, _: &str, _: ShortcutOptions) -> Result<(), String> {
        unreachable!("no app here asks for one");
    }

    fn remove_shortcut(&self, _: i32, _: i32) {}

    fn window_requested(&self, _: i32, _: WindowRequest) {}

    fn clipboard_requested(&self, _: ClipboardRequest) {
        unreachable!("no app here asks for it");
    }

    fn link_requested(&self, _: LinkRequest) {
        unreachable!("no app here asks for one");
    }
}

struct App {
    runtime: Runtime,
    log: Receiver<String>,
}

impl App {
    /// Runs a script, which finds the server's address in `server`.
    fn run(server: &str, script: &str) -> Self {
        let (sender, log) = channel();
        let metrics = WindowMetrics {
            width: 400.0,
            height: 300.0,
            screen_width: 800.0,
            screen_height: 600.0,
            scale: 1.0,
            font_scale: 1.0,
            direction: LayoutDirection::LeftToRight,
        };
        let runtime = Runtime::new(
            Recorder(sender),
            Arc::default(),
            &[],
            metrics,
            Preferences {
                color_scheme: ColorScheme::Light,
                reduced_motion: false,
                high_contrast: false,
                accent_color: 0xff12_3456,
                accent_text_color: 0xffff_ffff,
            },
            Native::default(),
            None,
        );
        runtime.load_script(BUNDLE.as_slice(), "file:///app.js");
        let app = Self { runtime, log };
        app.then(&format!(
            "{PRELUDE}\nglobalThis.server = '{server}';\n{script}"
        ));
        app
    }

    fn then(&self, script: &str) {
        self.runtime.load_script(script.to_owned(), "test.js");
    }

    fn next(&self) -> String {
        self.log.recv_timeout(LONG).expect("nothing was logged")
    }
}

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

/// The headers, in lowercase, and the body after an empty line, with bytes that
/// aren't ASCII escaped.
fn read_request(connection: &TcpStream) -> String {
    let mut reader = BufReader::new(connection);
    let mut request = String::new();
    let mut length = 0;
    loop {
        let start = request.len();
        reader.read_line(&mut request).unwrap();
        let line = request[start..].to_lowercase();
        if let Some(value) = line.strip_prefix("content-length: ") {
            length = value.trim().parse().unwrap();
        }
        if start > 0 {
            request.replace_range(start.., &line);
        }
        if line.trim().is_empty() {
            break;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    request + &body.escape_ascii().to_string()
}

fn write(mut connection: &TcpStream, headers: &str, body: &[u8]) {
    let length = body.len();
    let start =
        format!("HTTP/1.1 {headers}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n");
    connection.write_all(start.as_bytes()).unwrap();
    connection.write_all(body).unwrap();
}

/// Sends back what it receives.
fn echo() -> String {
    serve(|request, connection| write(&connection, "200 OK", request.as_bytes()))
}

#[test]
fn sends_methods_headers_and_bodies() {
    let app = App::run(
        &echo(),
        "send('put', `${server}/path`, {body: 'ciào \\ud83d', headers: {'X-Name': 'Value'}});",
    );
    let received = app.next();
    assert!(
        received.starts_with("load 200 PUT /path HTTP/1.1"),
        "{received}"
    );
    assert!(received.contains("\r\nx-name: value\r\n"), "{received}");
    assert!(
        received.contains("\r\ncontent-type: text/plain;charset=utf-8\r\n"),
        "{received}"
    );
    assert!(
        received.ends_with("\r\n\r\nci\\xc3\\xa0o \\xef\\xbf\\xbd"),
        "{received}"
    );

    app.then(
        "send('POST', server, {
            body: new Uint8Array([0, 255, 65]),
            headers: {'content-type': 'image/png'},
        });",
    );
    let received = app.next();
    assert!(
        received.contains("\r\ncontent-type: image/png\r\n"),
        "{received}"
    );
    assert!(received.ends_with("\r\n\r\n\\x00\\xffA"), "{received}");

    app.then("send('POST', server);");
    let received = app.next();
    assert!(received.contains("\r\ncontent-length: 0\r\n"), "{received}");
    // Unless a redirect turns it into another method.
    let redirect = serve(|request, connection| {
        if request.starts_with("POST ") {
            write(&connection, "302 Found\r\nLocation: /", b"");
        } else {
            write(&connection, "200 OK", request.as_bytes());
        }
    });
    app.then(&format!("send('POST', '{redirect}');"));
    let received = app.next();
    assert!(received.starts_with("load 200 GET / "), "{received}");
    assert!(!received.contains("content-length"), "{received}");

    // Browsers leave the body out.
    app.then("send('GET', server, {body: 'body'});");
    let received = app.next();
    assert!(received.ends_with("\r\n\r\n"), "{received}");
}

/// Sends back the messages it gets.
fn echo_messages() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for connection in listener.incoming() {
            let mut socket = tungstenite::accept(connection.unwrap()).unwrap();
            thread::spawn(move || {
                while let Ok(message) = socket.read() {
                    if message.is_text() || message.is_binary() {
                        socket.send(message).unwrap();
                    }
                }
            });
        }
    });
    format!("ws://{address}")
}

/// Opens a WebSocket, and logs what happens to it.
const OPEN_SOCKET: &str = "
    function open(url) {
        const socket = new WebSocket(url, 'chat');
        socket.onopen = () => console.log(`open ${socket.readyState}`);
        socket.onerror = () => console.log('error');
        socket.onclose = ({code, reason}) =>
            console.log(`close ${code} ${reason} ${socket.readyState}`);
        socket.onmessage = ({data}) => {
            if (data instanceof Blob) {
                const reader = new FileReader();
                reader.onload = () => console.log(`blob ${data.size} ${reader.result}`);
                reader.readAsText(data);
            } else if (data instanceof ArrayBuffer) {
                console.log(`bytes ${new Uint8Array(data)}`);
            } else {
                console.log(`text ${data}`);
            }
        };
        return socket;
    }
";

#[test]
fn talks_over_web_sockets() {
    let app = App::run(
        &echo_messages(),
        &format!("{OPEN_SOCKET} globalThis.socket = open(server);"),
    );
    assert_eq!(app.next(), "open 1");
    app.then(
        "socket.send('ciào \\ud83d');
        socket.send(new Uint8Array([0, 255, 65]).subarray(1));
        socket.send(new Blob(['a blob']));
        socket.ping();",
    );
    assert_eq!(app.next(), "text ciào \u{fffd}");
    assert_eq!(app.next(), "bytes 255,65");
    assert_eq!(app.next(), "bytes 97,32,98,108,111,98");

    app.then("socket.binaryType = 'blob'; socket.send(new Blob(['a blob']).slice(2));");
    assert_eq!(app.next(), "blob 4 blob");
    app.then("socket.binaryType = 'arraybuffer'; socket.send(new Uint8Array([1]));");
    assert_eq!(app.next(), "bytes 1");

    app.then("socket.close(4001, 'done'); console.log(`closing ${socket.readyState}`);");
    assert_eq!(app.next(), "closing 2");
    assert_eq!(app.next(), "close 4001 done 3");
    // Nothing happens to it any more.
    app.then("socket.send('text'); socket.close(); console.log('fine');");
    assert_eq!(app.next(), "fine");
}

#[test]
fn says_why_web_sockets_fail() {
    let server = serve(|_, connection| write(&connection, "404 Not Found", b""));
    let app = App::run(
        &server.replace("http", "ws"),
        &format!("{OPEN_SOCKET} open(server);"),
    );
    assert_eq!(app.next(), "error");
    assert_eq!(
        app.next(),
        "close 1006 the server didn't open a WebSocket, but answered 404 Not Found 3"
    );
    // This one never answers.
    let silent = serve(|_, mut connection| {
        let _ = connection.read(&mut [0]);
    });
    app.then(&format!("open('{silent}').close();"));
    assert_eq!(app.next(), "error");
    assert_eq!(app.next(), "close 1006 closed before it was connected 3");
    app.then(&format!(
        "const other = open('{}'); other.onopen = () => other.close(5);",
        echo_messages()
    ));
    assert_eq!(app.next(), "error");
    assert_eq!(app.next(), "close 1006 a socket can't be closed with 5 3");
}

/// Makes a file for a test, and returns its address.
fn file(name: &str, content: &[u8]) -> Url {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, content).unwrap();
    Url::from_file_path(path).unwrap()
}

#[test]
fn sends_blobs() {
    let app = App::run(
        &echo(),
        "const blob = new Blob(['<ciào>'], {type: 'text/html'});
        const post = (body, headers) => fetch(server, {method: 'POST', body, headers})
            .then(response => response.text())
            .then(console.log);
        post(blob)
            .then(() => post(blob.slice(1, 3), {'Content-Type': 'text/css'}))
            .then(() => post(blob.slice(1, 1)));",
    );
    let received = app.next();
    assert!(
        received.contains("\r\ncontent-type: text/html\r\n"),
        "{received}"
    );
    assert!(received.ends_with("\r\n\r\n<ci\\xc3\\xa0o>"), "{received}");
    let received = app.next();
    assert!(
        received.contains("\r\ncontent-type: text/css\r\n"),
        "{received}"
    );
    assert!(received.ends_with("\r\n\r\nci"), "{received}");
    let received = app.next();
    assert!(received.contains("\r\ncontent-length: 0\r\n"), "{received}");
    assert!(!received.contains("content-type"), "{received}");
}

#[test]
fn sends_files() {
    let app = App::run(
        &echo(),
        &format!(
            "send('PUT', server, {{body: {{uri: '{}'}}, headers: {{'content-type': 'a/b'}}}});",
            file("a file.txt", b"content")
        ),
    );
    let received = app.next();
    assert!(received.contains("\r\ncontent-type: a/b\r\n"), "{received}");
    assert!(received.ends_with("\r\n\r\ncontent"), "{received}");

    let missing = file("missing.txt", b"");
    let path = missing.to_file_path().unwrap();
    fs::remove_file(&path).unwrap();
    app.then(&format!(
        "const request = send('PUT', server, {{body: {{uri: '{missing}'}}}});
        request.onloadend = () => console.log(request.responseText);",
    ));
    assert_eq!(app.next(), "error 0 ");
    let reason = app.next();
    let expected = format!("failed to read {}", path.display());
    assert!(reason.contains(&expected), "{reason}");
}

#[test]
fn sends_forms() {
    let app = App::run(
        &echo(),
        &format!(
            "const form = new FormData();
            form.append('naïve\\r\\nname', 'ciào');
            form.append('number', 1);
            form.append('files', {{uri: '{}', name: 'à/b.png', type: 'image/png'}});
            form.append('files', {{uri: '{}'}});
            form.append('files', {{uri: 'data:text/plain;base64,aGk=', name: 'c.txt'}});
            globalThis.post = (body, headers) => fetch(server, {{method: 'POST', body, headers}})
                .then(response => response.text())
                .then(console.log, error => console.log(error.message));
            post(form);",
            file("photo.png", b"\x89PNG\r\n"),
            file("nothing", b""),
        ),
    );
    let received = app.next();
    let (headers, body) = received.split_once("\r\n\r\n").unwrap();
    let boundary = headers
        .split_once("\r\ncontent-type: multipart/form-data; boundary=")
        .and_then(|(_, rest)| rest.lines().next())
        .unwrap();
    let expected = [
        "--{}",
        "content-disposition: form-data; name=\"naïve%0D%0Aname\"",
        "",
        "ciào",
        "--{}",
        "content-disposition: form-data; name=\"number\"",
        "",
        "1",
        "--{}",
        "content-disposition: form-data; name=\"files\"; filename=\"%C3%A0_b.png\"",
        "content-type: image/png",
        "",
        "[photo]",
        "--{}",
        "content-disposition: form-data; name=\"files\"",
        "",
        "",
        "--{}",
        "content-disposition: form-data; name=\"files\"; filename=\"c.txt\"",
        "",
        "hi",
        "--{}--",
        "",
    ]
    .join("\r\n")
    .replace("{}", boundary)
    .as_bytes()
    .escape_ascii()
    .to_string()
    .replace("[photo]", "\\x89PNG\\r\\n");
    assert_eq!(body, expected);

    // Without the boundary, and with one.
    app.then(
        "const small = new FormData();
        small.append('a', 'b');
        post(small, {'Content-Type': 'multipart/form-data'})
            .then(() => post(small, {'Content-Type': 'multipart/form-data; boundary=\"xyz\"'}))
            .then(() => post(new FormData()));",
    );
    let received = app.next();
    assert!(
        received.contains("\r\ncontent-type: multipart/form-data; boundary=thinpane-"),
        "{received}"
    );
    let received = app.next();
    assert!(received.contains("\r\n\r\n--xyz\\r\\n"), "{received}");
    assert!(received.ends_with("b\\r\\n--xyz--\\r\\n"), "{received}");
    let received = app.next();
    assert!(received.contains("\r\n\r\n--thinpane-"), "{received}");

    app.then(
        "const unsupported = new FormData();
        unsupported.append('blob', new Blob(['a']));
        post(unsupported);",
    );
    assert_eq!(
        app.next(),
        "Forms can only have text, and files with a `uri`."
    );
}

#[test]
fn reports_uploads() {
    // More than the system keeps for a slow server.
    const SIZE: u64 = 100_000_000;
    // Longer than between two reports.
    const PAUSE: Duration = Duration::from_millis(300);
    let watch = "
        request.upload.onprogress = ({loaded, total, lengthComputable}) =>
            console.log(`${loaded} ${total} ${lengthComputable}`);";
    let app = App::run(
        &echo(),
        &format!("var request = send('POST', server, {{body: 'ciào'}}); {watch}"),
    );
    assert_eq!(app.next(), "5 5 true");
    assert!(app.next().starts_with("load 200"));

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let (connection, _) = listener.accept().unwrap();
        thread::sleep(PAUSE);
        let mut reader = BufReader::new(&connection);
        let mut line = String::new();
        while line != "\r\n" {
            line.clear();
            reader.read_line(&mut line).unwrap();
        }
        io::copy(&mut reader.take(SIZE), &mut io::sink()).unwrap();
        write(&connection, "200 OK", b"");
    });
    let address_of_file = file("large", b"");
    let path = address_of_file.to_file_path().unwrap();
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(SIZE)
        .unwrap();
    let start = Instant::now();
    app.then(&format!(
        "var request = send('PUT', 'http://{address}', {{body: {{uri: '{address_of_file}'}}}}); {watch}"
    ));
    let mut reports = Vec::new();
    loop {
        let message = app.next();
        if message == "load 200 " {
            break;
        }
        let sent = message.strip_suffix(&format!(" {SIZE} true")).unwrap();
        reports.push(sent.parse::<u64>().unwrap());
    }
    let most = start.elapsed().as_millis() / 100 + 1;
    assert!(
        reports.len() >= 2 && reports.len() as u128 <= most,
        "{reports:?}"
    );
    assert!(reports.is_sorted_by(|a, b| a < b), "{reports:?}");
    assert_eq!(reports.last(), Some(&SIZE));
    fs::remove_file(path).unwrap();
}

#[test]
fn reads_responses() {
    let server = serve(|request, connection| {
        if request.starts_with("GET /start ") {
            write(&connection, "302 Found\r\nLocation: /end", b"");
        } else {
            write(
                &connection,
                "404 Not Found\r\nX-Twice: 1\r\nX-Twice: 2",
                br#"{"a": [1]}"#,
            );
        }
    });
    let app = App::run(
        &server,
        "const request = send('GET', `${server}/start`, {responseType: 'json'});
        request.onloadend = () => {
            console.log(request.responseURL);
            console.log(request.getResponseHeader('X-Twice'));
        };",
    );
    assert_eq!(app.next(), r#"load 404 {"a":[1]}"#);
    assert_eq!(app.next(), format!("{server}/end"));
    assert_eq!(app.next(), "1, 2");

    app.then("send('GET', server, {responseType: 'arraybuffer'});");
    let bytes = br#"{"a": [1]}"#.map(|byte| byte.to_string()).join(",");
    assert_eq!(app.next(), format!("load 404 bytes {bytes}"));
    app.then("send('HEAD', server);");
    assert_eq!(app.next(), "load 404 ");
}

#[test]
fn decodes_text() {
    let server = serve(|request, connection| {
        let (kind, text): (_, &[u8]) = match request.split(' ').nth(1).unwrap() {
            "/latin" => ("text/plain; Charset=\"ISO-8859-1\"", b"ci\xe0o"),
            "/japanese" => ("text/plain;charset=shift_jis", b"\x93\xfa\x96\x7b"),
            "/unknown" => ("text/plain;charset=nonsense", "ciào".as_bytes()),
            "/marked" => ("text/plain", "\u{feff}ciào".as_bytes()),
            _ => ("text/plain", b"cut off \xf0\x9f"),
        };
        write(
            &connection,
            &format!("200 OK\r\nContent-Type: {kind}"),
            text,
        );
    });
    let app = App::run(&server, "");
    for (path, text) in [
        ("latin", "ciào"),
        ("japanese", "日本"),
        ("unknown", "ciào"),
        ("marked", "ciào"),
        ("", "cut off \u{fffd}"),
    ] {
        app.then(&format!("send('GET', `${{server}}/{path}`);"));
        assert_eq!(app.next(), format!("load 200 {text}"));
        app.then(&format!(
            "send('GET', `${{server}}/{path}`, {{onprogress: () => {{}}}});"
        ));
        assert_eq!(app.next(), format!("load 200 {text}"));
    }
}

/// Sends a part of the body each time it's told to.
fn serve_parts(headers: &'static str, parts: &'static [&'static [u8]]) -> (String, Sender<()>) {
    let (next, waiting) = channel();
    let waiting = Mutex::new(waiting);
    let server = serve(move |_, mut connection| {
        let start = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n{headers}\r\n");
        connection.write_all(start.as_bytes()).unwrap();
        for part in parts {
            waiting.lock().unwrap().recv().unwrap();
            connection.write_all(part).unwrap();
        }
    });
    (server, next)
}

const LOG_PROGRESS: &str = "
    onprogress({target, loaded, total, lengthComputable}) {
        const text = target.responseType === '' ? target.responseText : '';
        console.log(`${loaded}/${lengthComputable ? total : '?'} ${text}`);
    }
";

#[test]
fn shows_text_as_it_comes() {
    // The parts split a character.
    let (server, next) = serve_parts("Content-Length: 6\r\n", &[b"a\xf0\x9f", b"\x91\x8bb"]);
    let app = App::run(
        &server,
        &format!("send('GET', server, {{{LOG_PROGRESS}}});"),
    );
    next.send(()).unwrap();
    assert_eq!(app.next(), "3/6 a");
    next.send(()).unwrap();
    assert_eq!(app.next(), "6/6 a👋b");
    assert_eq!(app.next(), "load 200 a👋b");
}

#[test]
fn reports_download_progress() {
    let (server, next) = serve_parts("", &[b"abc", b"de"]);
    let app = App::run(
        &server,
        &format!(
            "const request = send('GET', server, {{responseType: 'arraybuffer', {LOG_PROGRESS}}});
            request.addEventListener('readystatechange', () => {{
                if (request.readyState === 2) {{
                    console.log('headers');
                }}
            }});"
        ),
    );
    assert_eq!(app.next(), "headers");
    // Longer than it waits between reports.
    thread::sleep(Duration::from_millis(150));
    next.send(()).unwrap();
    assert_eq!(app.next(), "3/? ");
    next.send(()).unwrap();
    assert_eq!(app.next(), "5/? ");
    assert_eq!(app.next(), "load 200 bytes 97,98,99,100,101");
}

#[test]
fn says_what_went_wrong() {
    // The system never gives this port to anyone, such as another test.
    let closed = "127.0.0.1:1";
    let app = App::run(
        &format!("http://{closed}"),
        "const request = send('GET', server);
        request.onloadend = () => console.log(request.responseText);",
    );
    assert_eq!(app.next(), "error 0 ");
    let reason = app.next();
    assert!(reason.contains("refused"), "{reason}");

    let silent = serve(|_, _connection| thread::sleep(LONG));
    app.then(&format!("send('GET', '{silent}', {{timeout: 100}});"));
    assert_eq!(app.next(), "timeout 0 ");
}

/// Never stops sending, until the connection is closed.
fn serve_endlessly() -> (String, Receiver<()>) {
    let (stopped, has_stopped) = channel();
    let server = serve(move |_, mut connection| {
        connection.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        while connection.write_all(&[b'a'; 100]).is_ok() {
            thread::sleep(Duration::from_millis(1));
        }
        stopped.send(()).unwrap();
    });
    (server, has_stopped)
}

#[test]
fn aborts() {
    let (server, has_stopped) = serve_endlessly();
    let app = App::run(
        &server,
        "const request = send('GET', server, {
            onprogress() {
                request.abort();
                console.log(`state ${request.readyState}`);
            },
        });",
    );
    assert_eq!(app.next(), "abort 0 ");
    assert_eq!(app.next(), "state 0");
    has_stopped.recv_timeout(LONG).unwrap();
    // Nothing else comes of it, and the next one works.
    app.then(&format!("send('GET', '{}');", echo()));
    assert!(app.next().starts_with("load 200 GET / "));
}

#[test]
fn stops_requests_with_the_runtime() {
    let (server, has_stopped) = serve_endlessly();
    let app = App::run(
        &server,
        "send('GET', server, {onprogress: () => console.log('progress')});",
    );
    assert_eq!(app.next(), "progress");
    drop(app);
    has_stopped.recv_timeout(LONG).unwrap();
}

#[test]
fn keeps_cookies() {
    let server = serve(|request, connection| {
        let cookie = request.lines().find(|line| line.starts_with("cookie:"));
        write(
            &connection,
            "200 OK\r\nSet-Cookie: name=value",
            cookie.unwrap_or("none").as_bytes(),
        );
    });
    let app = App::run(&server, "send('GET', server);");
    assert_eq!(app.next(), "load 200 none");
    app.then("send('GET', server);");
    assert_eq!(app.next(), "load 200 cookie: name=value");
    app.then("send('GET', server, {withCredentials: false});");
    assert_eq!(app.next(), "load 200 none");
}

/// Answers with some text, some JSON or bytes that aren't text.
fn serve_files() -> String {
    serve(|request, connection| {
        let (headers, body): (_, &[u8]) = match request.split(' ').nth(1).unwrap() {
            "/text" => ("200 OK\r\nContent-Type: text/plain", "ciào 👋".as_bytes()),
            "/json" => (
                "201 Created\r\nContent-Type: application/json",
                r#"{"text": "ciào"}"#.as_bytes(),
            ),
            "/bytes" => ("200 OK\r\nContent-Type: a/b, c/d", &[0, 255, 128]),
            "/empty" => ("204 No Content", b""),
            _ => ("404 Not Found", b"nothing here"),
        };
        write(&connection, headers, body);
    })
}

#[test]
fn fetches() {
    let server = serve_files();
    let app = App::run(
        &server,
        "async function log(read) {
            try {
                console.log(await read());
            } catch (error) {
                console.log(`${error.name}: ${error.message}`);
            }
        }",
    );
    for (script, expected) in [
        ("(await fetch(`${server}/text`)).text()", "ciào 👋"),
        (
            "(await (await fetch(`${server}/json`)).json()).text",
            "ciào",
        ),
        (
            "String(new Uint8Array(await (await fetch(`${server}/bytes`)).arrayBuffer()))",
            "0,255,128",
        ),
        ("(await (await fetch(`${server}/text`)).blob()).size", "10"),
        (
            "(await (await fetch(`${server}/text`)).blob()).type",
            "text/plain",
        ),
        ("`[${await (await fetch(`${server}/empty`)).text()}]`", "[]"),
        // Not finding something isn't an error.
        ("(await fetch(server)).ok", "false"),
        ("(await fetch(server)).text()", "nothing here"),
        ("(await fetch(`${server}/json`)).status", "201"),
        (
            "(await fetch(`${server}/json`)).headers.get('Content-Type')",
            "application/json",
        ),
        (
            "fetch('http://127.0.0.1:1')",
            "TypeError: Network request failed",
        ),
    ] {
        app.then(&format!("log(async () => {script});"));
        assert_eq!(app.next(), expected, "{script}");
    }
    app.then("fetch(`${server}/text`).then(response => console.log(response.url));");
    assert_eq!(app.next(), format!("{server}/text"));
}

#[test]
fn posts_with_fetch() {
    let app = App::run(
        &echo(),
        "fetch(server, {
            method: 'POST',
            headers: {'Content-Type': 'application/json'},
            body: JSON.stringify([1, 2]),
        }).then(response => response.text()).then(console.log);",
    );
    let received = app.next();
    assert!(received.starts_with("POST / "), "{received}");
    assert!(
        received.contains("\r\ncontent-type: application/json\r\n"),
        "{received}"
    );
    assert!(received.ends_with("\r\n\r\n[1,2]"), "{received}");
}

#[test]
fn aborts_fetches() {
    let (server, has_stopped) = serve_endlessly();
    let app = App::run(
        &server,
        "const controller = new AbortController();
        const fail = error => console.log(error.name);
        fetch(server, {signal: controller.signal}).catch(fail);
        setTimeout(() => {
            controller.abort();
            fetch(server, {signal: controller.signal}).catch(fail);
        }, 100);",
    );
    // The second never starts.
    assert_eq!(app.next(), "AbortError");
    assert_eq!(app.next(), "AbortError");
    has_stopped.recv_timeout(LONG).unwrap();
    assert!(
        has_stopped
            .recv_timeout(Duration::from_millis(100))
            .is_err()
    );
}

/// Logs what's in a blob.
const READ: &str = "
    function read(blob, method = 'readAsText', ...options) {
        const reader = new FileReader();
        reader.onload = () => {
            const {result} = reader;
            console.log(result instanceof ArrayBuffer ? `bytes ${new Uint8Array(result)}` : result);
        };
        reader.onerror = () => console.log(`error: ${reader.error.message}`);
        reader[method](blob, ...options);
    }
";

#[test]
fn makes_and_reads_blobs() {
    let app = App::run(
        "",
        &format!(
            "{READ}
            const blob = new Blob(['ciào', ' 👋'], {{type: 'text/a,b'}});
            console.log(`${{blob.size}} ${{blob.type}}`);
            read(blob);
            read(blob, 'readAsText', 'latin1');
            read(blob, 'readAsText', 'nonsense');
            read(blob, 'readAsDataURL');
            read(blob.slice(0, 2), 'readAsArrayBuffer');
            // From one slice of another.
            read(new Blob(['<', blob.slice(1).slice(0, 3), blob.slice(-4), '>']));
            read(new Blob());"
        ),
    );
    for expected in [
        "10 text/a,b",
        "ciào 👋",
        "ciÃ\u{a0}o ðŸ‘‹",
        "ciào 👋",
        "data:text/a%2Cb;base64,Y2nDoG8g8J+Riw==",
        "bytes 99,105",
        "<ià👋>",
        "",
    ] {
        assert_eq!(app.next(), expected);
    }

    app.then(
        "const closed = new Blob(['a']);
        // A copy that doesn't keep the data.
        const {blobId, offset, size} = closed.data;
        closed.close();
        read({data: {blobId, offset, size}});",
    );
    assert_eq!(app.next(), "error: The blob is closed or invalid.");

    app.then(
        "(async () => {
            const blob = new Blob(['<é>']);
            const bytes = await blob.bytes();
            console.log(`${bytes} ${bytes.buffer.byteLength}`);
            // It's a copy.
            new Uint8Array(await blob.arrayBuffer()).fill(65);
            console.log(await blob.text());
            blob.close();
            await blob.arrayBuffer().catch(error => console.log(error.message));
        })();",
    );
    assert_eq!(app.next(), "60,195,169,62 4");
    assert_eq!(app.next(), "<é>");
    assert!(app.next().contains("closed"));
}

#[test]
fn opens_the_addresses_of_blobs() {
    let app = App::run(
        "",
        "const blob = new Blob(['<ciào>']);
        console.log(URL.createObjectURL(blob));
        console.log(URL.createObjectURL(blob.slice(1, 3)));",
    );
    let blobs = app.runtime.blobs();
    assert_eq!(blobs.open(&app.next()).unwrap().read().unwrap(), "<ciào>");
    assert_eq!(blobs.open(&app.next()).unwrap().read().unwrap(), "ci");

    app.then(
        "const closed = new Blob(['a']);
        const address = URL.createObjectURL(closed);
        closed.close();
        console.log(address);",
    );
    let error = blobs.open(&app.next()).unwrap_err();
    assert!(error.contains("closed"), "{error}");
}

#[test]
fn reads_and_sends_blobs_in_files() {
    let app = App::run(&echo(), READ);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("blob.txt");
    fs::write(&path, "<ciào>").unwrap();
    let (id, size) = app.runtime.blobs().add_file(path.clone());
    app.then(&format!(
        "globalThis.file = new Blob();
        file.data = {{blobId: '{id}', offset: 0, size: {size}, type: 'text/a'}};
        read(file);"
    ));
    assert_eq!(app.next(), "<ciào>");
    app.then("read(file.slice(1, 3, 'text/a'), 'readAsDataURL');");
    assert_eq!(app.next(), "data:text/a;base64,Y2k=");
    app.then("read(file.slice(1, 3), 'readAsArrayBuffer');");
    assert_eq!(app.next(), "bytes 99,105");
    // Together with something else it's a copy.
    app.then("read(new Blob([file.slice(1), '!']));");
    assert_eq!(app.next(), "ciào>!");
    app.then(
        "fetch(server, {method: 'POST', body: file.slice(1, 3)})
            .then(response => response.text())
            .then(console.log);",
    );
    let sent = app.next();
    assert!(sent.ends_with("\r\n\r\nci"), "{sent}");

    fs::write(&path, "<").unwrap();
    app.then("file.arrayBuffer().catch(({name, message}) => console.log(`${name}: ${message}`));");
    let error = app.next();
    assert!(error.starts_with("NotReadableError: "), "{error}");
    app.then("read(file);");
    let error = app.next();
    assert!(error.ends_with("blob.txt: it became shorter"), "{error}");

    let (id, size) = app.runtime.blobs().add_file(path.with_file_name(""));
    assert_eq!(size, 0);
    app.then(&format!(
        "read({{data: {{blobId: '{id}', offset: 0, size: 0}}}});"
    ));
    let error = app.next();
    assert!(error.ends_with("it isn't a file"), "{error}");
}

#[test]
fn frees_blobs_nobody_has() {
    let app = App::run(
        &serve_files(),
        &format!(
            "{READ}
            globalThis.kept = {{}};
            // Copies that don't keep the data.
            globalThis.copies = [];
            function copy({{data: {{blobId, offset, size}}}}) {{
                copies.push({{data: {{blobId, offset, size}}}});
            }}
            async function load() {{
                const blob = await (await fetch(`${{server}}/text`)).blob();
                copy(blob);
                kept.slice = blob.slice(0, 2);
                copy(await (await fetch(`${{server}}/text`)).blob());
                copy(new Blob(['made']));
            }}
            load().then(() => console.log('loaded'));"
        ),
    );
    assert_eq!(app.next(), "loaded");
    // Nothing says how many collections it takes.
    for index in [1, 2] {
        let is_freed = (0..100).any(|_| {
            app.then(&format!("gc(); read(copies[{index}]);"));
            app.next() == "error: The blob is closed or invalid."
        });
        assert!(is_freed);
    }
    // A slice keeps all of the data.
    app.then("read(copies[0]);");
    assert_eq!(app.next(), "ciào 👋");
}
