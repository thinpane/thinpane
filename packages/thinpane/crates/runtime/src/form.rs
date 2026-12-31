//! Writes `multipart/form-data`, which is how forms are sent.

use std::hash::{BuildHasher, RandomState};

use crate::ffi::HttpHeader;

/// Returns what separates the parts, and tells the server in the headers. An app
/// that sets the type itself usually leaves it out.
pub fn set_boundary(headers: &mut Vec<(String, String)>) -> String {
    let kind = headers
        .iter_mut()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let Some((_, kind)) = kind else {
        let boundary = random_boundary();
        let kind = format!("multipart/form-data; boundary={boundary}");
        headers.push(("content-type".to_owned(), kind));
        return boundary;
    };
    let given = kind
        .split(';')
        .filter_map(|parameter| parameter.split_once('='))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("boundary"))
        .map(|(_, value)| value.trim().trim_matches('"').to_owned());
    given.unwrap_or_else(|| {
        let boundary = random_boundary();
        kind.push_str("; boundary=");
        kind.push_str(&boundary);
        boundary
    })
}

/// It can't be in what's sent, so nobody may be able to guess it.
fn random_boundary() -> String {
    // The standard library's only source of random numbers.
    let random = || RandomState::new().hash_one(0);
    format!("thinpane-{:016x}{:016x}", random(), random())
}

pub fn before_part(boundary: &str, headers: &[HttpHeader]) -> String {
    let mut text = format!("--{boundary}\r\n");
    for HttpHeader { name, value } in headers {
        // Names of fields can have line breaks. Browsers write them like this.
        let value = value.replace('\r', "%0D").replace('\n', "%0A");
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("\r\n");
    text
}

pub fn end(boundary: &str) -> String {
    format!("--{boundary}--\r\n")
}
