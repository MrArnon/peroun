use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::own::FOLDER_WHY;
use peroun_agents::rows::rows;
use peroun_agents::table::{AGENT_PATHEXT, AgentRow, find};
use peroun_lib::agents::own_sign_in::{AgentAccountRow, account_rows_with};
use peroun_paths::Os;
use serde_json::Value;

const SYSTEMS: [Os; 3] = [Os::Linux, Os::Macos, Os::Windows];
const ORDER: [&str; 7] = [
    "codex-acp",
    "gemini",
    "copilot",
    "opencode",
    "qwen",
    "vibe-acp",
    "kimi",
];
const EVERY_PROGRAM: [&str; 9] = [
    "codex-acp",
    "codex",
    "gemini",
    "copilot",
    "opencode",
    "qwen",
    "vibe-acp",
    "vibe",
    "kimi",
];
const NO_SIGN_OUT: &str = "This agent signs out in its own way; see its help.";
const OFF_SYSTEM_WHY: &str =
    "Its folder of its own was not checked on this system, so it signs in in your own setup.";
const SCREEN_WHY: &str = "It has no sign-in status command and signs in only in its own screen.";

struct Lab {
    _dir: tempfile::TempDir,
    bin: PathBuf,
}

fn lab(present: &[&str]) -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    for name in present {
        program(&bin, name);
    }
    Lab { _dir: dir, bin }
}

fn bare_lab() -> Lab {
    lab(&[])
}

fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

impl Lab {
    fn path(&self) -> OsString {
        std::env::join_paths([&self.bin]).unwrap()
    }

    fn rows_on(&self, os: Os) -> Vec<AgentAccountRow> {
        let path = self.path();
        let found = |row: &AgentRow| find(row, &path, pathext());
        account_rows_with(os, &found, &path)
    }

    fn row_on(&self, os: Os, id: &str) -> AgentAccountRow {
        self.rows_on(os)
            .into_iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("{id} is not listed on {os:?}"))
    }
}

fn kind_of(id: &str, os: Os) -> &'static str {
    match (id, os) {
        ("codex-acp" | "kimi", Os::Linux | Os::Macos) => "folder",
        _ => "own",
    }
}

fn own_text(id: &str, os: Os) -> (Option<&'static str>, &'static str, &'static str) {
    match id {
        "copilot" => (
            None,
            "Run `copilot`, then type /logout.",
            "It keeps its sign-in outside any folder Peroun can give it and has no sign-in \
             status command.",
        ),
        "gemini" => (
            Some("Choose the sign-in with your account. If it starts without asking, type /auth."),
            NO_SIGN_OUT,
            SCREEN_WHY,
        ),
        "opencode" => (
            Some("Choose the provider, then follow what it shows."),
            "Run `opencode auth logout`.",
            "It keeps its sign-in in one fixed place, not in a folder Peroun can give it.",
        ),
        "qwen" => (
            Some(
                "Choose the account with a subscription. If it starts without asking, type /auth.",
            ),
            NO_SIGN_OUT,
            SCREEN_WHY,
        ),
        "vibe-acp" => (
            Some("Choose the sign-in with your account."),
            NO_SIGN_OUT,
            SCREEN_WHY,
        ),
        "codex-acp" if os == Os::Windows => (
            Some("Open the address and enter the code it shows."),
            "Run `codex logout`.",
            OFF_SYSTEM_WHY,
        ),
        "kimi" if os == Os::Windows => (None, NO_SIGN_OUT, OFF_SYSTEM_WHY),
        other => panic!("{other} is not an own row on {os:?}"),
    }
}

#[test]
fn every_row_is_listed_in_order() {
    let lab = lab(&EVERY_PROGRAM);
    for os in SYSTEMS {
        let listed = lab.rows_on(os);
        let ids: Vec<&str> = listed.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ORDER, "{os:?}");
        let table: Vec<&str> = rows().iter().map(|r| r.id).collect();
        assert_eq!(ids, table, "{os:?}");
        for (row, got) in rows().iter().zip(&listed) {
            assert_eq!(got.command, row.programs[0], "{}: {os:?}", row.id);
            assert!(!got.command.contains(' '), "{}: {}", row.id, got.command);
            assert_eq!(
                got.kind.as_deref(),
                Some(kind_of(row.id, os)),
                "{}: {os:?}",
                row.id
            );
            assert!(got.ready, "{} is not ready on {os:?}", row.id);
            assert_eq!(got.missing, None, "{}: {os:?}", row.id);
            assert_eq!(got.unavailable, None, "{}: {os:?}", row.id);
        }
        assert!(listed.iter().all(|r| !r.id.starts_with("custom")));
    }
}

