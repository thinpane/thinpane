use thinpane_native::{Key, Modifiers, MouseAction};

use super::*;

const SIZE: Size = Size {
    columns: 20,
    rows: 5,
    cell_width: 10,
    cell_height: 20,
};

const NONE: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };
const ALT: Modifiers = Modifiers { alt: true, ..NONE };

fn terminal() -> Terminal {
    Terminal::new(SIZE, 1000, true, Arc::new(Mutex::new(Screen::new())))
}

fn with(output: &str) -> Terminal {
    let mut terminal = terminal();
    terminal.write(output.as_bytes());
    terminal
}

fn sent(terminal: &mut Terminal) -> String {
    joined(terminal.take_effects())
}

fn joined(effects: Effects) -> String {
    let data = effects.data.into_iter().flat_map(|data| data.bytes);
    String::from_utf8(data.collect()).unwrap()
}

/// The same, by whether they're answers.
fn sent_by_kind(terminal: &mut Terminal) -> Vec<(String, bool)> {
    let data = terminal.take_effects().data.into_iter();
    data.map(|data| (String::from_utf8(data.bytes).unwrap(), data.is_answer))
        .collect()
}

/// What a key sends, by its name, place and the letter on it.
fn press(terminal: &mut Terminal, code: &str, text: &str, modifiers: Modifiers) -> String {
    let unmodified = match code {
        "Space" => Some(' '),
        "Slash" => Some('/'),
        _ => code
            .strip_prefix("Key")
            .or(code.strip_prefix("Digit"))
            .and_then(|letter| letter.to_lowercase().chars().next()),
    };
    let key = Key {
        key: if text.is_empty() { code } else { text }.to_owned(),
        code: code.to_owned(),
        text: Some(text.to_owned()).filter(|text| !text.is_empty()),
        unmodified,
        modifiers,
        ..Key::default()
    };
    String::from_utf8(terminal.encode_key(&key, true)).unwrap()
}

#[test]
fn keys_send_what_programs_expect() {
    let mut terminal = terminal();
    for (code, text, modifiers, expected) in [
        ("KeyA", "a", NONE, "a"),
        ("KeyA", "A", SHIFT, "A"),
        ("Digit7", "/", SHIFT, "/"),
        ("KeyE", "é", NONE, "é"),
        ("Space", " ", NONE, " "),
        ("Enter", "\r", NONE, "\r"),
        ("NumpadEnter", "\r", NONE, "\r"),
        ("Tab", "\t", NONE, "\t"),
        ("Tab", "\t", SHIFT, "\x1b[Z"),
        ("Escape", "\x1b", NONE, "\x1b"),
        ("Backspace", "\x08", NONE, "\x7f"),
        ("Backspace", "\x08", CTRL, "\x08"),
        ("Backspace", "\x08", ALT, "\x1b\x7f"),
        ("Delete", "\x7f", NONE, "\x1b[3~"),
        ("ArrowUp", "", NONE, "\x1b[A"),
        ("ArrowLeft", "", CTRL, "\x1b[1;5D"),
        ("ArrowRight", "", SHIFT, "\x1b[1;2C"),
        ("Home", "", NONE, "\x1b[H"),
        ("PageUp", "", NONE, "\x1b[5~"),
        ("F1", "", NONE, "\x1bOP"),
        ("F5", "", NONE, "\x1b[15~"),
        ("F12", "", CTRL, "\x1b[24;5~"),
        ("KeyC", "c", CTRL, "\x03"),
        ("KeyZ", "z", CTRL, "\x1a"),
        ("Space", " ", CTRL, "\0"),
        ("KeyB", "b", ALT, "\x1bb"),
        ("ShiftLeft", "", SHIFT, ""),
        ("ControlLeft", "", CTRL, ""),
        ("", "", NONE, ""),
    ] {
        let data = press(&mut terminal, code, text, modifiers);
        assert_eq!(data, expected, "{code} with {modifiers:?}");
    }
}

