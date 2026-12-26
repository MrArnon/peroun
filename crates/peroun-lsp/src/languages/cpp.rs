use serde_json::{Value, json};

use crate::table::Row;

fn empty() -> Value {
    json!({})
}

pub fn row() -> Row {
    Row {
        group: "cpp",
        name: "C and C++",
        files: &[
            ("c", "c"),
            ("h", "c"),
            ("cc", "cpp"),
            ("cpp", "cpp"),
            ("cxx", "cpp"),
            ("hh", "cpp"),
            ("hpp", "cpp"),
            ("hxx", "cpp"),
        ],
        programs: &["clangd"],
        // no project index on disk; no `--query-driver`, which would run a compiler
        args: &["--background-index=false"],
        root_markers: &[
            "compile_commands.json",
            "compile_flags.txt",
            ".clangd",
            "CMakeLists.txt",
        ],
        topmost_root: false,
        hint: "clangd",
        settings: empty,
        init_options: empty,
    }
}
