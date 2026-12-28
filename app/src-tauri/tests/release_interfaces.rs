use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::attachments::tree::TREE_ATTACH_MAX;
use peroun_lib::editor::tree::files_list_with;
use peroun_lib::open_with::{PROGRAMS_REFUSED, WINDOWS_PROGRAM_EXTENSIONS};
use peroun_lib::outside::{
    FOLDER_FROM_OUTSIDE, NOT_FROM_OUTSIDE, OUTSIDE_FILES_MAX, OUTSIDE_PATH_MAX,
    OUTSIDE_PENDING_MAX, OutsideLog,
};
use tauri::Manager;
use tauri::test::{mock_builder, mock_context, noop_assets};

fn repo(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// The constants of the spec's Limits table whose rows name neither the UI nor the sidecar.
fn core_names_in_spec() -> BTreeSet<String> {
    let spec = repo("docs/specs/2027-01-04-release-1-0.md");
    let start = spec
        .find("\n### Limits\n")
        .expect("the spec has a Limits section");
    let rest = &spec[start + 1..];
    let end = rest[1..].find("\n#").map_or(rest.len(), |i| i + 1);
    let mut names = BTreeSet::new();
    for line in rest[..end].lines() {
        if !line.starts_with("| ") || line.starts_with("| What") || line.starts_with("| ---") {
            continue;
        }
        let last = line
            .trim()
            .trim_matches('|')
            .rsplit('|')
            .next()
            .unwrap_or("");
        if last.contains("(UI)") || last.contains("(sidecar)") {
            continue;
        }
        for (i, part) in last.split('`').enumerate() {
            if i % 2 == 1
                && !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
            {
                names.insert(part.to_string());
            }
        }
    }
    names
}

#[test]
fn release_limits_match_the_spec() {
    let want: BTreeSet<String> = [
        "OUTSIDE_PENDING_MAX",
        "OUTSIDE_FILES_MAX",
        "OUTSIDE_PATH_MAX",
        "TREE_ATTACH_MAX",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(core_names_in_spec(), want);
    assert_eq!(OUTSIDE_PENDING_MAX, 64);
    assert_eq!(OUTSIDE_FILES_MAX, 20);
    assert_eq!(OUTSIDE_PATH_MAX, 4096);
    assert_eq!(TREE_ATTACH_MAX, 20);

    assert_eq!(NOT_FROM_OUTSIDE, "This file was not opened from outside");
    assert_eq!(
        FOLDER_FROM_OUTSIDE,
        "Peroun opens files from outside; add a folder from New session"
    );
    assert_eq!(
        PROGRAMS_REFUSED,
        "Peroun does not open programs; use Show in folder"
    );
    assert_eq!(
        WINDOWS_PROGRAM_EXTENSIONS,
        &[
            "lnk",
            "url",
            "appref-ms",
            "msi",
            "msc",
            "scr",
            "cpl",
            "hta",
            "ps1",
            "vbs",
            "wsf"
        ]
    );
}

// The names inside lib.rs's `generate_handler!`, each as its last path segment.
fn handler_names(lib: &str) -> BTreeSet<String> {
    let start = lib
        .find("generate_handler!")
        .expect("lib.rs registers its commands");
    let rest = &lib[start..];
    let open = rest.find('[').expect("the handler's list opens");
    let close = rest[open..].find(']').expect("the handler's list closes") + open;
    rest[open + 1..close]
        .split(',')
        .map(|item| {
            item.trim()
                .rsplit("::")
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

// From `fn <name>(` to the end of its body, a `}` at the start of a line.
fn body<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = text.find(&format!("fn {name}("))?;
    let rest = &text[at..];
    let end = rest.find("\n}").map_or(rest.len(), |i| i + 2);
    Some(&rest[..end])
}

const NEW_COMMANDS: [(&str, &str); 4] = [
    (
        "attachment_add_tree_paths",
        "app/src-tauri/src/attachments/tree.rs",
    ),
    ("outside_files_take", "app/src-tauri/src/outside.rs"),
    ("viewer_open_outside", "app/src-tauri/src/outside.rs"),
    ("open_with_pick", "app/src-tauri/src/open_with.rs"),
];

#[test]
fn new_commands_are_registered() {
    let lib = repo("app/src-tauri/src/lib.rs");
    let names = handler_names(&lib);
    for (command, module) in NEW_COMMANDS {
        assert!(
            names.contains(command),
            "{command} is registered: {names:?}"
        );
        let text = format!("{}\n{lib}", repo(module));
        let found = body(&text, command).unwrap_or_else(|| panic!("{command} is defined"));
        let at = text.find(found).unwrap_or(0);
        let head = &text[text[..at].rfind("\n\n").unwrap_or(0)..at];
        assert!(
            head.contains("tauri::command"),
            "{command} is a command: {head}"
        );
    }
    let pick = body(
        &format!("{}\n{lib}", repo("app/src-tauri/src/open_with.rs")),
        "open_with_pick",
    )
    .unwrap_or_default()
    .to_string();
    let signature = &pick[..pick.find('{').unwrap_or(pick.len())];
    assert!(
        signature.contains("id:"),
        "open_with_pick takes a viewer id: {signature}"
    );
    let tree = repo("app/src-tauri/src/attachments/tree.rs");
    let attach = body(&tree, "attachment_add_tree_paths").unwrap_or_default();
    assert!(
        attach.contains("add_blocking"),
        "the tree attach goes through add_blocking: {attach}"
    );
    for old in ["attachment_add_paths", "files_list", "viewer_open"] {
        assert!(names.contains(old), "{old} stays registered");
    }
}

fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

#[test]
fn folder_entries_carry_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = plain(fs::canonicalize(tmp.path()).unwrap()).join("fake-folder");
    fs::create_dir_all(dir.join("fake-sub/deeper")).unwrap();
    fs::write(dir.join("fake.txt"), "fake content\n").unwrap();
    fs::write(dir.join("fake-sub/inner.txt"), "fake inner\n").unwrap();
    let known = vec![dir.clone()];
    let root = dir.to_string_lossy().into_owned();
    for rel in ["", "fake-sub"] {
        let list = files_list_with(&root, rel, &known).unwrap();
        assert!(!list.entries.is_empty(), "{rel:?} lists entries");
        for entry in &list.entries {
            assert!(!entry.repo, "{} is not a repository", entry.name);
            let json = serde_json::to_value(entry).unwrap();
            assert_eq!(json["repo"], serde_json::json!(false), "{json}");
            assert!(json.get("inside").is_some(), "{json}");
        }
    }
}

// The text of the builder chain that starts at `tauri::Builder`.
fn builder_chain(lib: &str) -> &str {
    let start = lib
        .find("Builder::default()")
        .or_else(|| lib.find("Builder::new()"))
        .expect("lib.rs builds the app");
    &lib[start..]
}

#[test]
fn outside_log_is_managed_before_setup() {
    let lib = repo("app/src-tauri/src/lib.rs");
    let chain = builder_chain(&lib);
    let managed = chain
        .find("OutsideLog::default()")
        .expect("the builder manages an OutsideLog");
    let manage = chain[..managed]
        .rfind(".manage(")
        .expect("the log is managed state");
    let setup = chain.find(".setup(").expect("the builder has a setup");
    assert!(manage < setup, "the log is managed before setup");
    assert!(
        !chain[manage..managed].contains("AppState"),
        "the log is managed apart from AppState"
    );
    let after_setup = &chain[setup..];
    assert!(after_setup.contains(".build("), "the builder ends in build");
    assert!(
        after_setup.contains(".run("),
        "and runs with a run-event handler"
    );
    for needle in [
        "paths_from_args",
        "paths_from_urls",
        "args_os()",
        "RunEvent::Opened",
        "\"outside-files\"",
        ".record(",
    ] {
        assert!(lib.contains(needle), "lib.rs names {needle}");
    }
    let opened = lib.find("RunEvent::Opened").unwrap_or(0);
    assert!(
        lib[..opened].rfind("target_os = \"macos\"").is_some(),
        "the open event is handled on macOS"
    );

    let app = mock_builder()
        .manage(OutsideLog::default())
        .setup(|app| {
            let log = app
                .try_state::<OutsideLog>()
                .expect("the log is there in setup");
            assert_eq!(log.take(), (Vec::new(), 0));
            Ok(())
        })
        .build(mock_context(noop_assets()))
        .unwrap();
    assert!(app.try_state::<OutsideLog>().is_some());
}