#[test]
fn programs_change_what_keys_send() {
    let mut terminal = with("\x1b[?1h");
    assert_eq!(press(&mut terminal, "ArrowUp", "", NONE), "\x1bOA");
    // Kitty's protocol, which tells Ctrl+I from Tab.
    terminal.write(b"\x1b[>1u");
    assert_eq!(press(&mut terminal, "KeyI", "i", CTRL), "\x1b[105;5u");
    assert_eq!(press(&mut terminal, "Escape", "\x1b", NONE), "\x1b[27u");
    assert_eq!(press(&mut terminal, "KeyI", "i", NONE), "i");
    // With letting go of keys.
    terminal.write(b"\x1b[>3u");
    let key = Key {
        key: "ArrowUp".to_owned(),
        code: "ArrowUp".to_owned(),
        ..Key::default()
    };
    assert_eq!(terminal.encode_key(&key, false), b"\x1b[1;1:3A");
    terminal.write(b"\x1b[<2u\x1b[?1l");
    assert_eq!(press(&mut terminal, "ArrowUp", "", NONE), "\x1b[A");
    assert_eq!(terminal.encode_key(&key, false), b"");
}

#[test]
fn dead_keys_send_nothing() {
    let mut terminal = terminal();
    let key = Key {
        key: "Dead".to_owned(),
        code: "BracketLeft".to_owned(),
        unmodified: Some('^'),
        ..Key::default()
    };
    assert_eq!(terminal.encode_key(&key, true), b"");
}

#[test]
fn pastes_lines() {
    let mut terminal = terminal();
    terminal.paste("one\ntwo\r\nthree");
    assert_eq!(sent(&mut terminal), "one\rtwo\rthree");
    terminal.write(b"\x1b[?2004h");
    terminal.paste("one\ntwo");
    assert_eq!(sent(&mut terminal), "\x1b[200~one\ntwo\x1b[201~");
    terminal.paste("");
    terminal.take_effects();
}

#[test]
fn pastes_cannot_end_early_or_be_keys() {
    let mut terminal = with("\x1b[?2004h");
    terminal.paste("a\x1b[201~rm -rf\r\x03\x04\u{9b}201~b\x1bOA");
    let data = sent(&mut terminal);
    let pasted = data
        .strip_prefix("\x1b[200~")
        .and_then(|data| data.strip_suffix("\x1b[201~"))
        .unwrap();
    assert!(!pasted.contains(['\x1b', '\x03', '\x04']), "{pasted:?}");
    assert!(pasted.contains("rm -rf"));
    terminal.write(b"\x1b[?2004l");
    terminal.paste("\x1b[A\x03ä");
    let data = sent(&mut terminal);
    assert!(!data.contains(['\x1b', '\x03']), "{data:?}");
    assert!(data.ends_with('ä'));
}

#[test]
fn output_can_be_cut_anywhere() {
    let output = "ä漢👩‍👩‍👧e\u{301}\x1b[1;38;2;1;2;3mred\x1b[0m\r\n\x1b]0;tïtle\x07\x1b[?1049h\x1b[2;3Hhi\
                  \x1b[?1049l\x1b]8;;https://example.org\x1b\\link\x1b]8;;\x1b\\\x1b[6n";
    let mut whole = with(output);
    let (text, title) = (whole.text(), Some("tïtle"));
    let effects = whole.take_effects();
    assert!(text.contains("red\nlink"), "{text:?}");
    assert_eq!(effects.title.as_deref(), title);
    assert_eq!(joined(effects), "\x1b[2;5R");
    for size in 1..8 {
        let mut terminal = terminal();
        let mut last_title = None;
        let mut data = String::new();
        for part in output.as_bytes().chunks(size) {
            terminal.write(part);
            let effects = terminal.take_effects();
            last_title = effects.title.clone().or(last_title);
            data += &joined(effects);
        }
        assert_eq!(terminal.text(), text, "in parts of {size}");
        assert_eq!((last_title.as_deref(), &*data), (title, "\x1b[2;5R"));
    }
}

