//! Sends JavaScript's HTTP requests, and tells it what comes of them.

use std::{
    collections::HashMap,
    mem,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use cxx::UniquePtr;
use data_url::DataUrl;
use encoding_rs::{Decoder, Encoding, UTF_8};
use thinpane_network::{Body, Client, Error, Event, Request, Response, Sending};
use url::Url;

use crate::{
    blobs::{Blob, Blobs},
    ffi::{BodyKind, BodyPart, HttpHeader, HttpRequest, NetworkResponse, ResponseKind},
    form,
};

/// How often JavaScript is told how much was sent, or how much of a file was
/// downloaded.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// The requests of a runtime. Dropping this cancels them.
pub struct Requests {
    client: Arc<Client>,
    sending: Arc<Mutex<HashMap<i32, Sending>>>,
}

impl Requests {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            sending: Arc::default(),
        }
    }

    pub fn send(
        &self,
        id: i32,
        request: HttpRequest,
        blobs: &Blobs,
        response: UniquePtr<NetworkResponse>,
    ) {
        let mut receiver = Receiver::new(&request, response);
        let request = match to_request(request, blobs) {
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

fn to_request(request: HttpRequest, blobs: &Blobs) -> Result<Request, Error> {
    let mut headers: Vec<_> = request
        .headers
        .into_iter()
        .map(|header| (header.name, header.value))
        .collect();
    let mut body = Body::default();
    // Browsers don't send one with these either.
    if !matches!(request.method.as_str(), "GET" | "HEAD") {
        if request.body.is_form {
            let boundary = form::set_boundary(&mut headers);
            for part in request.body.parts {
                body.push(form::before_part(&boundary, &part.headers));
                add(&mut body, part, blobs)?;
                body.push("\r\n");
            }
            body.push(form::end(&boundary));
        } else {
            for mut part in request.body.parts {
                for HttpHeader { name, value } in mem::take(&mut part.headers) {
                    if !headers
                        .iter()
                        .any(|(other, _)| other.eq_ignore_ascii_case(&name))
                    {
                        headers.push((name, value));
                    }
                }
                add(&mut body, part, blobs)?;
            }
        }
    }
    Ok(Request {
        method: request.method,
        url: request.url,
        headers,
        body,
        // JavaScript's zero means that there's none.
        timeout: (request.timeout_ms > 0.0)
            .then(|| Duration::from_millis(request.timeout_ms as u64)),
        uses_cookies: request.uses_cookies,
    })
}

fn add(body: &mut Body, part: BodyPart, blobs: &Blobs) -> Result<(), Error> {
    match part.kind {
        BodyKind::Base64 => {
            let data = BASE64_STANDARD
                .decode(part.data)
                .map_err(|error| Error::Other(format!("the body isn't valid base64: {error}")))?;
            body.push(data);
        }
        BodyKind::Blob => match blobs.get(&part.blob).map_err(Error::Other)? {
            Blob::Memory(data) => body.push(data),
            Blob::File(path, range) => body.push_part_of_file(&*path, range),
        },
        BodyKind::File => add_file(body, &part.data)?,
        _ => body.push(part.data),
    }
    Ok(())
}

fn add_file(body: &mut Body, address: &str) -> Result<(), Error> {
    if let Ok(url) = DataUrl::process(address) {
        let (data, _) = url
            .decode_to_vec()
            .map_err(|_| Error::Other("a `data:` address isn't valid base64".to_owned()))?;
        body.push(data);
        return Ok(());
    }
    let path = Url::parse(address)
        .ok()
        .filter(|url| url.scheme() == "file")
        .and_then(|url| url.to_file_path().ok())
        .ok_or_else(|| {
            Error::Other(format!(
                "can't send {address}: only `file:` and `data:` addresses work"
            ))
        })?;
    body.push_file(path);
    Ok(())
}

/// Turns what comes from the network into what JavaScript expects.
struct Receiver {
    response: ResponseHandle,
    body: Received,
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

enum Received {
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
                ResponseKind::Text => Received::Text {
                    decoder: UTF_8.new_decoder(),
                    text: String::new(),
                },
                kind => Received::Binary {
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
            Event::Sent { sent, total } => {
                if sent == total || self.reported.elapsed() >= PROGRESS_INTERVAL {
                    self.reported = Instant::now();
                    self.response().sent(sent as f64, total as f64);
                }
            }
            Event::Response(response) => self.start(response),
            Event::Data(data) => {
                self.loaded += data.len() as u64;
                match &mut self.body {
                    Received::Text { decoder, text } => {
                        decode(decoder, &data, text, false);
                        if self.reports_progress {
                            self.send_part();
                        }
                    }
                    Received::Binary { bytes, .. } => {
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
        if let Received::Text { decoder, .. } = &mut self.body {
            *decoder = encoding(&self.kind).new_decoder();
        }
        let headers = join_repeated(response.headers);
        self.response()
            .started(response.status, response.url, headers);
    }

    fn finish(&mut self) {
        match &mut self.body {
            Received::Text { decoder, text } => {
                // A character can be cut off at the end.
                decode(decoder, &[], text, true);
                if !self.reports_progress {
                    let text = mem::take(text);
                    self.response().received(text);
                } else if !text.is_empty() {
                    self.send_part();
                }
            }
            Received::Binary { bytes, is_blob } => {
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
        let Received::Text { text, .. } = &mut self.body else {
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
