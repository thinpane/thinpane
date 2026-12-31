//! Uses an app as a script says, for `thinpane drive`.

use std::{
    any::Any,
    fmt::Display,
    io::Write,
    iter::Peekable,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    process::Command,
    str::Chars,
    time::Duration,
};

use crate::{
    App, Key,
    elements::{Query, Role, State},
    keyring::Keyring,
    log::{Log, Shown},
};

/// How long the app has to show something once it has a window. Metro may have to bundle all of
/// it first.
const LOAD_TIME: Duration = Duration::from_secs(60);

/// How long it has to close its windows at the end.
const CLOSE_TIME: Duration = Duration::from_secs(2);

/// Starting an app can take as long as building it.
const BUILD_TIME: Duration = Duration::from_secs(60 * 60);

pub struct Options {
    /// Unless the app chooses it.
    pub size: Option<(i32, i32)>,
    /// How long each step can wait for the app.
    pub timeout: Duration,
    /// Where what the app prints goes.
    pub log: PathBuf,
}

#[derive(Debug, PartialEq)]
enum Step {
    /// All of them, or those with what's in them.
    Elements(Option<Query>),
    Click(Query),
    RightClick(Query),
    Hover(Query),
    /// To the right and down.
    DragBy(Query, i32, i32),
    DragTo(Query, Query),
    /// Into something, or else what has the keyboard.
    Type(Option<Query>, String),
    Key(Vec<Key>, Key),
    /// By this many clicks of the wheel.
    Scroll(Query, i32),
    /// For what can't be waited for.
    Pause(Duration),
    Wait(Query),
    Gone(Query),
    Screenshot(PathBuf),
}

/// What to do, with the lines that say so.
pub(crate) struct Script(Vec<(String, Step)>);

impl Script {
    pub fn parse(script: &str) -> Result<Self, String> {
        let mut steps = Vec::new();
        for (index, line) in script.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let place = format!("line {}: {line}", index + 1);
            let step = parse(line).map_err(|problem| format!("{place}\n{problem}"))?;
            steps.push((place, step));
        }
        Ok(Self(steps))
    }

    /// Does each step, until one fails. The app can be used further after that.
    pub fn run(
        self,
        app: &mut App,
        timeout: Duration,
        output: &mut impl Write,
    ) -> Result<(), String> {
        app.set_timeout(timeout);
        app.is_brief = true;
        for (place, step) in self.0 {
            // Nobody may be there any more for the rest.
            output.flush().map_err(|error| error.to_string())?;
            attempt(&place, || run(app, step, output))?
                .map_err(|error| format!("{place}\n{error}"))?;
        }
        // The last step can still make it fail.
        attempt("after the last line", || app.wait_until_still())
    }
}

/// An app that scripts can use, one after another.
pub(crate) struct OpenApp {
    pub app: App,
    log: Log,
}

impl OpenApp {
    /// Starts it, and waits until it shows something.
    pub fn new(mut command: Command, options: &Options) -> Result<Self, String> {
        const PROBLEM: &str = "the app didn't start";
        let to_text = |error| format!("{} can't be written: {error}", Shown(&options.log));
        let log = Log::new(&options.log).map_err(to_text)?;
        command
            .stdout(log.writer().map_err(to_text)?)
            .stderr(log.writer().map_err(to_text)?);
        let size = options.size.map(Into::into);
        let app = attempt(PROBLEM, || {
            App::launch_with(command, size, 1.0, true, Keyring::default())
        })?;
        let mut open = Self { app, log };
        let app = &mut open.app;
        let shown = attempt(PROBLEM, || {
            app.set_timeout(BUILD_TIME);
            app.wait_for(|_| true);
            app.set_timeout(LOAD_TIME);
            // There's always the window.
            app.wait_for_elements(|elements| elements.iter().count() > 1);
        });
        match shown {
            Ok(()) => {
                let _ = open.log.read(0);
                open.log.skip_others();
                Ok(open)
            }
            // The app has said why itself then.
            Err(problem) if open.app.uncaught > 0 => Err(problem),
            Err(problem) => Err(open.with_log(&problem)),
        }
    }