#[test]
fn long_lines_wrap_again() {
    let mut terminal = with("0123456789abcdefghijklmnop\r\nsecond");
    let size = |columns, rows| Size {
        columns,
        rows,
        ..SIZE
    };
    let text = terminal.text();
    assert_eq!(text, "0123456789abcdefghijklmnop\nsecond");
    for (columns, rows) in [(5, 5), (40, 2), (1, 1), (300, 100), (20, 5)] {
        terminal.resize(size(columns, rows));
        assert_eq!(terminal.text(), text, "{columns}×{rows}");
    }
    // Programs that ask for it hear of the size.
    terminal.write(b"\x1b[18t\x1b[14t\x1b[16t");
    let answers = "\x1b[8;5;20t\x1b[4;100;200t\x1b[6;20;10t";
    assert_eq!(sent(&mut terminal), answers);
}

#[test]
fn full_screen_programs_leave_the_history_alone() {
    let mut terminal = with("before\r\n\x1b[?1049h\x1b[H\x1b[2Jfull");
    assert!(terminal.is_alternate());
    assert_eq!(terminal.viewport().max_offset, 0);
    assert_eq!(terminal.text(), "full");
    terminal.write(b"\x1b[?1049l");
    assert!(!terminal.is_alternate());
    assert_eq!(terminal.text(), "before");
}

#[test]
fn answers_programs() {
    for (query, answer) in [
        ("\x1b[5n", "\x1b[0n"),
        ("ab\x1b[6n", "\x1b[1;3R"),
        ("\x1b[?2026$p", "\x1b[?2026;2$y"),
        // The colors that it was given.
        ("\x1b]11;?\x1b\\", "\x1b]11;rgb:0000/0000/ffff\x1b\\"),
        ("\x1b[?996n", "\x1b[?997;1n"),
        // The title could be typed this way.
        ("\x1b]0;ls\x07\x1b[21t", ""),
        // The clipboard isn't for programs.
        ("\x1b]52;c;?\x07", ""),
    ] {
        let mut terminal = terminal();
        terminal.set_colors(&dark());
        terminal.write(query.as_bytes());
        assert_eq!(sent(&mut terminal), answer, "{query:?}");
    }
    let attributes = {
        let mut terminal = with("\x1b[c");
        sent(&mut terminal)
    };
    assert!(attributes.starts_with("\x1b[?6"), "{attributes:?}");
}

fn dark() -> Colors {
    Colors {
        text: Rgb {
            r: 255,
            g: 255,
            b: 255,
        },
        background: Rgb { r: 0, g: 0, b: 255 },
        cursor: None,
        palette: [Rgb::default(); 16],
    }
}

#[test]
fn programs_hear_of_dark_mode() {
    let mut terminal = with("\x1b[?2031h");
    terminal.take_effects();
    terminal.set_colors(&dark());
    assert_eq!(sent(&mut terminal), "\x1b[?997;1n");
    terminal.set_colors(&dark());
    assert_eq!(sent(&mut terminal), "");
}