#[test]
fn a_missing_program_is_not_installed() {
    let present: Vec<&str> = EVERY_PROGRAM
        .into_iter()
        .filter(|n| !["gemini", "kimi"].contains(n))
        .collect();
    let lab = lab(&present);
    for os in SYSTEMS {
        for id in ["gemini", "kimi"] {
            let got = lab.row_on(os, id);
            assert!(!got.ready, "{id}: {os:?}");
            assert_eq!(got.unavailable.as_deref(), Some("Not installed"), "{id}");
            assert_eq!(got.kind.as_deref(), Some(kind_of(id, os)), "{id}: {os:?}");
            assert_eq!(got.command, id);
        }
        assert!(lab.row_on(os, "copilot").ready, "{os:?}");
    }
    let none = bare_lab();
    for os in SYSTEMS {
        let listed = none.rows_on(os);
        assert_eq!(listed.len(), ORDER.len());
        for got in listed {
            assert!(!got.ready, "{}: {os:?}", got.id);
            assert_eq!(
                got.unavailable.as_deref(),
                Some("Not installed"),
                "{}",
                got.id
            );
        }
    }
}

#[test]
fn a_missing_companion_is_named() {
    let lab = lab(&["vibe-acp", "codex-acp", "copilot"]);
    for os in SYSTEMS {
        let vibe = lab.row_on(os, "vibe-acp");
        assert!(!vibe.ready, "{os:?}");
        assert_eq!(vibe.missing.as_deref(), Some("vibe"), "{os:?}");
        assert_ne!(vibe.unavailable.as_deref(), Some("Not installed"), "{os:?}");
        let codex = lab.row_on(os, "codex-acp");
        assert!(!codex.ready, "{os:?}");
        assert_eq!(codex.missing.as_deref(), Some("codex"), "{os:?}");
        let copilot = lab.row_on(os, "copilot");
        assert!(copilot.ready);
        assert_eq!(copilot.missing, None);
    }

    program(&lab.bin, "vibe");
    program(&lab.bin, "codex");
    for os in SYSTEMS {
        for id in ["vibe-acp", "codex-acp"] {
            let got = lab.row_on(os, id);
            assert!(got.ready, "{id}: {os:?}");
            assert_eq!(got.missing, None, "{id}: {os:?}");
            assert_eq!(got.unavailable, None, "{id}: {os:?}");
        }
    }
}

#[test]
fn folder_rows_say_why() {
    let lab = lab(&EVERY_PROGRAM);
    for os in [Os::Linux, Os::Macos] {
        for id in ["codex-acp", "kimi"] {
            let got = lab.row_on(os, id);
            assert_eq!(got.kind.as_deref(), Some("folder"), "{id}: {os:?}");
            assert_eq!(got.why.as_deref(), Some(FOLDER_WHY), "{id}: {os:?}");
            assert_eq!(got.step, None, "{id}: {os:?}");
            assert_eq!(got.sign_out, None, "{id}: {os:?}");
        }
    }
    assert_eq!(
        FOLDER_WHY,
        "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account."
    );
}

fn check_own(got: &AgentAccountRow, os: Os) {
    let (step, sign_out, why) = own_text(&got.id, os);
    assert_eq!(got.kind.as_deref(), Some("own"), "{}: {os:?}", got.id);
    assert_eq!(got.step.as_deref(), step, "{}: {os:?}", got.id);
    assert_eq!(
        got.sign_out.as_deref(),
        Some(sign_out),
        "{}: {os:?}",
        got.id
    );
    assert_eq!(got.why.as_deref(), Some(why), "{}: {os:?}", got.id);
}

#[test]
fn own_rows_carry_step_and_sign_out() {
    let lab = lab(&EVERY_PROGRAM);
    for os in SYSTEMS {
        for id in ["copilot", "gemini", "opencode", "qwen", "vibe-acp"] {
            check_own(&lab.row_on(os, id), os);
        }
    }

    let copilot = lab.row_on(Os::Linux, "copilot");
    let value: Value = serde_json::to_value(&copilot).unwrap();
    assert_eq!(value["id"], "copilot");
    assert_eq!(value["command"], "copilot");
    assert_eq!(value["kind"], "own");
    assert_eq!(value["ready"], true);
    assert_eq!(value["signOut"], "Run `copilot`, then type /logout.");
    assert!(value.get("sign_out").is_none(), "{value}");
    assert!(value["step"].is_null(), "{value}");
    assert!(value["missing"].is_null(), "{value}");
    assert!(value["unavailable"].is_null(), "{value}");

    let gone = bare_lab().row_on(Os::Linux, "gemini");
    check_own(&gone, Os::Linux);
    assert!(!gone.ready);
}

#[test]
fn a_folder_row_off_its_systems_is_own() {
    let lab = lab(&EVERY_PROGRAM);
    for id in ["codex-acp", "kimi"] {
        let got = lab.row_on(Os::Windows, id);
        check_own(&got, Os::Windows);
        assert!(got.ready, "{id}");
        assert_eq!(got.unavailable, None, "{id}");
        assert_ne!(got.why.as_deref(), Some(FOLDER_WHY), "{id}");
        for os in [Os::Linux, Os::Macos] {
            assert_eq!(lab.row_on(os, id).kind.as_deref(), Some("folder"), "{id}");
        }
    }
    let value = serde_json::to_value(lab.row_on(Os::Windows, "codex-acp")).unwrap();
    assert_eq!(value["kind"], "own");
    assert_eq!(value["why"], OFF_SYSTEM_WHY);
    assert_eq!(
        value["step"],
        "Open the address and enter the code it shows."
    );
    assert_eq!(value["signOut"], "Run `codex logout`.");
}
