use serde_json::{Value, json};

use crate::table::Row;

fn settings() -> Value {
    json!({ "rust-analyzer": { "checkOnSave": false } })
}

fn init_options() -> Value {
    json!({ "checkOnSave": false })
}

pub fn row() -> Row {
    Row {
        group: "rust",
        name: "Rust",
        files: &[("rs", "rust")],
        programs: &["rust-analyzer"],
        args: &[],
        root_markers: &["Cargo.toml"],
        topmost_root: true,
        hint: "rustup component add rust-analyzer rust-src",
        settings,
        init_options,
    }
}