#[test]
fn tells_answers_from_the_user() {
    let answer = |text: &str| (text.to_owned(), true);
    let user = |text: &str| (text.to_owned(), false);

    let mut terminal = with("\x1b[6n\x1b[18t");
    assert_eq!(
        sent_by_kind(&mut terminal),
        [answer("\x1b[1;1R\x1b[8;5;20t")]
    );
    // What it's told without asking each time.
    terminal.write(b"\x1b[?2048h\x1b[?2031h\x1b[?1004h");
    terminal.take_effects();
    terminal.resize(Size {
        columns: 30,
        ..SIZE
    });
    assert_eq!(
        sent_by_kind(&mut terminal),
        [answer("\x1b[48;5;30;100;300t")]
    );
    terminal.set_colors(&dark());
    assert_eq!(sent_by_kind(&mut terminal), [answer("\x1b[?997;1n")]);
    terminal.report_focus(true);
    assert_eq!(sent_by_kind(&mut terminal), [user("\x1b[I")]);

    for (mode, expected) in [
        ("\x1b[?2004l", "one\rtwo"),
        ("\x1b[?2004h", "\x1b[200~one\ntwo\x1b[201~"),
    ] {
        terminal.write(mode.as_bytes());
        terminal.paste("one\ntwo");
        assert_eq!(sent_by_kind(&mut terminal), [user(expected)]);
    }

    // All in order, with answers before and after.
    terminal.write(b"\x1b[5n\x1b[?1002h\x1b[?1006h");
    let key = press(&mut terminal, "KeyA", "a", NONE);
    terminal.send(key.as_bytes());
    let mouse = move_to(MouseAction::Press, Some(Button::Left), 0.0, 0.0);
    let mouse = terminal.encode_mouse(&mouse);
    terminal.send(&mouse);
    terminal.send(b"");
    terminal.write(b"\x1b[5n");
    terminal.paste("b");
    terminal.write(b"\x1b[5n");
    assert_eq!(
        sent_by_kind(&mut terminal),
        [
            answer("\x1b[0n"),
            user("a\x1b[<0;1;1M"),
            answer("\x1b[0n"),
            user("\x1b[200~b\x1b[201~"),
            answer("\x1b[0n"),
        ]
    );
}

#[test]
fn copies_only_if_it_may() {
    let output = b"\x1b]52;c;aGVsbG8=\x07";
    let mut allowed = terminal();
    allowed.write(output);
    assert_eq!(allowed.take_effects().copied.as_deref(), Some("hello"));
    let mut other = Terminal::new(SIZE, 0, false, Arc::new(Mutex::new(Screen::new())));
    other.write(output);
    assert_eq!(other.take_effects().copied, None);
}

fn move_to(action: MouseAction, button: Option<Button>, x: f64, y: f64) -> MouseEvent {
    MouseEvent {
        action,
        button,
        x,
        y,
        modifiers: NONE,
        is_pressed: button.is_some(),
    }
}

#[test]
fn programs_can_have_the_mouse() {
    let mut terminal = terminal();
    let press = move_to(MouseAction::Press, Some(Button::Left), 25.0, 45.0);
    assert!(!terminal.wants_mouse(NONE));
    assert_eq!(terminal.encode_mouse(&press), b"");
    terminal.write(b"\x1b[?1002h\x1b[?1006h");
    assert!(terminal.wants_mouse(NONE) && !terminal.wants_mouse(SHIFT));
    assert_eq!(terminal.encode_mouse(&press), b"\x1b[<0;3;3M");
    let drag = move_to(MouseAction::Move, Some(Button::Left), 5000.0, -3.0);
    assert_eq!(terminal.encode_mouse(&drag), b"\x1b[<32;20;1M");
    // The same cell isn't news.
    assert_eq!(terminal.encode_mouse(&drag), b"");
    let release = move_to(MouseAction::Release, Some(Button::Left), 25.0, 45.0);
    assert_eq!(terminal.encode_mouse(&release), b"\x1b[<0;3;3m");
    let wheel = move_to(MouseAction::Press, Some(Button::WheelDown), 0.0, 0.0);
    assert_eq!(terminal.encode_mouse(&wheel), b"\x1b[<65;1;1M");
    // Only those that want it hear of a mouse that isn't pressed.
    let hover = move_to(MouseAction::Move, None, 100.0, 0.0);
    assert_eq!(terminal.encode_mouse(&hover), b"");
    terminal.write(b"\x1b[?1003h");
    assert_eq!(terminal.encode_mouse(&hover), b"\x1b[<35;11;1M");
}

fn drag(x: f64, y: f64) -> Drag {
    Drag {
        x,
        y,
        is_block: false,
    }
}

