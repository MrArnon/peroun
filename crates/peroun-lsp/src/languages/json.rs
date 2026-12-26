use serde_json::{Value, json};

use crate::table::Row;

/// No schema associations; the server fetches nothing.
fn settings() -> Value {
    json!({ "json": { "schemas": [], "validate": { "enable": true } } })
}

/// The server handles only `file:` schemas, so a remote one reaches the client, which declines it.
fn init_options() -> Value {
    json!({ "provideFormatter": false, "handledSchemaProtocols": ["file"] })
}

pub fn row() -> Row {
    Row {
        group: "json",
        name: "JSON",
        files: &[("json", "json"), ("jsonc", "jsonc")],
        programs: &["vscode-json-language-server"],
        args: &["--stdio"],
        root_markers: &["package.json"],
        topmost_root: false,
        hint: "npm install -g vscode-langservers-extracted",
        settings,
        init_options,
    }
}
