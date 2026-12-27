// The stubs of lane B; its first test author deletes this file. Items are imported by module
// glob, so where each one lives inside the host's config folder stays free.
#![allow(unused_imports)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use peroun_cli::command::Scope;
use peroun_config::locations::roots;
use peroun_config::{ItemKind, Level};
use peroun_edit::text::EditError;
use peroun_edit::text::hash_hex;
use peroun_lib::config::consent::*;
use peroun_lib::config::files::*;
use peroun_lib::config::hooks::*;
use peroun_lib::config::run::*;
use peroun_lib::config::types::*;
use peroun_lib::config::write::*;
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::{CANNOT_SAVE, editor_save_routed};
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::read::text_allowed;
use peroun_paths::{Env, Os};

const NOT_AVAILABLE: &str = "Not available yet";

#[derive(Default)]
struct Asked(AtomicUsize);

impl Consent for Asked {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
    fn confirm_run(&self, _command: &str) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
}

fn not_available<T>(what: &str, r: Result<T, String>) {
    match r {
        Err(e) => assert_eq!(e, NOT_AVAILABLE, "{what}"),
        Ok(_) => panic!("{what} is a stub until its lane"),
    }
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    path.to_path_buf()
}

fn env_at(home: &Path) -> Env {
    Env {
        os: Os::Linux,
        home: home.to_path_buf(),
        vars: HashMap::new(),
        path: Vec::new(),
    }
}

// The kind `viewer_open` would have recorded for the id.
#[allow(clippy::let_unit_value)]
fn opened_as(state: &ViewerState, id: &str) {
    let _ = state.record_kind(id, ViewKind::Code);
}

#[test]
fn lane_b_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let work = base.join("work");
    let known = vec![work.clone()];
    let env = env_at(&base.join("home"));
    let r = roots(&env, Some(&work));
    let settings = file(&r.config.join("settings.json"), "{}\n");
    let project = file(&work.join(".claude/settings.json"), "{}\n");
    let state = ConfigState::new(base.join("backups"), base.join("agent-config.json"));
    let viewer = ViewerState::default();
    let asked = Asked::default();
    let announced = AtomicUsize::new(0);
    let announce = |_: &Written| {
        announced.fetch_add(1, Ordering::SeqCst);
    };
    let deps = ConfigDeps {
        env: &env,
        known: &known,
        state: &state,
        viewer: &viewer,
        consent: &asked,
        live: &[],
        announce: &announce,
        now_ms: 1_000,
    };
    let target = ConfigTarget {
        level: Level::User,
        folder: None,
    };
    let hook = HookInput {
        event: "PreToolUse".into(),
        matcher: Some("Bash".into()),
        command: Some("echo fake-hook".into()),
        timeout: Some(5),
    };

    not_available("preview_with", preview_with(&deps, &target, &[], None));
    not_available(
        "preview_then_with",
        preview_then_with(&deps, &target, &[], None, None),
    );
    not_available("save_with", save_with(&deps, "p-fake-1"));
    not_available(
        "check_with",
        check_with(&deps, "fake-id", "{}\n", WriteEnds::Lf),
    );
    not_available(
        "editor_save_config_with",
        editor_save_config_with(&deps, "fake-id", "{}\n", "fake-hash", WriteEnds::Lf),
    );
    not_available("open_with", open_with(&deps, "cfg-1"));
    not_available(
        "new_with",
        new_with(&deps, &target, ItemKind::Agent, "fake-agent"),
    );
    not_available("delete_with", delete_with(&deps, "cfg-1"));
    not_available("backups_with", backups_with(&deps, "cfg-1"));
    not_available("restore_with", restore_with(&deps, "cfg-1", "b-fake-1"));
    not_available("forget_backups_with", forget_backups_with(&deps, "cfg-1"));
    not_available(
        "hook_edit_with",
        hook_edit_with(&deps, &target, &hook, None),
    );
    not_available(
        "hook_remove_with",
        hook_remove_with(&deps, "cfg-1/fake-key"),
    );
    not_available(
        "hook_set_on_with",
        hook_set_on_with(&deps, "cfg-1/fake-key", false),
    );
    not_available("hook_sample", hook_sample(&deps, "cfg-1/fake-key"));
    not_available(
        "hook_run_with",
        hook_run_with(&deps, &base, "cfg-1/fake-key", "{}"),
    );

    let shell = Shell {
        program: PathBuf::from("/fake/bin/sh"),
        args: vec!["-c".to_string()],
    };
    let input = RunInput {
        command: "echo fake-run",
        event: "PreToolUse",
        sample: "{}",
        vars: vec![("FAKE_VAR".to_string(), "fake".to_string())],
        mask: vec![],
        shell: &shell,
        temp: &base,
        limit: Duration::from_secs(5),
    };
    not_available("run_with", run_with(input));
    let source = [
        ("PATH".to_string(), "/fake/bin".to_string()),
        ("SSH_AUTH_SOCK".to_string(), "/fake/agent.sock".to_string()),
    ];
    assert!(run_vars(&source).is_empty());

    for path in [&settings, &project, &work.join("src/a.txt")] {
        assert!(
            config_route(path, &r, &known).is_none(),
            "{}",
            path.display()
        );
        assert!(
            text_refused(path, &r, &known).is_none(),
            "{}",
            path.display()
        );
    }
    assert_eq!(
        check_target(&settings, &r, &known).err(),
        Some(TEXT_OUTSIDE)
    );

    let created = base.join("new/fake-agent.md");
    let got = peroun_edit::save::create(&created, b"---\nname: fake\n---\n", true);
    assert!(matches!(got, Err(EditError::Failed)), "{got:?}");
    assert!(!created.exists());

    let (id, granted) = viewer.admit_config(&settings).unwrap();
    opened_as(&viewer, &id);
    let hash = hash_hex(b"{}\n");
    match editor_save_routed(&deps, &id, "{\"model\": \"fake\"}\n", &hash, WriteEnds::Lf) {
        Err(e) => assert_eq!(e, CANNOT_SAVE),
        Ok(v) => panic!("a Config id was saved: {:?}", serde_json::to_value(v)),
    }
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{}\n");
    assert_eq!(text_allowed(&granted, &r, &known), Ok(()));

    for scope in [Some(Scope::User), Some(Scope::Project), None] {
        let change = plugin_on_change("fake@market", scope);
        assert_eq!((change.place.as_str(), change.text.as_str()), ("", ""));
    }
    assert_eq!(
        asked.0.load(Ordering::SeqCst),
        0,
        "the fake was never asked"
    );
    assert_eq!(announced.load(Ordering::SeqCst), 0);
}
