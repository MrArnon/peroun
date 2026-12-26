use serde_json::{Value, json};

use crate::table::Row;

fn empty() -> Value {
    json!({})
}

pub fn row() -> Row {
    Row {
        group: "csharp",
        name: "C#",
        files: &[("cs", "csharp")],
        programs: &["csharp-ls"],
        args: &[],
        root_markers: &["*.sln", "*.slnx", "*.csproj"],
        topmost_root: false,
        hint: "dotnet tool install --global csharp-ls --version 0.16.0",
        settings: empty,
        init_options: empty,
    }
}
