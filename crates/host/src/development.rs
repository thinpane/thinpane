//! Gets the app's JavaScript from Metro, which `js/start.js` runs, and asks it where
//! errors come from.

use std::{
    env, mem,
    sync::{Arc, mpsc},
    time::Duration,
};

use network::{Client, Event, Request, Sending};
use runtime::StackFrame;
use serde::{Deserialize, Serialize};
use url::Url;
use winit::event_loop::EventLoopProxy;

use crate::delegate::{Wake, describe, for_terminal};

/// How long JavaScript can wait for Metro after an error. It mostly takes
/// milliseconds.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Where the script is, if the app runs in development mode.
pub fn url() -> Option<Url> {
    let url = env::var("THINPANE_DEV_URL").ok()?;
    Some(Url::parse(&url).expect("`js/start.js` passes a valid address"))
}

pub struct DevServer {
    client: Arc<Client>,
    url: Url,
    proxy: EventLoopProxy<Wake>,
    loading: Option<Sending>,
    /// It never ends. Whatever comes means that the app should reload.
    _reloads: Sending,
}

impl DevServer {
    pub fn new(url: Url, proxy: EventLoopProxy<Wake>) -> Self {
        let client = Arc::new(Client::default());
        let reloads = url.join("/reloads").expect("it's a valid path");
        let reloads = client.send(Request::get(reloads), {
            let proxy = proxy.clone();
            move |event| {
                if let Event::Data(_) = event {
                    let _ = proxy.send_event(Wake::Reload);
                }
            }
        });
        Self {
            client,
            url,
            proxy,
            loading: None,
            _reloads: reloads,
        }
    }

    /// Asks for the script, which comes as [`Wake::Script`].
    pub fn load(&mut self) {
        let proxy = self.proxy.clone();
        let on_response = move |response| match response {
            Ok(Response { status: 200, data }) => {
                let _ = proxy.send_event(Wake::Script(data));
            }
            Ok(Response { data, .. }) => {
                let problem = serde_json::from_slice(&data).map(|Problem { message }| message);
                let message = problem.unwrap_or_else(|_| "Metro failed".to_owned());
                eprintln!("error: {}", for_terminal(message));
            }
            Err(error) => eprintln!("error: failed to load the app from Metro: {error}"),
        };
        // Only the last one matters.
        self.loading = Some(send(
            &self.client,
            Request::get(self.url.clone()),
            on_response,
        ));
    }

    pub fn sources(&self) -> Sources {
        Sources {
            client: self.client.clone(),
            server: self.url.join("/").expect("it's a valid path"),
        }
    }
}

struct Response {
    status: u16,
    data: Vec<u8>,
}

/// What's wrong with the script.
#[derive(Deserialize)]
struct Problem {
    message: String,
}

/// Sends a request, and waits for all of the response.
fn send(
    client: &Client,
    request: Request,
    on_response: impl FnOnce(Result<Response, network::Error>) + Send + 'static,
) -> Sending {
    let mut on_response = Some(on_response);
    let mut response = Response {
        status: 0,
        data: Vec::new(),
    };
    client.send(request, move |event| {
        let result = match event {
            Event::Sent { .. } => return,
            Event::Response(start) => {
                response.status = start.status;
                return;
            }
            Event::Data(data) => {
                response.data.extend_from_slice(&data);
                return;
            }
            Event::Done => Ok(Response {
                status: response.status,
                data: mem::take(&mut response.data),
            }),
            Event::Failed(error) => Err(error),
        };
        if let Some(on_response) = on_response.take() {
            on_response(result);
        }
    })
}

/// Knows which source files the script was made from.
pub struct Sources {
    client: Arc<Client>,
    server: Url,
}

/// Where an error really happened.
pub struct Origin {
    /// The lines around it, with colors for a terminal.
    pub code: Option<String>,
    pub stack: Vec<StackFrame>,
}

impl Sources {
    /// Waits for Metro. Returns nothing if it doesn't know.
    pub fn find(&self, stack: &[StackFrame]) -> Option<Origin> {
        let answer = self.ask(stack)?;
        // Between React Native's own code, the app's would be hard to find.
        let (hidden, shown): (Vec<_>, Vec<_>) =
            answer.stack.into_iter().partition(|frame| frame.collapse);
        if shown.is_empty() {
            // It says little, but the mistake can be there after all.
            let first = hidden.into_iter().next();
            return Some(Origin {
                code: None,
                stack: first.map(Frame::into_stack_frame).into_iter().collect(),
            });
        }
        Some(Origin {
            code: answer.code_frame.map(|frame| frame.content),
            stack: shown.into_iter().map(Frame::into_stack_frame).collect(),
        })
    }

