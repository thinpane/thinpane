//! Sends JavaScript's HTTP requests, and tells it what comes of them.

use std::{
    collections::HashMap,
    mem,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use cxx::UniquePtr;
use encoding_rs::{Decoder, Encoding, UTF_8};
use network::{Client, Error, Event, Request, Response, Sending};

use crate::ffi::{BodyKind, HttpHeader, HttpRequest, NetworkResponse, RequestBody, ResponseKind};

/// How often JavaScript is told how much of a file was downloaded.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// The requests of a runtime. Dropping this cancels them.
#[derive(Default)]
pub struct Requests {
    client: Client,
    sending: Arc<Mutex<HashMap<i32, Sending>>>,
}

pub fn new_requests() -> Box<Requests> {
    Box::default()
}

impl Requests {
    pub fn send(&self, id: i32, request: HttpRequest, response: UniquePtr<NetworkResponse>) {
        let mut receiver = Receiver::new(&request, response);
        let request = match to_request(request) {
            Ok(request) => request,
            Err(error) => return receiver.receive(Event::Failed(error)),
        };
        // The request can end before it's in the map, and waits for that.
        let mut sending = self.sending.lock().unwrap();
        let unfinished = self.sending.clone();
        let handle = self.client.send(request, move |event| {
            let is_last = matches!(event, Event::Done | Event::Failed(_));
            receiver.receive(event);
            if is_last {
                unfinished.lock().unwrap().remove(&id);
            }
        });
        sending.insert(id, handle);
    }

    /// Does nothing if the request has ended.
    pub fn cancel(&self, id: i32) {
        self.sending.lock().unwrap().remove(&id);
    }

    pub fn clear_cookies(&self) -> bool {
        self.client.clear_cookies()
    }
}

impl Drop for Requests {
    fn drop(&mut self) {
        // The network's thread can have the map too.
        self.sending.lock().unwrap().clear();
    }
}

fn to_request(request: HttpRequest) -> Result<Request, Error> {
    let mut headers: Vec<_> = request
        .headers
        .into_iter()
        .map(|header| (header.name, header.value))
        .collect();
    let has_body = !matches!(request.method.as_str(), "GET" | "HEAD");
    let body = match request.body {
        RequestBody {
            kind: BodyKind::Text,
            data,
        } if has_body => {
            let is_typed = headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("content-type"));
            if !is_typed {
                let kind = "text/plain;charset=UTF-8";
                headers.push(("content-type".to_owned(), kind.to_owned()));
            }
            data.into_bytes()
        }
        RequestBody {
            kind: BodyKind::Base64,
            data,
        } if has_body => BASE64_STANDARD
            .decode(data)
            .map_err(|error| Error::Other(format!("the body isn't valid base64: {error}")))?,
        _ => Vec::new(),
    };
    Ok(Request {
        method: request.method,
        url: request.url,
        headers,
        body: body.into(),
        // JavaScript's zero means that there's none.
        timeout: (request.timeout_ms > 0.0)
            .then(|| Duration::from_millis(request.timeout_ms as u64)),
        uses_cookies: request.uses_cookies,
    })
}

/// Turns what comes from the network into what JavaScript expects.
struct Receiver {
    response: ResponseHandle,
    body: Body,
    /// The response's MIME type, or empty.
    kind: String,
    reports_progress: bool,
    loaded: u64,
    total: Option<u64>,
    reported: Instant,
}

struct ResponseHandle(UniquePtr<NetworkResponse>);

// SAFETY: it passes everything on to JavaScript's thread.
unsafe impl Send for ResponseHandle {}

enum Body {
    /// Text is decoded as it comes. This is what JavaScript doesn't have yet.
    Text {
        decoder: Decoder,
        text: String,
    },
    Binary {
        bytes: Vec<u8>,
        is_blob: bool,
    },
}

impl Receiver {
    fn new(request: &HttpRequest, response: UniquePtr<NetworkResponse>) -> Self {
        Self {
            response: ResponseHandle(response),
            body: match request.response_kind {
                ResponseKind::Text => Body::Text {
                    decoder: UTF_8.new_decoder(),
                    text: String::new(),
                },
                kind => Body::Binary {
                    bytes: Vec::new(),
                    is_blob: kind == ResponseKind::Blob,
                },
            },
            kind: String::new(),
            reports_progress: request.reports_progress,
            loaded: 0,
            total: None,
            reported: Instant::now(),
        }
    }

