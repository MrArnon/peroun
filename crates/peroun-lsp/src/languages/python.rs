use serde_json::{Value, json};

use crate::table::Row;

fn empty() -> Value {
    json!({})
}

/// The project's own configuration files decide the checks; the row adds nothing.
pub fn row() -> Row {
    Row {
        group: "python",
        name: "Python",
        files: &[("py", "python"), ("pyi", "python")],
        programs: &["basedpyright-langserver", "pyright-langserver"],
        args: &["--stdio"],
        root_markers: &[
            "pyproject.toml",
            "setup.py",
            "setup.cfg",
            "pyrightconfig.json",
            "requirements.txt",
        ],
        topmost_root: false,
        hint: "npm install -g basedpyright",
        settings: empty,
        init_options: empty,
    }
}