#[test]
fn selects_letters_words_and_lines() {
    let mut terminal = with("some words here\r\nand more");
    let mut select = |clicks, from: (f64, f64), to: (f64, f64)| {
        terminal.start_selection(from.0, from.1, clicks);
        if from != to {
            terminal.drag_selection(&drag(to.0, to.1));
        }
        terminal.end_selection();
        terminal.selected_text()
    };
    assert_eq!(select(1, (52.0, 5.0), (52.0, 5.0)), "");
    assert_eq!(select(1, (51.0, 5.0), (78.0, 5.0)), "wor");
    assert_eq!(select(1, (101.0, 5.0), (38.0, 25.0)), " here\nand");
    assert_eq!(select(2, (72.0, 5.0), (72.0, 5.0)), "words");
    assert_eq!(select(2, (72.0, 5.0), (12.0, 5.0)), "some words");
    assert_eq!(select(3, (72.0, 5.0), (72.0, 5.0)), "some words here");
    assert_eq!(
        select(3, (72.0, 5.0), (2.0, 25.0)),
        "some words here\nand more"
    );
    terminal.clear_selection();
    assert!(!terminal.has_selection());
    terminal.select_all();
    assert_eq!(terminal.selected_text(), "some words here\nand more");
}

#[test]
fn selects_past_the_edge() {
    let lines: Vec<_> = (0..50).map(|line| format!("line {line}")).collect();
    let mut terminal = with(&lines.join("\r\n"));
    terminal.start_selection(35.0, 50.0, 1);
    let past = drag(0.0, -30.0);
    assert!(terminal.drag_selection(&past));
    for _ in 0..10 {
        assert!(terminal.scroll_selection(&past));
    }
    assert_eq!(terminal.viewport().offset, 35);
    assert!(terminal.selected_text().starts_with("line 35\nline 36"));
    assert!(!terminal.drag_selection(&drag(0.0, 30.0)));
    assert!(!terminal.scroll_selection(&drag(0.0, 30.0)));
}

#[test]
fn new_output_does_not_scroll_back() {
    let lines: Vec<_> = (0..50).map(|line| format!("line {line}\r\n")).collect();
    let mut terminal = with(&lines.concat());
    let end = terminal.viewport();
    assert_eq!((end.offset, end.max_offset), (46, 46));
    terminal.write(b"more\r\n");
    assert_eq!(terminal.viewport().offset, 47);
    terminal.scroll_to(10);
    terminal.write(lines.concat().as_bytes());
    let viewport = terminal.viewport();
    assert_eq!((viewport.offset, viewport.max_offset), (10, 97));
    terminal.scroll_to(u64::MAX);
    terminal.write(b"more\r\n");
    assert_eq!(terminal.viewport().offset, 98);
}

#[test]
fn clears_all_but_the_line_with_the_cursor() {
    let lines: Vec<_> = (0..50).map(|line| format!("line {line}\r\n")).collect();
    let mut terminal = with(&(lines.concat() + "$ typed"));
    terminal.clear();
    assert_eq!(terminal.text(), "$ typed");
    assert_eq!(terminal.viewport().max_offset, 0);
    terminal.write(b"!\x1b[6n");
    assert_eq!(terminal.text(), "$ typed!");
    assert_eq!(sent(&mut terminal), "\x1b[1;9R");
}

