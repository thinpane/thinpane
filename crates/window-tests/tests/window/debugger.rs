//! Debugs an app like React Native DevTools do, through Metro.

use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use thinpane_network::{Client, Message, Socket, SocketEvent, SocketRequest};
use thinpane_testing::{App, Picture};

use crate::{
    assert_picture,
    development::{open_other, wait_until_printed},
    output,
};

const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
/// `BLUE` while JavaScript is stopped.
const DARK_BLUE: [u8; 3] = [0, 0, 153];

struct DevTools {
    /// What they debug.
    app: App,
    socket: Socket,
    messages: Receiver<Value>,
    _client: Client,
}

impl DevTools {
    fn connect(app: App, server: &str) -> Self {
        let client = Client::default();
        let (sender, messages) = channel();
        let request = SocketRequest {
            url: page(server),
            ..SocketRequest::default()
        };
        let socket = client.connect(request, move |event| match event {
            SocketEvent::Text(text) => {
                let _ = sender.send(serde_json::from_str(&text).unwrap());
            }
            SocketEvent::Opened { .. } => {
                let _ = sender.send(Value::Null);
            }
            SocketEvent::Failed(error) => panic!("DevTools can't connect: {error}"),
            _ => {}
        });
        let mut tools = Self {
            app,
            socket,
            messages,
            _client: client,
        };
        // Until it's open.
        tools.wait_for(Value::is_null);
        tools
    }

    fn send(&self, id: u32, method: &str, params: Value) {
        let message = json!({"id": id, "method": method, "params": params});
        self.socket.send(Message::Text(message.to_string()));
    }

    /// Skips the others.
    #[track_caller]
    fn wait_for(&mut self, is_right: impl Fn(&Value) -> bool) -> Value {
        let mut found = None;
        self.app.run_until(
            || {
                found = self.messages.try_iter().find(&is_right);
                found.is_some()
            },
            || "the message never came".to_owned(),
        );
        found.unwrap()
    }

    /// Waits for the answer.
    #[track_caller]
    fn ask(&mut self, id: u32, method: &str, params: Value) -> Value {
        self.send(id, method, params);
        let answer = self.wait_for(|message| message["id"] == id);
        assert!(answer.get("error").is_none(), "{answer}");
        answer["result"].clone()
    }

    #[track_caller]
    fn wait_for_event(&mut self, method: &str) -> Value {
        self.wait_for(|message| message["method"] == method)["params"].clone()
    }

    /// Waits until JavaScript stops at a breakpoint, and shows that in the app.
    #[track_caller]
    fn wait_until_paused(&mut self) -> (Value, Picture) {
        let event = self.wait_for_event("Debugger.paused");
        let message = json!({"message": "Paused in debugger"});
        self.ask(100, "Overlay.setPausedInDebuggerMessage", message);
        let picture = self
            .app
            .wait_for(|picture| picture.pixel(200, 100) == DARK_BLUE);
        (event, picture)
    }
}

/// The address to debug the app, which Metro knows after a moment.
fn page(server: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let mut connection = TcpStream::connect(server).unwrap();
        // It's closed after the answer.
        write!(
            connection,
            "GET /json/list HTTP/1.0\r\nHost: {server}\r\n\r\n"
        )
        .unwrap();
        let mut answer = String::new();
        connection.read_to_string(&mut answer).unwrap();
        let (_, pages) = answer.split_once("\r\n\r\n").unwrap();
        let pages: Value = serde_json::from_str(pages).unwrap();
        if let Some(url) = pages[0]["webSocketDebuggerUrl"].as_str() {
            return url.to_owned();
        }
        assert!(Instant::now() < deadline, "Metro never saw the app");
        thread::sleep(Duration::from_millis(50));
    }
}

fn open(printed: &str) -> DevTools {
    let printed = output(printed);
    let mut app = open_other(
        "crates/window-tests/app/debugger.js",
        "Debugger",
        &printed,
        (400, 200),
    );
    app.wait_for(|picture| picture.pixel(200, 100) == BLUE);
    wait_until_printed(&printed, "Script: http://");
    let printed = fs::read_to_string(printed).unwrap();
    let (_, url) = printed.split_once("Script: http://").unwrap();
    let (server, _) = url.split_once('/').unwrap();
    let mut tools = DevTools::connect(app, server);
    tools.ask(1, "ReactNativeApplication.enable", json!({}));
    tools.ask(2, "Runtime.enable", json!({}));
    tools.ask(3, "Debugger.enable", json!({}));
    tools
}

#[test]
fn stops_at_breakpoints() {
    let mut tools = open("debugger.log");
    tools.app.click(200, 100);
    let (paused, picture) = tools.wait_until_paused();
    assert_picture("Paused", &picture);
    // What's in a variable there.
    let frame = &paused["callFrames"][0];
    assert_eq!(frame["functionName"], "press");
    let next = json!({"callFrameId": frame["callFrameId"], "expression": "next"});
    let next = tools.ask(4, "Debugger.evaluateOnCallFrame", next);
    assert_eq!(next["result"]["value"], "#00ff00");

    // A click goes on, and is only for that.
    tools.app.click(200, 100);
    tools.wait_for_event("Debugger.resumed");
    tools.ask(5, "Overlay.setPausedInDebuggerMessage", json!({}));
    tools
        .app
        .wait_for(|picture| picture.pixel(200, 100) == GREEN);
    assert!(tools.app.close().success());
}

#[test]
fn stays_connected_when_the_app_reloads() {
    let mut tools = open("debugger-reload.log");
    tools.app.click(200, 100);
    tools.wait_until_paused();
    // Even now.
    tools.send(4, "Page.reload", json!({}));
    tools
        .app
        .wait_for(|picture| picture.pixel(200, 100) == BLUE);
    tools.wait_for_event("Runtime.executionContextsCleared");
    let logged = tools.wait_for(|message| {
        message["method"] == "Runtime.consoleAPICalled"
            && message["params"]["args"][0]["value"] == "An object"
    });
    let object = &logged["params"]["args"][1];
    let preview = &object["preview"]["properties"][0];
    assert_eq!(
        (&preview["name"], &preview["value"]),
        (&json!("answer"), &json!("42"))
    );
    let sum = tools.ask(5, "Runtime.evaluate", json!({"expression": "20 + 22"}));
    assert_eq!(sum["result"]["value"], 42);

    // The window closes too.
    tools.app.click(200, 100);
    tools.wait_until_paused();
    assert!(tools.app.close().success());
}
