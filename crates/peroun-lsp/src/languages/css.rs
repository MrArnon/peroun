use serde_json::{Value, json};

use crate::table::Row;

fn empty() -> Value {
    json!({})
}

/// The server reads its lint rules from the section named by the language id and fails on `null`.
fn settings() -> Value {
    json!({ "css": {}, "scss": {}, "less": {} })
}

pub fn row() -> Row {
    Row {
        group: "css",
        name: "CSS",
        files: &[("css", "css"), ("scss", "scss"), ("less", "less")],
        programs: &["vscode-css-language-server"],
        args: &["--stdio"],
        root_markers: &["package.json"],
        topmost_root: false,
        hint: "npm install -g vscode-langservers-extracted",
        settings,
        init_options: empty,
    }
}