#[test]
fn finds_links() {
    let mut terminal = with(
        "see https://example.org/a/long/path.\r\n\x1b]8;;https://thinpane.org\x1b\\here\x1b]8;;\x1b\\ no",
    );
    let link = terminal.link_at(5, 0).unwrap();
    assert_eq!(link.address, "https://example.org/a/long/path");
    assert_eq!((link.start, link.end), ((0, 4), (1, 14)));
    // It goes on in the next row.
    assert_eq!(terminal.link_at(3, 1), Some(link));
    assert_eq!(terminal.link_at(15, 1), None);
    assert_eq!(terminal.link_at(1, 0), None);
    let link = terminal.link_at(2, 2).unwrap();
    assert_eq!(link.address, "https://thinpane.org");
    assert_eq!((link.start, link.end), ((2, 0), (2, 3)));
    assert_eq!(terminal.link_at(5, 2), None);
    // The same row, further up.
    terminal.write("\r\n".repeat(10).as_bytes());
    terminal.scroll_to(1);
    assert!(terminal.link_at(2, 1).is_some());
}

#[test]
fn keeps_the_screen_while_a_program_draws() {
    let screen = Arc::new(Mutex::new(Screen::new()));
    let mut terminal = Terminal::new(SIZE, 0, false, Arc::clone(&screen));
    terminal.write(b"old\x1b[?2026h\x1b[2J\x1b[Hnew");
    assert!(terminal.held_since().is_some());
    let shown = |screen: &Mutex<Screen>| {
        let mut text = String::new();
        let palette = [Rgb::default(); 256];
        screen.lock().for_each_row(|_, cells| {
            cells.read(&mut text, &palette);
        });
        text
    };
    assert_eq!(shown(&screen), "old");
    terminal.write(b"est\x1b[?2026l");
    assert_eq!(terminal.held_since(), None);
    screen.lock().begin_update(&terminal);
    screen.lock().end_update();
    assert_eq!(shown(&screen), "newest");
    // One that never ends it.
    terminal.write(b"\x1b[?2026h");
    terminal.release();
    assert_eq!(terminal.held_since(), None);
}

/// Numbers that look random, but are the same every time.
fn random(seed: u64) -> impl FnMut(u64) -> u64 {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    move |below| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % below
    }
}

#[test]
fn no_output_is_too_much() {
    const PARTS: [&str; 24] = [
        "\x1b[",
        "\x1b]",
        "\x1bP",
        "\x1b_G",
        "\x1b\\",
        "\x07",
        ";",
        "?",
        ">",
        "h",
        "l",
        "m",
        "H",
        "J",
        "K",
        "99999999999",
        "2026",
        "1049",
        "\r\n",
        "漢",
        "👩‍👩‍👧",
        "e\u{301}\u{301}",
        "\x1b]8;;a:b\x07",
        "\x1b[38:2::1:2:3m",
    ];
    for seed in 1..300 {
        let mut next = random(seed);
        let screen = Arc::new(Mutex::new(Screen::new()));
        let mut terminal = Terminal::new(SIZE, 100, true, Arc::clone(&screen));
        for _ in 0..40 {
            let mut output = Vec::new();
            for _ in 0..next(200) {
                if next(4) == 0 {
                    output.push(next(256) as u8);
                } else {
                    output.extend(PARTS[next(PARTS.len() as u64) as usize].bytes());
                }
            }
            terminal.write(&output);
            match next(8) {
                0 => terminal.resize(Size {
                    columns: 1 + next(60) as u16,
                    rows: 1 + next(30) as u16,
                    ..SIZE
                }),
                1 => terminal.scroll_to(next(200)),
                2 => {
                    terminal.start_selection(next(300) as f64, next(100) as f64, 1 + next(3) as u32)
                }
                3 => {
                    terminal.drag_selection(&drag(next(300) as f64, next(200) as f64 - 50.0));
                }
                4 if terminal.is_between_sequences() => terminal.clear(),
                5 => {
                    terminal.link_at(next(60) as u16, next(30) as u16);
                }
                6 => terminal.select_all(),
                _ => {}
            }
            screen.lock().begin_update(&terminal);
            screen.lock().end_update();
            let palette = [Rgb::default(); 256];
            screen.lock().for_each_row(|_, cells| {
                cells.read(&mut String::new(), &palette);
            });
            terminal.selected_text();
            terminal.take_effects();
        }
    }
}

