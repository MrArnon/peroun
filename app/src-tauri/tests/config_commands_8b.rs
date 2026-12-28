use std::fs;
use std::path::Path;

// Each new command, the entry point its body calls, and whether it asks for the rulings first.
const COMMANDS: [(&str, &[&str], bool); 8] = [
    (
        "config_plugin_items",
        &["plugin_items_with", "plugin_list_now"],
        false,
    ),
    ("config_deleted", &["deleted_with"], true),
    ("config_restore_deleted", &["restore_deleted_with"], true),
    ("config_sample_sessions", &["sample_sessions_with"], false),
    (
        "config_hook_session_sample",
        &["session_sample_with", "history"],
        false,
    ),
    ("config_move_key", &["move_key_with"], true),
    (
        "config_other_agents",
        &["other_agents_with", "system_root", "agents_infos"],
        false,
    ),
    ("config_other_text", &["other_text_with"], false),
];

fn source(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn word_in(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !part(before) && !part(after)
    })
}

// The text of the `generate_handler!` list.
fn handler(lib: &str) -> &str {
    let at = lib
        .find("generate_handler!")
        .expect("lib.rs builds the invoke handler");
    let rest = &lib[at..];
    let open = rest.find('[').expect("the handler's list opens");
    let mut depth = 0usize;
    for (i, c) in rest[open..].char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[open..open + i];
                }
            }
            _ => {}
        }
    }
    panic!("the handler's list closes")
}

// From `fn <name>(` to the end of its body, a `}` at the start of a line.
fn body<'a>(text: &'a str, name: &str) -> &'a str {
    let needle = format!("fn {name}(");
    let at = text
        .find(&needle)
        .unwrap_or_else(|| panic!("config/mod.rs defines {name}"));
    let rest = &text[at..];
    let end = rest.find("\n}").map_or(rest.len(), |i| i + 2);
    &rest[..end]
}

#[test]
fn new_commands_are_registered() {
    let lib = source("src/lib.rs");
    let list = handler(&lib);
    let module = source("src/config/mod.rs");
    for (name, calls, rulings) in COMMANDS {
        assert!(word_in(list, name), "{name} is in the invoke handler");
        let at = module
            .find(&format!("fn {name}("))
            .unwrap_or_else(|| panic!("config/mod.rs defines {name}"));
        let head = &module[module[..at].rfind("\n\n").unwrap_or(0)..at];
        assert!(
            head.contains("tauri::command"),
            "{name} is a command: {head}"
        );
        let text = body(&module, name);
        for call in calls {
            assert!(word_in(text, call), "{name} calls {call}: {text}");
        }
        if rulings {
            assert!(
                word_in(text, "ensure_rulings"),
                "{name} asks for the rulings: {text}"
            );
        }
    }
    for old in ["config_overview", "config_save", "config_hook_run"] {
        assert!(word_in(list, old), "{old} stays registered");
    }
}