    pub fn run(
        &mut self,
        script: Script,
        timeout: Duration,
        output: &mut impl Write,
        notes: &mut impl Write,
    ) -> Result<(), String> {
        // Whoever reads them may be gone, which `output` notices.
        let mut note = |text: &str| drop(writeln!(notes, "{text}"));
        let earlier = self.app.take_errors();
        if !earlier.is_empty() {
            let errors = earlier.join("\n\n");
            note(&format!(
                "Since the last script, the app didn't catch an error:\n{errors}\n"
            ));
        }
        let before = self.app.uncaught;
        let result = script.run(&mut self.app, timeout, output);
        let uncaught = self.app.uncaught - before;
        let _ = self.log.read(earlier.len() + uncaught);
        if let Some(news) = self.log.take_news() {
            note(&news);
        }
        result.map_err(|problem| {
            if uncaught > 0 {
                problem
            } else if self.app.ended().is_some() {
                self.with_log(&problem)
            } else if !earlier.is_empty() {
                let problem = problem.trim_end();
                format!("{problem}\n\nThat may be because of the error above.")
            } else {
                problem
            }
        })
    }

    pub fn close(&mut self) -> Result<(), String> {
        attempt("the app didn't end well", || self.app.finish(CLOSE_TIME))
    }

    /// Adds how the log ends to a problem, which may be why.
    pub fn with_log(&self, problem: &str) -> String {
        let problem = problem.trim_end();
        match self.log.end() {
            Ok(end) if !end.is_empty() => format!("{problem}\nThe log ends with:\n{end}"),
            _ => problem.to_owned(),
        }
    }
}

/// What the app doesn't do makes tests panic.
fn attempt<T>(what: &str, act: impl FnOnce() -> T) -> Result<T, String> {
    let to_text = |panic: Box<dyn Any + Send>| match panic.downcast::<String>() {
        Ok(text) => *text,
        Err(panic) => match panic.downcast::<&str>() {
            Ok(text) => (*text).to_owned(),
            Err(_) => "it failed".to_owned(),
        },
    };
    // They only happen while waiting for the app, which changes nothing here.
    catch_unwind(AssertUnwindSafe(act)).map_err(|panic| format!("{what}\n{}", to_text(panic)))
}

