//! What `@thinpane/clipboard` does in Rust.

mod files;
mod html;
mod image;

use thinpane_native::{
    Error, Module, Native,
    clipboard::{self, Content, Format},
};

use crate::image::{Copied, Kind};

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
                ..Content::default()
            })
        })
        .task("hasText", || {
            let formats = clipboard::formats()?;
            Ok(formats.contains(&Format::Text) || formats.contains(&Format::Html))
        })
        .task("getImage", image)
        .task("setImage", |base64: String| {
            clipboard::write(Content {
                image: Some(image::to_png(&base64)?.into()),
                ..Content::default()
            })
        })
        .task("hasImage", || {
            Ok(clipboard::formats()?.contains(&Format::Image))
        })
        .task("getFiles", || {
            Ok(files::only_files(&clipboard::read(Format::Files)?.files))
        })
        .task("setFiles", |addresses: Vec<String>| {
            clipboard::write(Content {
                files: files::check(&addresses)?,
                ..Content::default()
            })
        });
    Native {
        modules: vec![module],
        ..Native::default()
    }
}

/// Empty if there's none.
fn text() -> Result<String, Error> {
    if let Some(text) = clipboard::read(Format::Text)?.text {
        return Ok(text);
    }
    let html = clipboard::read(Format::Html)?.html;
    Ok(html.map(|html| html::to_text(&html)).unwrap_or_default())
}

/// Empty if there's none.
fn html() -> Result<String, Error> {
    if let Some(html) = clipboard::read(Format::Html)?.html {
        return Ok(html);
    }
    let text = clipboard::read(Format::Text)?.text;
    Ok(text.map(|text| html::from_text(&text)).unwrap_or_default())
}

fn image(kind: Kind, quality: f32) -> Result<Option<Copied>, Error> {
    let image = clipboard::read(Format::Image)?.image;
    image
        .map(|image| image::convert(&image, kind, quality))
        .transpose()
}
