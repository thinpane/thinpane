//! What an app that scripts use prints. It goes to a file, as it's mostly not about what the
//! scripts do.

use std::{
    env,
    fmt::{self, Display, Formatter},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// How many of the last lines say why an app ended, and how long they can be together.
const LAST_LINES: usize = 20;
const LAST_BYTES: u64 = 8 * 1024;

pub struct Log {
    path: PathBuf,
    /// Reads what's new since the last time.
    file: BufReader<File>,
    news: News,
    /// Whether the last line is of an error.
    is_in_error: bool,
}

#[derive(Default)]
struct News {
    errors: usize,
    others: usize,
}

impl Log {
    /// Starts an empty one.
    pub fn new(path: &Path) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        File::create(path)?;
        Ok(Self {
            path: path.to_owned(),
            file: BufReader::new(File::open(path)?),
            news: News::default(),
            is_in_error: false,
        })
    }

    /// For what the app prints. All that writes to it adds to the end.
    pub fn writer(&self) -> io::Result<File> {
        OpenOptions::new().append(true).open(&self.path)
    }

    /// Counts what's new, of which this many errors are told otherwise.
    pub fn read(&mut self, told: usize) -> io::Result<()> {
        let mut line = Vec::new();
        while self.file.read_until(b'\n', &mut line)? > 0 {
            // Like ours, and those of Rust's compiler.
            if line.starts_with(b"error: ") || line.starts_with(b"error[") {
                self.is_in_error = true;
                self.news.errors += 1;
            } else if !(self.is_in_error && matches!(line[0], b' ' | b'>' | b'\n')) {
                // The code and the stack of an error are part of it.
                self.is_in_error = false;
                self.news.others += 1;
            }
            line.clear();
        }
        self.news.errors = self.news.errors.saturating_sub(told);
        Ok(())
    }

    /// Leaves out all but the errors, as there's always something when an app starts.
    pub fn skip_others(&mut self) {
        self.news.others = 0;
    }

    /// Says in one line what's new, if anything is.
    pub fn take_news(&mut self) -> Option<String> {
        let News { errors, others } = std::mem::take(&mut self.news);
        let count = |count, what: &str| match count {
            1 => format!("1 {what}"),
            _ => format!("{count} {what}s"),
        };
        let news = match (errors, others) {
            (0, 0) => return None,
            (_, 0) => count(errors, "error"),
            (0, _) => count(others, "line"),
            _ => format!(
                "{} and {}",
                count(errors, "error"),
                count(others, "other line")
            ),
        };
        Some(format!("Logged {news}: {}", Shown(&self.path)))
    }

    /// How it ends, which can say why the app did. It's empty if nothing was printed.
    pub fn end(&self) -> io::Result<String> {
        let mut file = File::open(&self.path)?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(LAST_BYTES)))?;
        let mut end = Vec::new();
        file.read_to_end(&mut end)?;
        let end = String::from_utf8_lossy(&end);
        let lines: Vec<_> = end.trim_end().lines().collect();
        Ok(lines[lines.len().saturating_sub(LAST_LINES)..].join("\n"))
    }
}

/// A path from the current folder, if it's in there.
pub struct Shown<'a>(pub &'a Path);

impl Display for Shown<'_> {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let folder = env::current_dir().unwrap_or_default();
        self.0
            .strip_prefix(folder)
            .unwrap_or(self.0)
            .display()
            .fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn tells_what_is_new() {
        let path = env::temp_dir().join(format!("thinpane-log-{}", std::process::id()));
        let mut log = Log::new(&path).unwrap();
        let mut writer = log.writer().unwrap();
        let mut news = |text: &str, told| {
            writer.write_all(text.as_bytes()).unwrap();
            log.read(told).unwrap();
            let news = log.take_news()?;
            Some(news.split_once(": ").unwrap().0.to_owned())
        };
        assert_eq!(news("", 0), None);
        assert_eq!(news("one\n", 0).unwrap(), "Logged 1 line");
        let errors = "error: one\n\n> 1 | two\n  at two\nerror[E1]: three\nfour\n\n";
        assert_eq!(
            news(errors, 0).unwrap(),
            "Logged 2 errors and 2 other lines"
        );
        assert_eq!(news(errors, 1).unwrap(), "Logged 1 error and 2 other lines");
        assert_eq!(news("error: one\n", 1), None);

        let many: Vec<_> = (0..5000).map(|line| line.to_string()).collect();
        writer.write_all(many.join("\n").as_bytes()).unwrap();
        assert_eq!(log.end().unwrap(), many[4980..].join("\n"));
        fs::remove_file(path).unwrap();
    }
}