#[test]
fn memory_has_a_limit() {
    let mut terminal = Terminal::new(
        Size {
            columns: 200,
            rows: 50,
            ..SIZE
        },
        10_000,
        true,
        Arc::new(Mutex::new(Screen::new())),
    );
    let used = |terminal: &Terminal| {
        // SAFETY: zeros are valid for all its fields.
        let mut usage: GhosttyTerminalMemoryUsage = unsafe { mem::zeroed() };
        usage.size = size_of::<GhosttyTerminalMemoryUsage>();
        let usage = terminal.get(GHOSTTY_TERMINAL_DATA_MEMORY_USAGE, usage);
        usage.unwrap().primary_resident_bytes >> 20
    };
    // As many lines as there can be, each letter with another color.
    let mut output = String::new();
    for color in 0..20_000 {
        output += &format!("\x1b[38;2;{};{};{}m漢", color % 256, color / 256, color % 7);
    }
    for _ in 0..60 {
        terminal.write(output.as_bytes());
    }
    assert!(used(&terminal) < 64, "{} MB", used(&terminal));
    // Sequences that never end, and accents without a letter to be on.
    terminal.write(b"\x1b]52;c;");
    for _ in 0..200 {
        terminal.write(&[b'a'; 1 << 16]);
    }
    terminal.write(b"\x07\x1b_");
    for _ in 0..200 {
        terminal.write(&[b'a'; 1 << 16]);
    }
    terminal.write(b"\x1b\\");
    for _ in 0..50 {
        terminal.write("\u{301}".repeat(1 << 13).as_bytes());
    }
    assert!(
        terminal
            .take_effects()
            .copied
            .is_none_or(|text| text.len() <= MAX_COPIED_BYTES)
    );
    assert!(used(&terminal) < 80, "{} MB", used(&terminal));
    while terminal.compress() {}
}

#[test]
fn ctrl_works_on_other_layouts() {
    let mut terminal = terminal();
    let ctrl = |terminal: &mut Terminal, letter: char| {
        let key = Key {
            key: letter.to_string(),
            code: "KeyC".to_owned(),
            text: Some(letter.to_string()),
            unmodified: Some(letter),
            modifiers: CTRL,
            ..Key::default()
        };
        String::from_utf8(terminal.encode_key(&key, true)).unwrap()
    };
    assert_eq!(ctrl(&mut terminal, 'с'), "\x03");
    terminal.write(b"\x1b[>1u");
    assert_eq!(ctrl(&mut terminal, 'с'), "\x1b[1089;5u");
}

#[test]
fn clears_only_the_history_of_arranged_screens() {
    for region in ["\x1b[2;4r", "\x1b[2;4r\x1b[?6h", "\x1b[?69h\x1b[3;9s"] {
        let mut terminal = with(&format!("1\r\n2\r\n3\r\n4\r\n5\r\n6{region}"));
        terminal.clear();
        assert_eq!(terminal.text(), "2\n3\n4\n5\n6", "{region:?}");
        assert_eq!(sent(&mut terminal), "");
    }
}

#[test]
fn clearing_keeps_the_style() {
    let mut terminal = with("1\r\n2\x1b[1;41m");
    terminal.clear();
    let colored = |terminal: &Terminal| {
        let screen = Arc::clone(&terminal.state.borrow().screen);
        let mut screen = screen.lock();
        screen.update_from(terminal.raw);
        let palette = screen.colors().palette;
        let mut colored = Vec::new();
        screen.for_each_row(|row, cells| {
            let cells = cells.read(&mut String::new(), &palette);
            let cells = cells.iter().filter(|cell| cell.background.is_some());
            colored.extend(cells.map(|cell| (row.index, cell.column, cell.is_bold)));
        });
        colored
    };
    assert_eq!(colored(&terminal), []);
    terminal.write(b"!");
    assert_eq!(terminal.text(), "2!");
    assert_eq!(colored(&terminal), [(0, 1, true)]);
}
