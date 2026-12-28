mod config_common;

use std::fs;
use std::path::{Path, PathBuf};

use config_common::*;
use peroun_agents::custom::{has_hidden, program_refusal};
use peroun_config::hooks::{
    TEXT_RUN_ARGS, TEXT_RUN_NO_COMMAND, TEXT_RUN_ONLY_COMMAND, TEXT_RUN_UNKNOWN_EVENT,
    TEXT_RUN_UNKNOWN_SHELL, hooks_of,
};
use peroun_config::{ItemKind, Level};
use peroun_lib::config::confirm::{confirm_text, run_text};
use peroun_lib::config::diff::{function_context, line_diff};
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::run::hook_run_with;
use peroun_lib::config::types::{CodeChange, MAX_FUNC_CONTEXT_BYTES, TEXT_CONFIRM_CODE};
use serde_json::{Value, json};

const SHELL: &str = "/bin/sh";

// Each string with what the 0.11.0 confirmations showed for it.
const SHOWN: [(&str, &str); 6] = [
    ("echo fake\u{E0041}text", "echo fake<U+E0041>text"),
    (
        "echo \u{E0001}\u{E0068}\u{E0069}\u{E007F}done",
        "echo <U+E0001><U+E0068><U+E0069><U+E007F>done",
    ),
    (
        "a\u{202E}b\u{2066}c\u{200B}d\u{FEFF}e\u{E0000}f",
        "a<U+202E>b<U+2066>c<U+200B>d<U+FEFF>e<U+E0000>f",
    ),
    (
        "a\rb\tc\u{7}d\u{1b}e\u{7f}f\u{85}g",
        "a<U+000D>b<U+0009>c<U+0007>d<U+001B>e<U+007F>f<U+0085>g",
    ),
    ("echo one\necho two", "echo one\necho two"),
    (
        "caf\u{e9} \u{2014} fake \u{65e5}\u{672c} <U+0041>",
        "caf\u{e9} \u{2014} fake \u{65e5}\u{672c} <U+0041>",
    ),
];

fn change(place: &str, text: &str) -> CodeChange {
    CodeChange {
        place: place.to_string(),
        text: text.to_string(),
    }
}

#[test]
fn confirmations_show_tags_as_codes_unchanged() {
    for (text, shown) in SHOWN {
        assert_eq!(
            confirm_text(&[change("hooks.PreToolUse", text)]),
            format!("{TEXT_CONFIRM_CODE}\n\nhooks.PreToolUse\n{shown}"),
            "{text:?}"
        );
        let run = run_text(text, SHELL);
        assert_eq!(run, run_text(shown, SHELL), "{text:?}");
        assert!(run.contains(shown), "{run:?}");
    }
    assert_eq!(
        confirm_text(&[change("env.FAKE\u{E0041}\nPLACE", "echo fake")]),
        format!("{TEXT_CONFIRM_CODE}\n\nenv.FAKE<U+E0041><U+000A>PLACE\necho fake")
    );
    let two = run_text("echo one\necho two", SHELL);
    let lines: Vec<&str> = two.lines().collect();
    assert!(
        lines.contains(&"echo one") && lines.contains(&"echo two"),
        "{two:?}"
    );
    assert!(!two.contains("<U+000A>"), "{two:?}");
}

#[test]
fn program_paths_with_tags_are_refused() {
    let (tagged, bidi) = if cfg!(windows) {
        (
            "C:\\fake\\ag\u{E0041}ent.exe",
            "C:\\fake\\ag\u{202E}ent.exe",
        )
    } else {
        ("/fake/ag\u{E0041}ent", "/fake/ag\u{202E}ent")
    };
    let refused = program_refusal(Path::new(bidi));
    assert!(refused.is_some());
    assert_eq!(program_refusal(Path::new(tagged)), refused);
    for code in ["\u{E0000}", "\u{E0041}", "\u{E007F}"] {
        assert!(has_hidden(&format!("fake{code}text")), "{code:?}");
    }
}

fn command_with(member: &str, value: Value) -> Value {
    let mut hook = json!({ "type": "command", "command": "echo fake" });
    hook[member] = value;
    hook
}

