//! Opens links in the user's browser and other apps.

use std::{thread, time::Duration};

use thinpane_runtime::LinkRequest;
use url::Url;

/// How long to wait for the system to say that it can't open a link. Some
/// systems only answer once the app that opened is closed.
const TIMEOUT: Duration = Duration::from_secs(2);

/// Answers from another thread, since it takes other programs.
pub fn handle(request: LinkRequest) {
    thread::spawn(move || match request {
        LinkRequest::Open(url, promise) => promise.settle(open(&url).map(|()| true)),
        LinkRequest::Check(url, promise) => promise.settle(match parse(&url) {
            Ok(url) => has_app(url.scheme()),
            Err(_) => Ok(false),
        }),
    });
}

fn open(url: &str) -> Result<(), String> {
    let url = parse(url)?;
    open::that_detached_with_timeout(url.as_str(), TIMEOUT)
        .map_err(|error| format!("Failed to open {url}: {error}"))
}

/// Links can come from anyone, and opening a file can run it, so files aren't
/// links here. Phones refuse them too.
fn parse(url: &str) -> Result<Url, String> {
    let parsed = Url::parse(url).map_err(|error| format!("Can't open `{url}`: {error}"))?;
    // `C:\file` counts as an address too.
    if parsed.scheme() == "file" || parsed.scheme().len() == 1 {
        return Err(format!("Can't open `{url}`: it's a file"));
    }
    Ok(parsed)
}

#[cfg(target_os = "linux")]
fn has_app(scheme: &str) -> Result<bool, String> {
    let output = std::process::Command::new("xdg-mime")
        .args(["query", "default", &format!("x-scheme-handler/{scheme}")])
        .output()
        .map_err(|error| format!("Failed to run xdg-mime: {error}"))?;
    Ok(!output.stdout.trim_ascii().is_empty())
}

#[cfg(not(target_os = "linux"))]
fn has_app(scheme: &str) -> Result<bool, String> {
    match scheme {
        "http" | "https" => Ok(true),
        _ => Err(format!(
            "Checking for apps that open `{scheme}` links isn't supported on this system yet."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_links_from_files() {
        for url in [
            "https://example.org/a?b=c",
            "mailto:someone@example.org",
            "tg:x",
        ] {
            assert_eq!(parse(url).unwrap().as_str(), url);
        }
        for url in [
            "",
            "example.org",
            "/bin/sh",
            "--help",
            "file:///bin/sh",
            " FILE:/bin/sh",
            r"C:\a.exe",
            r"\\server\a.exe",
        ] {
            assert!(parse(url).is_err(), "{url}");
        }
    }
}
