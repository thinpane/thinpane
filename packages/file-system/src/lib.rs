//! What `@thinpane/file-system` does in Rust. JavaScript knows files by their `file://`
//! addresses, and leaves all that has to do with paths to this.

mod content;
mod dialogs;
mod entries;
mod folders;
mod handles;
mod location;
mod paths;

use thinpane_native::{Module, Native};

use handles::Handles;

pub fn native() -> Native {
    let module = Module::new("ThinpaneFileSystem");
    let module = add_paths(module);
    let module = add_entries(module);
    let module = add_content(module);
    Native {
        modules: vec![add_handles(module)],
        ..Native::default()
    }
}

fn add_paths(module: Module) -> Module {
    module
        .function("resolve", location::resolve)
        .function("child", location::child)
        .function("path", location::path)
        .function("join", paths::join)
        .function("relative", paths::relative)
        .function("isAbsolute", paths::is_absolute)
        .function("normalize", paths::normalize)
        .function("dirname", paths::dirname)
        .function("basename", paths::basename)
        .function("extname", paths::extname)
        .function("parse", paths::parse)
        .function("cacheFolder", folders::cache)
        .function("documentFolder", folders::document)
        .function("bundleFolder", folders::bundle)
        .function("totalSpace", folders::total_space)
        .function("availableSpace", folders::available_space)
}

fn add_entries(module: Module) -> Module {
    module
        .function("exists", entries::exists)
        .function("isDirectory", entries::is_directory)
        .function("info", entries::info)
        .function("type", entries::mime_type)
        .function("createFile", entries::create_file)
        .function("createDirectory", entries::create_directory)
        .function("list", entries::list)
        .function("delete", entries::delete)
        .function("rename", entries::rename)
        .function("copySync", entries::copy)
        .function("moveSync", entries::move_to)
        .task("copy", entries::copy)
        .task("move", entries::move_to)
        .task("pick", dialogs::pick)
}

fn add_content(module: Module) -> Module {
    module
        .function("textSync", content::text)
        .function("base64Sync", content::base64)
        .function("bytesSync", content::bytes)
        .function("writeTextSync", content::write_text)
        .function("writeBase64Sync", content::write_base64)
        .function("writeBytesSync", content::write_bytes)
        .task("text", content::text)
        .task("base64", content::base64)
        .task("bytes", content::bytes)
        .task("writeText", content::write_text)
        .task("writeBase64", content::write_base64)
        .task("writeBytes", content::write_bytes)
        .task("digest", content::digest)
}

fn add_handles(module: Module) -> Module {
    let handles = Handles::default();
    // A function with its own way to the handles.
    macro_rules! with_handles {
        ($method:ident, $($argument:ident),*) => {{
            let handles = handles.clone();
            move |$($argument),*| handles.$method($($argument),*)
        }};
    }
    module
        .function("open", with_handles!(open, uri, mode))
        .function("close", with_handles!(close, id))
        .function("readHandleSync", with_handles!(read, id, length))
        .function("writeHandleSync", with_handles!(write, id, bytes))
        .function("seek", with_handles!(seek, id, offset))
        .function("offset", with_handles!(offset, id))
        .function("size", with_handles!(size, id))
        .task("readHandle", with_handles!(read, id, length))
        .task("writeHandle", with_handles!(write, id, bytes))
}