fn every_shape() -> Value {
    let group = |hooks: Vec<Value>| json!([{ "matcher": "Bash", "hooks": hooks }]);
    json!({ "hooks": {
        "PreToolUse": group(vec![
            json!({ "type": "command", "command": "echo fake-plain" }),
            command_with("shell", json!("bash")),
            command_with("shell", json!("powershell")),
            json!({ "type": "prompt", "prompt": "Say fake." }),
            json!({ "type": "command" }),
            command_with("args", json!(["fake"])),
            command_with("shell", json!("zsh")),
            command_with("shell", json!(1)),
        ]),
        "FakeEvent": group(vec![json!({ "type": "command", "command": "echo fake-event" })]),
    } })
}

#[test]
fn overview_and_run_share_the_rule() {
    let w = World::new();
    let path = w.settings_of("project");
    let value = every_shape();
    put_json(&path, &value);
    let hooks = hooks_of(Level::Project, Some(&w.project), &value);
    assert_eq!(hooks.len(), 9);

    let prov = |_: &Path| Err("fake: never asked".to_string());
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.base,
        provenance: &prov,
        rulings: None,
    };
    let folder = s(&w.project);
    let overview = serde_json::to_value(overview_with(&deps, Some(&folder)).unwrap()).unwrap();
    let rows = overview["hooks"].as_array().unwrap().clone();
    for hook in &hooks {
        let end = format!("/{}", hook.key);
        let row = rows
            .iter()
            .find(|r| r["id"].as_str().unwrap().ends_with(&end))
            .unwrap_or_else(|| panic!("no row for {}", hook.json));
        assert_eq!(
            row["runnable"],
            hook.run_refusal().is_none(),
            "{}",
            hook.json
        );
    }
    assert_eq!(hooks.iter().filter(|h| h.runnable()).count(), 3);

    let item = w.issue(&path, Level::Project, ItemKind::Settings, Some(&w.project));
    let temp = w.base.join("runs");
    fs::create_dir_all(&temp).unwrap();
    let lines = [
        TEXT_RUN_ONLY_COMMAND,
        TEXT_RUN_NO_COMMAND,
        TEXT_RUN_UNKNOWN_EVENT,
        TEXT_RUN_ARGS,
        TEXT_RUN_UNKNOWN_SHELL,
    ];
    for hook in hooks.iter().filter(|h| !h.runnable()) {
        let id = format!("{item}/{}", hook.key);
        let line = hook.run_refusal().unwrap();
        assert!(lines.contains(&line), "{line}");
        let answer = w.run(|deps| hook_run_with(deps, &temp, &id, "{}"));
        assert_eq!(answer.err(), Some(line.to_string()), "{}", hook.json);
        assert!(w.consent.asked_nothing(), "{}", hook.json);
    }
    for hook in hooks.iter().filter(|h| h.runnable()) {
        let id = format!("{item}/{}", hook.key);
        let answer = w.run(|deps| hook_run_with(deps, &temp, &id, "{}"));
        if let Err(line) = &answer {
            assert!(!lines.contains(&line.as_str()), "{}: {line}", hook.json);
        }
    }
}

fn diff_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/diff")
}

// The counts git leaves out are one.
fn ranges(header: &str) -> [u64; 4] {
    let inner = header.strip_prefix("@@ -").unwrap();
    let inner = &inner[..inner.find(" @@").unwrap()];
    let (old, new) = inner.split_once(" +").unwrap();
    let pair = |r: &str| -> [u64; 2] {
        match r.split_once(',') {
            Some((start, lines)) => [start.parse().unwrap(), lines.parse().unwrap()],
            None => [r.parse().unwrap(), 1],
        }
    };
    let [a, b] = pair(old);
    let [c, d] = pair(new);
    [a, b, c, d]
}

fn headers(old: &str, new: &str) -> Vec<String> {
    let hunks = line_diff(old, new).expect("a small diff is shown");
    hunks.into_iter().map(|h| h.header).collect()
}

