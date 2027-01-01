//! What an app's `app.json` says about it.

use std::error::Error;

use serde::Deserialize;

/// The fields that only packaging needs aren't here.
#[derive(Debug, Deserialize)]
pub struct Details {
    /// Like `org.example.app`.
    pub id: String,
    /// The one for people.
    pub name: String,
}

impl Details {
    pub fn parse(json: &str) -> Result<Self, Box<dyn Error>> {
        let details: Self =
            serde_json::from_str(json).map_err(|error| format!("app.json is wrong: {error}"))?;
        if !is_valid_id(&details.id) {
            let id = details.id;
            return Err(format!("`{id}` isn't an identifier like `org.example.app`").into());
        }
        Ok(details)
    }
}

/// It has to work as the name of a folder.
fn is_valid_id(id: &str) -> bool {
    let is_valid = |part: &str| {
        let mut characters = part.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
            && characters.all(|other| other.is_ascii_alphanumeric() || "-_".contains(other))
    };
    id.contains('.') && id.split('.').all(is_valid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_identifiers() {
        for id in ["org.example.app", "com.a-b.c_d", "a.1"] {
            assert!(is_valid_id(id), "{id}");
        }
        for id in [
            "", "app", "org..app", "../a.b", "a.b/c", ".a.b", "a.b.", "a.-b",
        ] {
            assert!(!is_valid_id(id), "{id}");
        }
    }

    #[test]
    fn says_what_is_wrong() {
        let problem = |json| Details::parse(json).unwrap_err().to_string();
        assert_eq!(
            problem(r#"{"id": "app", "name": "App"}"#),
            "`app` isn't an identifier like `org.example.app`"
        );
        assert!(
            problem(r#"{"id": "org.example.app"}"#)
                .starts_with("app.json is wrong: missing field `name`")
        );
    }
}