    /// Does the same in a message, where React writes which components it's about.
    pub fn find_in(&self, message: String) -> String {
        if !message.contains(self.server.as_str()) {
            return message;
        }
        let lines: Vec<_> = message
            .lines()
            .map(|line| parse_frame(line).ok_or(line))
            .collect();
        let stack: Vec<_> = lines.iter().flatten().cloned().collect();
        let Some(answer) = self.ask(&stack) else {
            return message;
        };
        let mut found = answer.stack.into_iter();
        let lines: Vec<_> = lines
            .into_iter()
            .filter_map(|line| match line {
                Ok(_) => found
                    .next()
                    .filter(|frame| !frame.collapse)
                    .map(Frame::into_stack_frame)
                    .filter(|frame| frame.line > 0)
                    .map(|frame| format!("    at {}", describe(&frame))),
                Err(text) => Some(text.to_owned()),
            })
            .collect();
        lines.join("\n")
    }

    /// The answer has as many frames, in the same order.
    fn ask(&self, stack: &[StackFrame]) -> Option<Answer> {
        let stack = stack.iter().map(Frame::new).collect();
        let body = serde_json::to_vec(&Trace { stack }).expect("it's only numbers and text");
        let url = self.server.join("symbolicate").expect("it's a valid path");
        let mut request = Request::get(url);
        request.method = "POST".to_owned();
        request.body.push(body);
        request.timeout = Some(TIMEOUT);
        let (sender, receiver) = mpsc::channel();
        let _sending = send(&self.client, request, move |response| {
            let _ = sender.send(response);
        });
        let response = receiver.recv().ok()?.ok()?;
        serde_json::from_slice(&response.data).ok()
    }
}

/// Reads a line like `at App (http://127.0.0.1/index.bundle:12:34)`. React's own
/// components have no numbers.
fn parse_frame(line: &str) -> Option<StackFrame> {
    let (function, place) = line.trim_start().strip_prefix("at ")?.rsplit_once(" (")?;
    let place = place.strip_suffix(')')?;
    let mut parts = place.rsplitn(3, ':');
    let column = parts.next().and_then(|column| column.parse::<i32>().ok());
    let row = parts.next().and_then(|row| row.parse().ok());
    let (file, line, column) = match (parts.next(), row, column) {
        // In text they count from 1.
        (Some(file), Some(row), Some(column)) => (file, row, column - 1),
        _ => (place, 0, 0),
    };
    Some(StackFrame {
        function: function.to_owned(),
        file: file.to_owned(),
        line,
        column,
    })
}

#[derive(Serialize)]
struct Trace {
    stack: Vec<Frame>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    code_frame: Option<CodeFrame>,
    stack: Vec<Frame>,
}

#[derive(Deserialize)]
struct CodeFrame {
    content: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Frame {
    method_name: Option<String>,
    file: Option<String>,
    line_number: Option<i32>,
    column: Option<i32>,
    /// Whether it's in code like React Native's, where the mistake rarely is.
    #[serde(default, skip_serializing)]
    collapse: bool,
}

impl Frame {
    fn new(frame: &StackFrame) -> Self {
        Self {
            method_name: Some(frame.function.clone()),
            file: Some(frame.file.clone()),
            line_number: Some(frame.line),
            column: Some(frame.column),
            collapse: false,
        }
    }

    fn into_stack_frame(self) -> StackFrame {
        StackFrame {
            function: self.method_name.unwrap_or_default(),
            file: self.file.unwrap_or_default(),
            line: self.line_number.unwrap_or_default(),
            column: self.column.unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_frames_of_components() {
        let frame = parse_frame("    at App(Root) (http://127.0.0.1:80/a.bundle//&dev=true:12:34)");
        let frame = frame.unwrap();
        assert_eq!(frame.function, "App(Root)");
        assert_eq!(frame.file, "http://127.0.0.1:80/a.bundle//&dev=true");
        assert_eq!((frame.line, frame.column), (12, 33));
        assert_eq!(parse_frame("    at RCTView (<anonymous>)").unwrap().line, 0);
        for text in ["", "at", "Something is wrong at home (or not)", "at home"] {
            assert!(parse_frame(text).is_none(), "{text}");
        }
    }
}
