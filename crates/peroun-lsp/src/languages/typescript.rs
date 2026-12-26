use serde_json::{Value, json};

use crate::table::Row;

fn empty() -> Value {
    json!({})
}

/// Automatic type acquisition would fetch `@types` packages over the network.
fn init_options() -> Value {
    json!({
        "preferences": { "includeCompletionsForModuleExports": true },
        "disableAutomaticTypingAcquisition": true
    })
}

pub fn row() -> Row {
    Row {
        group: "typescript",
        name: "JavaScript and TypeScript",
        files: &[
            ("ts", "typescript"),
            ("mts", "typescript"),
            ("cts", "typescript"),
            ("tsx", "typescriptreact"),
            ("js", "javascript"),
            ("mjs", "javascript"),
            ("cjs", "javascript"),
            ("jsx", "javascriptreact"),
        ],
        programs: &["typescript-language-server"],
        args: &["--stdio"],
        root_markers: &["tsconfig.json", "jsconfig.json", "package.json"],
        topmost_root: false,
        // 7 is the native port and ships no tsserver.js.
        hint: "npm install -g typescript-language-server typescript@6",
        settings: empty,
        init_options,
    }
}
