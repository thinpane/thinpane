//! What `@thinpane/clipboard` does in Rust.

mod html;

use native::{
    Error, Module, Native,
    clipboard::{self, Content, Format},
};

pub fn native() -> Native {
    let module = Module::new("ThinpaneClipboard")
        .task("getText", text)
        .task("getHtml", html)
        .task("setText", |text: String| {
            clipboard::write(Content {
                text: Some(text),
                ..Content::default()
            })
        })
        .task("setHtml", |html: String| {
            clipboard::write(Content {
                // For apps that only paste text.
                text: Some(html::to_text(&html)),
                html: Some(html),
            })
        })
        .task("hasText", || Ok(!clipboard::formats()?.is_empty()));
    Native {
        modules: vec![module],
        ..Native::default()
    }
}

/// Empty if there's none.
fn text() -> Result<String, Error> {
    if let Some(text) = clipboard::read(Format::Text)? {
        return Ok(text);
    }
    let html = clipboard::read(Format::Html)?;
    Ok(html.map(|html| html::to_text(&html)).unwrap_or_default())
}

/// Empty if there's none.
fn html() -> Result<String, Error> {
    if let Some(html) = clipboard::read(Format::Html)? {
        return Ok(html);
    }
    let text = clipboard::read(Format::Text)?;
    Ok(text.map(|text| html::from_text(&text)).unwrap_or_default())
}