/// Says so if something had no effect, which the script goes on after.
fn tell_unless(has_changed: bool, output: &mut impl Write) -> Result<(), String> {
    if !has_changed {
        writeln!(output, "no element changed").map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn run(app: &mut App, step: Step, output: &mut impl Write) -> Result<(), String> {
    match step {
        Step::Elements(query) => {
            if let Some(query) = &query {
                app.wait_until_there(query);
            }
            app.wait_until_still();
            let elements = match &query {
                Some(query) => app.parts(query),
                None => app.elements(),
            };
            write!(output, "{elements}")
                .and_then(|()| output.flush())
                .map_err(|error| error.to_string())?;
        }
        Step::Click(query) => app.click_on(query),
        Step::RightClick(query) => app.right_click_on(query),
        Step::Hover(query) => app.hover_on(query),
        Step::DragBy(query, x, y) => tell_unless(app.drag_by_changes(&query, x, y), output)?,
        Step::DragTo(query, to) => tell_unless(app.drag_to_changes(&query, &to), output)?,
        Step::Type(Some(query), text) => app.type_into(query, &text),
        Step::Type(None, text) => app.type_text(&text),
        Step::Key(held, key) => app.press_key(&held, key),
        Step::Scroll(query, clicks) => {
            tell_unless(app.scroll_changes(&query, clicks), output)?;
        }
        Step::Pause(time) => app.run_for(time),
        Step::Wait(query) => app.wait_until_there(query),
        Step::Gone(query) => app.wait_until_gone(query),
        Step::Screenshot(path) => {
            app.wait_until_still();
            app.use_focused_window();
            let saved = app.wait_for(|_| true).try_save(&path);
            saved.map_err(|error| format!("{} can't be saved: {error}", path.display()))?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Text(String),
}

/// Splits a line into words and quoted texts, which are written as they're printed.
fn split(line: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut rest = line.chars().peekable();
    while let Some(&first) = rest.peek() {
        if first.is_whitespace() {
            rest.next();
        } else if first == '"' {
            rest.next();
            tokens.push(Token::Text(quoted(&mut rest)?));
        } else {
            let mut word = String::new();
            while let Some(letter) = rest.next_if(|letter| !letter.is_whitespace()) {
                word.push(letter);
            }
            tokens.push(Token::Word(word));
        }
    }
    Ok(tokens)
}

fn quoted(rest: &mut Peekable<Chars>) -> Result<String, String> {
    const UNFINISHED: &str = "a quote isn't closed";
    let mut text = String::new();
    loop {
        match rest.next().ok_or(UNFINISHED)? {
            '"' => return Ok(text),
            '\\' => text.push(match rest.next().ok_or(UNFINISHED)? {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'u' => unicode(rest).ok_or("this isn't a letter: write it like \\u{1f44b}")?,
                other @ ('"' | '\\' | '\'') => other,
                other => return Err(format!("\\{other} means nothing: write \\\\ for a \\")),
            }),
            letter => text.push(letter),
        }
    }
}

fn unicode(rest: &mut Peekable<Chars>) -> Option<char> {
    rest.next_if_eq(&'{')?;
    let digits: String = rest.by_ref().take_while(|&letter| letter != '}').collect();
    char::from_u32(u32::from_str_radix(&digits, 16).ok()?)
}

fn parse(line: &str) -> Result<Step, String> {
    const COMMANDS: &str = "the commands are elements, click, right-click, hover, drag, type, \
                            key, scroll, wait, gone, pause and screenshot";
    let (command, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    match command {
        "elements" if rest.is_empty() => Ok(Step::Elements(None)),
        "elements" => Ok(Step::Elements(Some(parse_query(&split(rest)?)?))),
        "click" => Ok(Step::Click(parse_query(&split(rest)?)?)),
        "right-click" => Ok(Step::RightClick(parse_query(&split(rest)?)?)),
        "hover" => Ok(Step::Hover(parse_query(&split(rest)?)?)),
        "drag" => parse_drag(&split(rest)?),
        "wait" => Ok(Step::Wait(parse_query(&split(rest)?)?)),
        "gone" => Ok(Step::Gone(parse_query(&split(rest)?)?)),
        "pause" => {
            let time = rest.parse().ok().map(Duration::try_from_secs_f64);
            let time = time.and_then(Result::ok);
            Ok(Step::Pause(
                time.ok_or("say for how many seconds, like 0.5")?,
            ))
        }
        "type" => {
            let tokens = split(rest)?;
            let Some((Token::Text(text), into)) = tokens.split_last() else {
                return Err("say what to type last, in quotes".to_owned());
            };
            let into = (!into.is_empty()).then(|| parse_query(into)).transpose()?;
            Ok(Step::Type(into, text.clone()))
        }
        "scroll" => {
            const CLICKS: &str = "say last by how many clicks of the wheel, like 3 or -3 for up";
            let tokens = split(rest)?;
            let Some((Token::Word(clicks), on)) = tokens.split_last() else {
                return Err(CLICKS.to_owned());
            };
            let clicks = clicks.parse().map_err(|_| CLICKS)?;
            Ok(Step::Scroll(parse_query(on)?, clicks))
        }
        "key" => {
            let mut keys = rest
                .split('+')
                .map(|name| {
                    Key::from_name(&name.trim().to_lowercase())
                        .ok_or_else(|| format!("there's no key {name:?}: write it like ctrl+enter"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let key = keys.pop().expect("there's always a part");
            Ok(Step::Key(keys, key))
        }
        "screenshot" => match &split(rest)?[..] {
            [Token::Text(path)] => Ok(Step::Screenshot(path.into())),
            [_, ..] => Ok(Step::Screenshot(rest.into())),
            [] => Err("say where to save it, like out.png".to_owned()),
        },
        _ => Err(COMMANDS.to_owned()),
    }
}

fn parse_drag(tokens: &[Token]) -> Result<Step, String> {
    const WHERE: &str = "say where to, like drag \"Edge\" by 50 0, which is to the right and down, \
                         or drag \"a.txt\" to list \"Files\"";
    let is_where =
        |token: &Token| matches!(token, Token::Word(word) if word == "to" || word == "by");
    let at = tokens.iter().position(is_where).ok_or(WHERE)?;
    let query = parse_query(&tokens[..at])?;
    match (&tokens[at], &tokens[at + 1..]) {
        (Token::Word(word), to) if word == "to" => Ok(Step::DragTo(query, parse_query(to)?)),
        (_, [Token::Word(x), Token::Word(y)]) => {
            let [x, y] = [x, y].map(|far| far.parse().map_err(|_| WHERE));
            Ok(Step::DragBy(query, x?, y?))
        }
        _ => Err(WHERE.to_owned()),
    }
}

/// Finds which element is meant, written as it's printed or with only some of that, like
/// `button "Send" focused`. A number says which one of several, from `#1`.
fn parse_query(tokens: &[Token]) -> Result<Query, String> {
    let mut query = Query::default();
    let words: Vec<_> = tokens
        .iter()
        .map_while(|token| match token {
            Token::Word(word) => Some(word.as_str()),
            _ => None,
        })
        .collect();
    // What it's called in messages when it has none.
    if let [Token::Word(word), rest @ ..] = tokens
        && word == "element"
        && !rest.is_empty()
    {
        return parse_query(rest);
    }
    // Some have a few words.
    let role = (1..=words.len())
        .rev()
        .find_map(|count| Some((count, Role::from_name(&words[..count].join(" "))?)));
    let mut rest = tokens;
    if let Some((count, role)) = role {
        query = role.into();
        rest = &tokens[count..];
    }
    rest = match rest {
        [Token::Text(name), rest @ ..] => {
            query = query.with_name(name);
            rest
        }
        [Token::Word(word), Token::Text(part), rest @ ..] if word == "containing" => {
            query = query.with_part(part);
            rest
        }
        _ if role.is_some() => rest,
        [Token::Word(word), ..] => {
            return Err(format!(
                "{word} isn't a role: write names in quotes, like \"Send\" or button \"Send\""
            ));
        }
        _ => return Err("say which element, like \"Send\" or button \"Send\"".to_owned()),
    };
    while let [token, after @ ..] = rest {
        rest = after;
        match token {
            Token::Text(text) => return Err(unexpected(format!("{text:?}"))),
            Token::Word(word) => match (word.as_str(), after) {
                ("with", [Token::Text(content), after @ ..]) => {
                    query = query.with_content(content);
                    rest = after;
                }
                ("hint", [Token::Text(hint), after @ ..]) => {
                    query = query.with_hint(hint);
                    rest = after;
                }
                ("not", [Token::Word(state), after @ ..]) => {
                    let state = State::from_name(state).ok_or_else(|| unexpected(state))?;
                    query = query.without(state);
                    rest = after;
                }
                _ => {
                    if let Some(state) = State::from_name(word) {
                        query = query.with(state);
                    } else if let Some(number) = word.strip_prefix('#') {
                        let number: usize = number.parse().map_err(|_| unexpected(word))?;
                        let index = number.checked_sub(1).ok_or("the first one is #1")?;
                        query = query.nth(index);
                    } else if let Ok(value) = word.parse() {
                        query = query.with_value(value);
                    } else {
                        return Err(unexpected(word));
                    }
                }
            },
        }
    }
    Ok(query)
}

fn unexpected(what: impl Display) -> String {
    format!(
        "{what} isn't expected: after the name come a `hint`, states, a value, `with` a content \
         and a number like #2"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str) -> Result<Query, String> {
        parse_query(&split(text)?)
    }

    #[test]
    fn finds_elements_as_they_are_printed() {
        assert_eq!(query("\"Send\""), Ok("Send".into()));
        assert_eq!(
            query("dialog modal"),
            Ok(Query::from(Role::Dialog).with(State::Modal))
        );
        assert_eq!(
            query("alert dialog \"Sure?\""),
            Ok(Role::AlertDialog.named("Sure?"))
        );
        assert_eq!(
            query("text containing \"a\\n\\\"b\\\" \\u{1f44b}\" #2"),
            Ok(Role::Text.containing("a\n\"b\" 👋").nth(1))
        );
        assert_eq!(
            query("field \"Name\" hint \"Yours\" focused not disabled with \"Bob\""),
            Ok(Role::Field
                .named("Name")
                .with_hint("Yours")
                .with(State::Focused)
                .without(State::Disabled)
                .with_content("Bob"))
        );
        // What it prints about what it looks for can be used too.
        let written = Role::Button
            .containing("S")
            .with_hint("To (all)")
            .with(State::ReadOnly)
            .with_value(-0.5)
            .without(State::Busy)
            .with_content("x")
            .nth(2);
        assert_eq!(query(&written.to_string()), Ok(written));
        let named = Query::from("Send");
        assert_eq!(query(&named.to_string()), Ok(named));
        assert_eq!(query("role 12 \"x\""), Ok(Role::Other(12).named("x")));
    }

    #[test]
    fn understands_commands() {
        assert_eq!(parse("click \"Send\""), Ok(Step::Click("Send".into())));
        assert_eq!(parse("elements"), Ok(Step::Elements(None)));
        assert_eq!(
            parse("elements list \"Chats\""),
            Ok(Step::Elements(Some(Role::List.named("Chats"))))
        );
        assert_eq!(parse("type \"Hi\""), Ok(Step::Type(None, "Hi".to_owned())));
        assert_eq!(
            parse("type field \"To\" \"Bob\""),
            Ok(Step::Type(Some(Role::Field.named("To")), "Bob".to_owned()))
        );
        let edge = || Role::Separator.named("Edge");
        assert_eq!(
            parse("drag separator \"Edge\" by -50 0"),
            Ok(Step::DragBy(edge(), -50, 0))
        );
        assert_eq!(
            parse("drag separator \"Edge\" to list \"to\" #2"),
            Ok(Step::DragTo(edge(), Role::List.named("to").nth(1)))
        );
        assert_eq!(
            parse("key Ctrl+Shift+a"),
            Ok(Step::Key(vec![Key::Ctrl, Key::Shift], Key::A))
        );
        let half = Duration::from_millis(500);
        assert_eq!(parse("pause 0.5"), Ok(Step::Pause(half)));
        assert_eq!(
            parse("scroll list -2"),
            Ok(Step::Scroll(Role::List.into(), -2))
        );
        for path in ["screenshot my picture.png", "screenshot \"my picture.png\""] {
            assert_eq!(parse(path), Ok(Step::Screenshot("my picture.png".into())));
        }
    }

    #[test]
    fn says_what_is_wrong() {
        for (line, problem) in [
            ("pause", "how many seconds"),
            ("pause -1", "how many seconds"),
            ("press \"Send\"", "the commands are"),
            ("click Send", "write names in quotes"),
            ("click", "say which element"),
            ("click \"Send", "a quote isn't closed"),
            ("click \"Send\" loud", "loud isn't expected"),
            ("click \"Send\" #0", "the first one is #1"),
            ("type field \"To\" Bob", "in quotes"),
            ("scroll list", "how many clicks"),
            ("drag \"Edge\"", "say where to"),
            ("drag \"Edge\" by 50", "say where to"),
            ("drag \"Edge\" by a b", "say where to"),
            ("drag \"Edge\" to", "say which element"),
            ("key ctrl+return", "there's no key \"return\""),
        ] {
            let error = parse(line).unwrap_err();
            assert!(error.contains(problem), "{line}: {error}");
        }
    }
}