#[test]
fn hunk_headers_match_git() {
    let dir = diff_fixtures();
    let mut cases: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".git").map(str::to_string)
        })
        .collect();
    cases.sort();
    assert_eq!(cases.len(), 17, "{cases:?}");
    for case in cases {
        let text = |ext: &str| fs::read_to_string(dir.join(format!("{case}.{ext}"))).unwrap();
        let (old, new, by_git) = (text("old"), text("new"), text("git"));
        let want: Vec<&str> = by_git.lines().filter(|l| l.starts_with("@@ ")).collect();
        assert!(!want.is_empty(), "{case}");
        let hunks = line_diff(&old, &new).unwrap_or_else(|| panic!("{case}: not shown"));
        let got: Vec<&str> = hunks.iter().map(|h| h.header.as_str()).collect();
        assert_eq!(got, want, "{case}");
        for (hunk, header) in hunks.iter().zip(&want) {
            let core = [
                size(hunk.old_start),
                size(hunk.old_lines),
                size(hunk.new_start),
                size(hunk.new_lines),
            ];
            assert_eq!(core, ranges(header), "{case}: {header}");
            assert_eq!(ranges(&hunk.header), ranges(header), "{case}");
        }
    }
}

fn filler(from: usize, to: usize) -> String {
    (from..to).map(|n| format!("  filler {n}\n")).collect()
}

#[test]
fn function_context_takes_the_old_text() {
    let old = format!("{}  sample old\n{}", filler(0, 12), filler(12, 20));
    let new = format!(
        "new_heading_one\n{}new_heading_two\n  sample new\n{}",
        filler(0, 12),
        filler(12, 20)
    );
    for header in headers(&old, &new) {
        assert!(header.ends_with("@@"), "{header}");
        assert!(!header.contains("new_heading"), "{header}");
    }

    let old = format!("old_heading\n{}  sample old\n", filler(0, 12));
    let new = format!("new_heading\n{}  sample new\n", filler(0, 12));
    let got = headers(&old, &new);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[0].ends_with("@@"), "{got:?}");
    assert!(got[1].ends_with("@@ old_heading"), "{got:?}");

    let lines = ["  a", "fake_heading", "  b", "new_only"];
    assert_eq!(function_context(&lines, 1), None);
    assert_eq!(function_context(&lines, 2).as_deref(), Some("fake_heading"));
    assert_eq!(function_context(&lines, 3).as_deref(), Some("fake_heading"));
    assert_eq!(function_context(&["  a", "  b"], 2), None);
}

#[test]
fn function_context_is_cut_at_a_boundary() {
    assert_eq!(count(MAX_FUNC_CONTEXT_BYTES), 80);
    let max = count(MAX_FUNC_CONTEXT_BYTES);

    let over = format!("f{}\u{e9}", "x".repeat(max - 2));
    assert_eq!(over.len(), max + 1);
    let cut = function_context(&[over.as_str(), "  body"], 1).unwrap();
    assert!(cut.len() == max - 1 || cut.len() == max, "{}", cut.len());
    assert!(over.starts_with(&cut), "{cut:?}");
    assert_eq!(cut, over[..max - 1]);

    let exact = format!("f{}", "x".repeat(max - 1));
    let kept = function_context(&[exact.as_str(), "  body"], 1).unwrap();
    assert_eq!(kept, exact);

    let longer = format!("g{}", "y".repeat(max + 20));
    let cut = function_context(&[longer.as_str()], 1).unwrap();
    assert_eq!(cut, longer[..max]);

    for line in [
        "fake_heading   ",
        "fake_heading\r",
        "fake_heading \t\r",
        "fake_heading\r\n",
        "fake_heading  \n",
        "fake_heading\x0b\x0c ",
    ] {
        let got = function_context(&[line, "  body"], 1);
        assert_eq!(got.as_deref(), Some("fake_heading"), "{line:?}");
    }
    let inner = function_context(&["fake heading  with\tinner space \r"], 1);
    assert_eq!(inner.as_deref(), Some("fake heading  with\tinner space"));
}

#[test]
fn no_context_before_the_first_line() {
    let got = headers("old first\nsecond\nthird\n", "new first\nsecond\nthird\n");
    assert_eq!(got, ["@@ -1,3 +1,3 @@"]);
    assert!(got[0].ends_with("@@"));
    assert_eq!(function_context(&["old first", "second"], 0), None);
    assert_eq!(function_context(&[], 0), None);
}
