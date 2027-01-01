//! What `@thinpane/sqlite` does in Rust. JavaScript calls one function after the other for each
//! database, and makes objects of the rows.

mod databases;
mod location;
mod query;
mod value;

use thinpane_native::{Module, Native};

use databases::Databases;

pub fn native() -> Native {
    let databases = Databases::default();
    let mut module = Module::new("ThinpaneSQLite")
        .function("defaultDirectory", location::default_directory)
        .function("resolve", location::resolve);
    // JavaScript can wait for each of them or not.
    macro_rules! add {
        ($name:literal, $sync_name:literal, $method:ident, $($argument:ident),*) => {
            let here = databases.clone();
            module = module.task($name, move |$($argument),*| here.$method($($argument),*));
            let here = databases.clone();
            module = module.function($sync_name, move |$($argument),*| here.$method($($argument),*));
        };
    }
    add!("open", "openSync", open, path);
    add!("close", "closeSync", close, id);
    add!("delete", "deleteSync", delete, path);
    add!("exec", "execSync", exec, id, source);
    add!("run", "runSync", run, id, source, parameters);
    add!("rows", "rowsSync", rows, id, source, parameters, only_first);
    add!(
        "isInTransaction",
        "isInTransactionSync",
        is_in_transaction,
        id
    );
    Native {
        modules: vec![module],
        ..Native::default()
    }
}
