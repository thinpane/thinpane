//! Turns HTML into plain text and back.

use html5gum::{DefaultEmitter, Token, Tokenizer};

/// Returns about what browsers copy as text.
pub fn to_text(html: &str) -> String {
    let mut emitter = DefaultEmitter::default();
    // Otherwise, what's in scripts looks like tags.
    emitter.naively_switch_states(true);
    let mut text = Text::default();
    for Ok(token) in Tokenizer::new_with_emitter(html, emitter) {
        match token {
            Token::StartTag(tag) => text.open(&tag.name),
            Token::EndTag(tag) => text.close(&tag.name),
            Token::String(content) => text.add(&String::from_utf8_lossy(&content)),
            _ => {}
        }
    }
    text.content
}

pub fn from_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("\r\n", "\n")
        .replace('\n', "<br>")
}

#[derive(Default)]
struct Text {
    content: String,
    /// How many line breaks come before what's next, if there's something.
    breaks: usize,
    /// Whether there's a space before what's next.
    has_space: bool,
    /// Whether the row of a table has a cell already.
    has_cell: bool,
    /// In how many elements that keep their spaces it is.
    preformatted: usize,
    /// The element that it's in, if its content isn't shown.
    hidden: Option<Vec<u8>>,
}

impl Text {
    fn open(&mut self, tag: &[u8]) {
        if self.hidden.is_some() {
            return;
        }
        match tag {
            b"script" | b"style" | b"title" | b"template" => self.hidden = Some(tag.to_vec()),
            b"br" => {
                self.start();
                self.content.push('\n');
            }
            b"pre" => self.preformatted += 1,
            b"tr" => self.has_cell = false,
            b"td" | b"th" => {
                if self.has_cell {
                    self.content.push('\t');
                    self.has_space = false;
                }
                self.has_cell = true;
            }
            _ => {}
        }
        self.separate(tag);
    }

    fn close(&mut self, tag: &[u8]) {
        if let Some(hidden) = &self.hidden {
            if hidden == tag {
                self.hidden = None;
            }
            return;
        }
        if tag == b"pre" {
            self.preformatted = self.preformatted.saturating_sub(1);
        }
        self.separate(tag);
    }

    /// Puts blocks on lines of their own.
    fn separate(&mut self, tag: &[u8]) {
        let breaks = match tag {
            b"p" | b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6" => 2,
            b"address" | b"article" | b"aside" | b"blockquote" | b"dd" | b"div" | b"dl" | b"dt"
            | b"figcaption" | b"figure" | b"footer" | b"form" | b"header" | b"hr" | b"li"
            | b"main" | b"nav" | b"ol" | b"pre" | b"section" | b"table" | b"tr" | b"ul" => 1,
            _ => return,
        };
        self.breaks = self.breaks.max(breaks);
    }

    fn add(&mut self, text: &str) {
        if self.hidden.is_some() {
            return;
        }
        for character in text.chars() {
            if self.preformatted == 0 && character.is_ascii_whitespace() {
                self.has_space = true;
                continue;
            }
            self.start();
            // It only keeps words together.
            self.content.push(match character {
                '\u{a0}' => ' ',
                character => character,
            });
        }
    }

    /// Adds what comes before what's next.
    fn start(&mut self) {
        let is_line_start = self.content.is_empty() || self.content.ends_with(['\n', '\t']);
        if self.breaks > 0 {
            if !self.content.is_empty() {
                // A line break at the end of a block doesn't add an empty line.
                let ended = usize::from(self.content.ends_with('\n'));
                let breaks = self.breaks.saturating_sub(ended);
                self.content.extend((0..breaks).map(|_| '\n'));
            }
        } else if self.has_space && !is_line_start {
            self.content.push(' ');
        }
        self.breaks = 0;
        self.has_space = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_text_of_html() {
        for (html, text) in [
            ("", ""),
            ("a <b>b</b>  \n c", "a b c"),
            ("a <a href=\"https://b.org\">b</a>.", "a b."),
            ("<p>a</p>\n<p>b<br>c</p>", "a\n\nb\nc"),
            ("a<br><br>b", "a\n\nb"),
            ("<div>a<br></div><div>b</div>", "a\nb"),
            ("<h1>a</h1><div><div>b</div></div>c", "a\n\nb\nc"),
            ("<ul>\n<li>a</li>\n<li>b</li>\n</ul>", "a\nb"),
            (
                "<table><tr><td>a</td> <td>b</td></tr><tr><td>c</td></tr></table>",
                "a\tb\nc",
            ),
            ("<pre>a\n  b</pre> c", "a\n  b\nc"),
            ("&lt;a&gt; &amp;&nbsp;&nbsp;&eacute;&#x1f44b;", "<a> &  é👋"),
            (
                "<head><title>a</title><style>b{}</style></head><script>'<p>'</script>c",
                "c",
            ),
            ("a < b &unknown; <unknown>c", "a < b &unknown; c"),
        ] {
            assert_eq!(to_text(html), text, "{html}");
        }
    }

    #[test]
    fn makes_html_of_text() {
        assert_eq!(from_text("a < b\r\n&\n"), "a &lt; b<br>&amp;<br>");
        assert_eq!(to_text(&from_text("a < b\n&")), "a < b\n&");
    }
}
