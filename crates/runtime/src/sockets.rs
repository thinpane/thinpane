//! Opens JavaScript's WebSockets, and tells it what comes of them.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use cxx::UniquePtr;
use thinpane_network::{Client, Message, Socket, SocketEvent, SocketRequest};

use crate::{
    blobs::Blobs,
    ffi::{BlobSlice, HttpHeader, SocketListener},
};

/// The WebSockets of a runtime. Dropping this ends them. JavaScript can go on using
/// one that has ended, which does nothing.
pub struct Sockets {
    client: Arc<Client>,
    open: Arc<Mutex<HashMap<i32, Socket>>>,
}

struct Listener(UniquePtr<SocketListener>);

// SAFETY: it passes everything on to JavaScript's thread.
unsafe impl Send for Listener {}

impl Listener {
    fn tell(&mut self, event: SocketEvent) {
        let listener = self.0.pin_mut();
        match event {
            SocketEvent::Opened { protocol } => listener.opened(protocol),
            SocketEvent::Text(text) => listener.received_text(text),
            SocketEvent::Binary(data) => listener.received_data(data.into()),
            SocketEvent::Closed { code, reason } => listener.closed(code, reason),
            SocketEvent::Failed(error) => listener.failed(error.to_string()),
        }
    }
}

impl Sockets {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            open: Arc::default(),
        }
    }

    pub fn connect(
        &self,
        id: i32,
        url: String,
        protocols: Vec<String>,
        headers: Vec<HttpHeader>,
        listener: UniquePtr<SocketListener>,
    ) {
        let request = SocketRequest {
            url,
            protocols,
            headers: headers
                .into_iter()
                .map(|header| (header.name, header.value))
                .collect(),
        };
        let mut listener = Listener(listener);
        // The socket can end before it's in the map, and waits for that.
        let mut open = self.open.lock().unwrap();
        let still_open = self.open.clone();
        let socket = self.client.connect(request, move |event| {
            let is_last = matches!(event, SocketEvent::Closed { .. } | SocketEvent::Failed(_));
            listener.tell(event);
            if is_last {
                still_open.lock().unwrap().remove(&id);
            }
        });
        open.insert(id, socket);
    }

    pub fn send_text(&self, id: i32, text: String) {
        self.send(id, Message::Text(text));
    }

    pub fn send_base64(&self, id: i32, data: &str) -> Result<(), base64::DecodeError> {
        let data = BASE64_STANDARD.decode(data)?;
        self.send(id, Message::Binary(data.into()));
        Ok(())
    }

    pub fn send_blob(&self, id: i32, blobs: &Blobs, blob: &BlobSlice) -> Result<(), String> {
        self.send(id, Message::Binary(blobs.get(blob)?.read()?));
        Ok(())
    }

    pub fn ping(&self, id: i32) {
        self.send(id, Message::Ping);
    }

    pub fn close(&self, id: i32, code: u16, reason: String) {
        if let Some(socket) = self.open.lock().unwrap().get(&id) {
            socket.close(code, reason);
        }
    }

    fn send(&self, id: i32, message: Message) {
        if let Some(socket) = self.open.lock().unwrap().get(&id) {
            socket.send(message);
        }
    }
}

impl Drop for Sockets {
    fn drop(&mut self) {
        // The network's thread can have the map too.
        self.open.lock().unwrap().clear();
    }
}

/// How JavaScript gets binary messages.
pub fn encode_base64(data: &[u8]) -> String {
    BASE64_STANDARD.encode(data)
}
