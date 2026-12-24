//! Sends requests from JavaScript to servers on this computer.

use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{
        Arc, LazyLock, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use runtime::{Delegate, ImageSizePromise, JsError, LogLevel, Runtime, WindowMetrics};

/// Longer than anything here takes.
const LONG: Duration = Duration::from_secs(20);

/// Any app sets up `XMLHttpRequest`.
static BUNDLE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let bundle = Path::new(env!("CARGO_TARGET_TMPDIR")).join("networking.js");
    test_bundle::bundle("crates/runtime/tests/app/index.js", &bundle);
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

    fn transaction_ready(&self) {}

    fn frame_requested(&self) {}

    fn image_size_requested(&self, _: String, _: ImageSizePromise) {
        unreachable!("nothing asks for one");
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
            scale: 1.0,
        };
        let runtime = Runtime::new(Recorder(sender), metrics);
        runtime.load_script(&BUNDLE, "file:///app.js");
        let app = Self { runtime, log };
        app.then(&format!(
            "{PRELUDE}\nglobalThis.server = '{server}';\n{script}"
        ));
        app
    }

    fn then(&self, script: &str) {
        self.runtime.load_script(script.as_bytes(), "test.js");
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

#[test]
fn refuses_bodies_it_cannot_send() {
    let app = App::run(
        &echo(),
        "const form = new FormData();
        form.append('name', 'value');
        try {
            send('POST', server, {body: form});
        } catch (error) {
            console.log(error.message);
        }",
    );
    let message = app.next();
    assert!(message.contains("can't send `formData` data"), "{message}");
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
    // Nobody listens there any more.
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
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
        reader.onload = () => console.log(reader.result);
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
}

#[test]
fn frees_blobs_nobody_has() {
    let app = App::run(
        &serve_files(),
        &format!(
            "{READ}
            const kept = {{}};
            // Copies that don't keep the data.
            const copies = [];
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
            load().then(() => setTimeout(() => {{
                gc();
                copies.forEach(blob => read(blob));
            }}, 50));"
        ),
    );
    // A slice keeps all of the data.
    assert_eq!(app.next(), "ciào 👋");
    assert_eq!(app.next(), "error: The blob is closed or invalid.");
    assert_eq!(app.next(), "error: The blob is closed or invalid.");
}
