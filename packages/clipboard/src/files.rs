//! The addresses of files.

use thinpane_native::Error;
use url::Url;

/// Leaves out what's somewhere else, like on the web.
pub fn only_files(addresses: &[String]) -> Vec<String> {
    addresses
        .iter()
        .filter_map(|address| to_file(address))
        .collect()
}

pub fn check(addresses: &[String]) -> Result<Vec<String>, Error> {
    if addresses.is_empty() {
        return Err("there are no files to copy".into());
    }
    addresses
        .iter()
        .map(|address| {
            to_file(address)
                .ok_or_else(|| format!("`{address}` isn't the `file://` address of a file").into())
        })
        .collect()
}

/// Going through a path makes sure that a file always has the same address.
fn to_file(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if url.scheme() != "file" {
        return None;
    }
    let is_folder = url.path().ends_with('/');
    let path = url.to_file_path().ok()?;
    let url = if is_folder {
        Url::from_directory_path(path)
    } else {
        Url::from_file_path(path)
    };
    url.ok().map(String::from)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn finds_files() {
        let addresses = [
            "file:///a/%C3%A9%20%28b%29.txt",
            "https://example.org/a",
            "file://localhost/a/",
            "file://other/a",
            "/a",
            "",
        ]
        .map(String::from);
        assert_eq!(
            only_files(&addresses),
            ["file:///a/%C3%A9%20(b).txt", "file:///a/"]
        );
    }

    #[test]
    fn refuses_what_is_no_file() {
        assert!(check(&[]).is_err());
        assert!(check(&["file:///a".into(), "/b".into()]).is_err());
        assert_eq!(check(&["file:///a".into()]).unwrap(), ["file:///a"]);
    }
}
