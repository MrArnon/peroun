use serde_json::{Value, json};

use crate::table::Row;

/// The embedded style's checks fail when the `css` section answers `null`.
fn settings() -> Value {
    json!({ "html": {}, "css": {} })
}

fn init_options() -> Value {
    json!({ "provideFormatter": false })
}

pub fn row() -> Row {
    Row {
        group: "html",
        name: "HTML",
        files: &[("html", "html"), ("htm", "html")],
        programs: &["vscode-html-language-server"],
        args: &["--stdio"],
        root_markers: &["package.json"],
        topmost_root: false,
        hint: "npm install -g vscode-langservers-extracted",
        settings,
        init_options,
    }
}