    fn receive(&mut self, event: Event) {
        match event {
            Event::Response(response) => self.start(response),
            Event::Data(data) => {
                self.loaded += data.len() as u64;
                match &mut self.body {
                    Body::Text { decoder, text } => {
                        decode(decoder, &data, text, false);
                        if self.reports_progress {
                            self.send_part();
                        }
                    }
                    Body::Binary { bytes, .. } => {
                        bytes.extend_from_slice(&data);
                        if self.reports_progress && self.reported.elapsed() >= PROGRESS_INTERVAL {
                            self.report_progress();
                        }
                    }
                }
            }
            Event::Done => self.finish(),
            Event::Failed(error) => {
                let timed_out = error == Error::TimedOut;
                self.response().failed(error.to_string(), timed_out);
            }
        }
    }

    fn start(&mut self, response: Response) {
        self.total = response.length;
        self.reported = Instant::now();
        self.kind = response
            .headers
            .iter()
            .find(|(name, _)| name == "content-type")
            .map(|(_, value)| value.clone())
            .unwrap_or_default();
        if let Body::Text { decoder, .. } = &mut self.body {
            *decoder = encoding(&self.kind).new_decoder();
        }
        let headers = join_repeated(response.headers);
        self.response()
            .started(response.status, response.url, headers);
    }

    fn finish(&mut self) {
        match &mut self.body {
            Body::Text { decoder, text } => {
                // A character can be cut off at the end.
                decode(decoder, &[], text, true);
                if !self.reports_progress {
                    let text = mem::take(text);
                    self.response().received(text);
                } else if !text.is_empty() {
                    self.send_part();
                }
            }
            Body::Binary { bytes, is_blob } => {
                let bytes = mem::take(bytes);
                let is_blob = *is_blob;
                if self.reports_progress {
                    self.report_progress();
                }
                if is_blob {
                    let kind = mem::take(&mut self.kind);
                    self.response().received_blob(bytes, kind);
                } else {
                    self.response().received(BASE64_STANDARD.encode(bytes));
                }
            }
        }
        self.response().completed();
    }

    fn send_part(&mut self) {
        let Body::Text { text, .. } = &mut self.body else {
            return;
        };
        let text = mem::take(text);
        let (loaded, total) = self.progress();
        self.response().received_part(text, loaded, total);
    }

    fn report_progress(&mut self) {
        self.reported = Instant::now();
        let (loaded, total) = self.progress();
        self.response().progressed(loaded, total);
    }

    fn progress(&self) -> (f64, f64) {
        let total = self.total.map_or(-1.0, |total| total as f64);
        (self.loaded as f64, total)
    }

    fn response(&mut self) -> std::pin::Pin<&mut NetworkResponse> {
        self.response.0.pin_mut()
    }
}

fn decode(decoder: &mut Decoder, bytes: &[u8], text: &mut String, is_last: bool) {
    let length = decoder
        .max_utf8_buffer_length(bytes.len())
        .expect("the bytes are in memory, and text is at most three times as long");
    text.reserve(length);
    let _ = decoder.decode_to_string(bytes, text, is_last);
}

/// What a MIME type says text is encoded as.
fn encoding(kind: &str) -> &'static Encoding {
    kind.split(';')
        .skip(1)
        .filter_map(|parameter| parameter.split_once('='))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("charset"))
        .and_then(|(_, label)| Encoding::for_label(label.trim().trim_matches('"').as_bytes()))
        .unwrap_or(UTF_8)
}

/// JavaScript gets one value for each name.
fn join_repeated(headers: Vec<(String, String)>) -> Vec<HttpHeader> {
    let mut joined: Vec<HttpHeader> = Vec::new();
    for (name, value) in headers {
        match joined.iter_mut().find(|header| header.name == name) {
            Some(header) => {
                header.value.push_str(", ");
                header.value.push_str(&value);
            }
            None => joined.push(HttpHeader { name, value }),
        }
    }
    joined
}
