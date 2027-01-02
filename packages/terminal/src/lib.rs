//! What `@thinpane/terminal` does in Rust. Ghostty's terminal keeps the screen and its history, and
//! each terminal processes its output on a thread of its own. This draws it, and gives it what the
//! user does.

mod accessibility;
mod addresses;
mod ghostty;
mod paint;
mod symbols;
mod terminal;
mod view;

use thinpane_native::{Bytes, Component, Error, Module, Native};

use terminal::{Events, Grid, MAX_CELLS, Terminals, Work};
use view::{Properties, View};

pub fn native() -> Native {
    let events = Events::default();
    let terminals = Terminals::new(events.clone());

    let module = Module::new("ThinpaneTerminal")
        .event("onData", &events.data)
        .event("onWritten", &events.written)
        .event("onResize", &events.resize)
        .event("onTitleChange", &events.title)
        .event("onBell", &events.bell)
        .event("onLinkPress", &events.link)
        .function("create", {
            let terminals = terminals.clone();
            move |history: u32, can_copy: bool| terminals.create(history as usize, can_copy)
        })
        .function("write", {
            let terminals = terminals.clone();
            move |id: u32, output: Bytes, is_replay: bool| -> Result<(), Error> {
                terminals.send(id, Work::Write { output, is_replay });
                Ok(())
            }
        })
        .function("writeText", {
            let terminals = terminals.clone();
            move |id: u32, output: String, is_replay: bool| -> Result<(), Error> {
                let output = output.into();
                terminals.send(id, Work::Write { output, is_replay });
                Ok(())
            }
        })
        .function("setMaxSize", {
            let terminals = terminals.clone();
            move |id: u32, size: Option<Grid>| -> Result<(), Error> {
                let size = size
                    .map(|(columns, rows)| (columns.clamp(1, MAX_CELLS), rows.clamp(1, MAX_CELLS)));
                terminals.send(id, Work::SetMaxSize(size));
                Ok(())
            }
        })
        .function("clear", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<(), Error> {
                terminals.send(id, Work::Clear);
                Ok(())
            }
        })
        .function("reset", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<(), Error> {
                terminals.send(id, Work::Reset);
                Ok(())
            }
        })
        .function("close", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<(), Error> {
                terminals.close(id);
                Ok(())
            }
        })
        .function("paste", {
            let terminals = terminals.clone();
            move |id: u32, text: String| -> Result<(), Error> {
                terminals.with(id, |terminal| terminal.paste(&text));
                Ok(())
            }
        })
        .function("getSelection", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<String, Error> {
                Ok(terminals
                    .with(id, |terminal| terminal.selected_text())
                    .unwrap_or_default())
            }
        })
        .function("selectAll", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<(), Error> {
                terminals.with(id, |terminal| terminal.select_all());
                Ok(())
            }
        })
        .function("clearSelection", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<(), Error> {
                terminals.with(id, |terminal| terminal.clear_selection());
                Ok(())
            }
        })
        .function("scrollBy", {
            let terminals = terminals.clone();
            move |id: u32, rows: i32| -> Result<(), Error> {
                terminals.with(id, |terminal| terminal.scroll_by(rows.into()));
                Ok(())
            }
        })
        .function("scrollToEnd", {
            let terminals = terminals.clone();
            move |id: u32| -> Result<(), Error> {
                terminals.with(id, |terminal| terminal.scroll_to_end());
                Ok(())
            }
        });
    Native {
        modules: vec![module],
        components: vec![Component::view(
            "ThinpaneTerminal",
            move |properties: Properties| {
                let terminal = terminals.get(properties.terminal);
                View::new(terminal, properties)
            },
        )],
    }
}
