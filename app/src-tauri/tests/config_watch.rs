use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use peroun_config::locations::memory_dir;
use peroun_lib::LiveSession;
use peroun_lib::config::types::{
    MAX_WATCHED_FOLDERS, OUTSIDE_SETTLE_POLLS, TEXT_NOTICE_OUTSIDE, TEXT_NOTICE_OUTSIDE_NEW,
};
use peroun_lib::config::watch::Watch;
use peroun_paths::{Env, Os};

type Posts = Vec<(String, String)>;

const BODY: &str = "Fake instructions.\n";
const ACP: &str = "fake-acp-agent";

fn n<T: TryInto<usize>>(value: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    value.try_into().unwrap()
}

fn settle() -> usize {
    n(OUTSIDE_SETTLE_POLLS)
}

fn this_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

// Every write gets its own modification time, so a stamp never repeats by accident.
fn put(path: &Path, text: &str) {
    static TICK: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    let tick = TICK.fetch_add(1, Ordering::SeqCst);
    let when = UNIX_EPOCH + Duration::from_secs(1_800_000_000 + tick * 7);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(when)
        .unwrap();
}

fn line(template: &str, list: &str) -> String {
    let start = template
        .find('{')
        .expect("a placeholder for the categories");
    let end = start + template[start..].find('}').expect("a closed placeholder");
    format!("{}{list}{}", &template[..start], &template[end + 1..])
}

fn restart(list: &str) -> String {
    line(TEXT_NOTICE_OUTSIDE, list)
}

fn to(key: &str, text: String) -> (String, String) {
    (key.to_string(), text)
}

fn live(key: &str, cwd: &Path, agent_id: Option<&str>) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        agent_session_id: Some(format!("agent-{key}")),
        profile_id: None,
        permission_mode: None,
        state: "ready".to_string(),
        agent_id: agent_id.map(str::to_string),
        model: None,
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    config: PathBuf,
    folders: Vec<PathBuf>,
    env: Env,
    known: Vec<PathBuf>,
    watch: Watch,
}

impl Rig {
    fn new(folders: usize) -> Rig {
        Rig::named((0..folders).map(|i| format!("fake-{i:03}")).collect())
    }

    fn named(names: Vec<String>) -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let config = base.join("config");
        let home = base.join("home");
        fs::create_dir_all(&config).unwrap();
        let folders: Vec<PathBuf> = names
            .iter()
            .map(|name| home.join("work").join(name))
            .collect();
        for dir in &folders {
            fs::create_dir_all(dir).unwrap();
        }
        let mut vars = HashMap::new();
        vars.insert(
            "CLAUDE_CONFIG_DIR".to_string(),
            config.to_string_lossy().into_owned(),
        );
        let env = Env {
            os: this_os(),
            home,
            vars,
            path: vec![],
        };
        Rig {
            _tmp: tmp,
            config,
            known: folders.clone(),
            folders,
            env,
            watch: Watch::new(),
        }
    }

    fn poll(&self, live: &[LiveSession]) -> Posts {
        let posts = Mutex::new(Vec::new());
        self.watch
            .poll_with(&self.env, &self.known, live, &|key, text| {
                posts
                    .lock()
                    .unwrap()
                    .push((key.to_string(), text.to_string()));
            });
        posts.into_inner().unwrap()
    }

    fn quiet(&self, live: &[LiveSession], polls: usize) {
        for i in 0..polls {
            assert_eq!(self.poll(live), Posts::new(), "poll {i}");
        }
    }

    // The posts of the poll at which a change made just before settles; earlier polls post nothing.
    fn settled(&self, live: &[LiveSession]) -> Posts {
        self.quiet(live, settle() - 1);
        let mut posts = self.poll(live);
        posts.sort();
        posts
    }

    fn user(&self, rel: &str) -> PathBuf {
        self.config.join(rel)
    }

    fn project(&self, i: usize, rel: &str) -> PathBuf {
        self.folders[i].join(rel)
    }
}

fn status_line(command: &str) -> String {
    format!("{{\"statusLine\": {{\"type\": \"command\", \"command\": \"{command}\"}}}}\n")
}

#[test]
fn baselines_announce_nothing() {
    let r = Rig::new(2);
    put(&r.user("settings.json"), "{\"model\": \"fake-model-a\"}\n");
    put(&r.user("CLAUDE.md"), BODY);
    put(&r.project(0, "CLAUDE.md"), BODY);
    put(&r.project(0, ".claude/settings.json"), "{}\n");
    put(&r.project(1, "CLAUDE.md"), BODY);
    let one = [live("fake-s1", &r.folders[0], None)];

    assert_eq!(r.poll(&one), Posts::new());
    assert_eq!(r.poll(&one), Posts::new());

    let two = [
        live("fake-s1", &r.folders[0], None),
        live("fake-s2", &r.folders[1], None),
    ];
    r.quiet(&two, settle() + 1);
}

#[test]
fn a_settled_change_is_announced_once() {
    let r = Rig::new(1);
    let file = r.project(0, "CLAUDE.md");
    put(&file, BODY);
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    put(&file, "Fake instructions, edited elsewhere.\n");

    assert_eq!(r.settled(&s), [to("fake-s1", restart("instructions"))]);
    r.quiet(&s, settle() + 2);
}

#[test]
fn unsettled_changes_wait() {
    let r = Rig::new(1);
    let file = r.project(0, "CLAUDE.md");
    put(&file, BODY);
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    for i in 0..settle() + 3 {
        put(&file, &format!("Fake instructions, edit {i}.\n"));
        assert_eq!(r.poll(&s), Posts::new(), "edit {i}");
    }

    let mut posts = Posts::new();
    for _ in 0..settle() {
        posts.extend(r.poll(&s));
    }
    assert_eq!(posts, [to("fake-s1", restart("instructions"))]);
}

#[test]
fn own_writes_are_not_announced() {
    let r = Rig::new(1);
    let file = r.user("settings.json");
    put(&file, "{\"model\": \"fake-model-a\"}\n");
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    put(&file, &status_line("echo fake-one"));
    r.watch.wrote(&file);
    r.quiet(&s, settle() + 1);

    put(&file, &status_line("echo fake-two"));
    assert_eq!(r.poll(&s), Posts::new());
    r.watch.wrote(&file);
    r.quiet(&s, settle() + 1);

    put(&file, &status_line("echo fake-three"));
    assert_eq!(r.settled(&s), [to("fake-s1", restart("status line"))]);
}

#[test]
fn plugin_manager_writes_are_not_outside() {
    let r = Rig::new(1);
    let file = r.user("settings.json");
    put(&file, "{\"model\": \"fake-model-a\"}\n");
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    let enabled = r#"{
  "model": "fake-model-a",
  "enabledPlugins": { "fake-plugin@fake-market": true },
  "extraKnownMarketplaces": {
    "fake-market": { "source": { "source": "directory", "path": "/fake/market" } }
  }
}
"#;
    put(&file, enabled);
    r.quiet(&s, settle() + 1);

    let with_status = r#"{
  "model": "fake-model-a",
  "enabledPlugins": { "fake-plugin@fake-market": false, "other-plugin@fake-market": true },
  "extraKnownMarketplaces": {
    "fake-market": { "source": { "source": "directory", "path": "/fake/market" } },
    "other-market": { "source": { "source": "directory", "path": "/fake/other" } }
  },
  "statusLine": { "type": "command", "command": "echo fake" }
}
"#;
    put(&file, with_status);
    assert_eq!(r.settled(&s), [to("fake-s1", restart("status line"))]);
    r.quiet(&s, settle() + 1);
}

#[test]
fn apply_now_categories_are_dropped() {
    let r = Rig::new(1);
    let user = r.user("settings.json");
    let local = r.project(0, ".claude/settings.local.json");
    put(&user, "{}\n");
    put(&local, "{}\n");
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    put(
        &local,
        "{\"permissions\": {\"allow\": [\"Bash(echo fake:*)\"]}}\n",
    );
    r.quiet(&s, settle() + 1);

    put(&user, "{\"env\": {\"FOO\": \"fake-value\"}}\n");
    r.quiet(&s, settle() + 1);

    let with_status = r#"{
  "env": { "FOO": "fake-value" },
  "statusLine": { "type": "command", "command": "echo fake" }
}
"#;
    put(&user, with_status);
    assert_eq!(r.settled(&s), [to("fake-s1", restart("status line"))]);
}

#[test]
fn memory_is_not_watched() {
    let r = Rig::new(1);
    let memory = memory_dir(&r.config, &r.folders[0]);
    put(&memory.join("MEMORY.md"), BODY);
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    put(
        &memory.join("MEMORY.md"),
        "Fake memory, saved by the agent.\n",
    );
    put(&memory.join("fake-note.md"), BODY);
    put(&memory.parent().unwrap().join("fake-session.jsonl"), "{}\n");
    r.quiet(&s, settle() + 2);
}

#[test]
fn notices_reach_by_folder() {
    let r = Rig::new(2);
    put(&r.user("CLAUDE.md"), BODY);
    put(&r.project(0, "CLAUDE.md"), BODY);
    put(&r.project(1, "CLAUDE.md"), BODY);
    let s = [
        live("fake-a", &r.folders[0], None),
        live("fake-b", &r.folders[1], None),
        live("fake-c", &r.folders[0], Some(ACP)),
    ];
    r.quiet(&s, 1);

    put(&r.user("CLAUDE.md"), "Fake user instructions, edited.\n");
    assert_eq!(
        r.settled(&s),
        [
            to("fake-a", restart("instructions")),
            to("fake-b", restart("instructions")),
        ]
    );

    put(
        &r.project(0, "CLAUDE.md"),
        "Fake project instructions, edited.\n",
    );
    assert_eq!(r.settled(&s), [to("fake-a", restart("instructions"))]);
    r.quiet(&s, 1);
}

#[test]
fn one_notice_per_session_per_poll() {
    let r = Rig::new(1);
    put(&r.project(0, "CLAUDE.md"), BODY);
    put(&r.user("commands/fake-cmd.md"), BODY);
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    put(&r.project(0, "CLAUDE.md"), "Fake instructions, edited.\n");
    put(&r.user("commands/fake-cmd.md"), "Fake command, edited.\n");

    let want = restart("instructions, commands");
    assert_eq!(
        want,
        "Agent configuration changed outside Peroun (instructions, commands). \
         Restart the session to use it: Session menu, Restart session."
    );
    assert_eq!(r.settled(&s), [to("fake-s1", want)]);
}

#[test]
fn new_session_categories_say_so() {
    let r = Rig::new(1);
    let file = r.user("settings.json");
    put(&file, "{\"model\": \"fake-model-a\"}\n");
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    put(&file, "{\"model\": \"fake-model-b\"}\n");

    let want = line(TEXT_NOTICE_OUTSIDE_NEW, "model");
    assert_eq!(
        want,
        "Agent configuration changed outside Peroun (model). \
         New sessions use it; this one keeps what it started with."
    );
    assert_eq!(r.settled(&s), [to("fake-s1", want)]);
}

#[test]
fn deleted_and_new_files_count() {
    let r = Rig::new(1);
    let old = r.project(0, ".claude/commands/fake-old.md");
    put(&old, BODY);
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);

    fs::remove_file(&old).unwrap();
    assert_eq!(r.settled(&s), [to("fake-s1", restart("commands"))]);
    r.quiet(&s, 1);

    put(&r.project(0, ".claude/commands/fake-new.md"), BODY);
    assert_eq!(r.settled(&s), [to("fake-s1", restart("commands"))]);
    r.quiet(&s, 1);
}

#[test]
fn poll_stops_without_sessions() {
    let r = Rig::new(1);
    let file = r.project(0, "CLAUDE.md");
    put(&file, BODY);
    let s = [live("fake-s1", &r.folders[0], None)];
    r.quiet(&s, 1);
    r.quiet(&[], 1);

    put(
        &file,
        "Fake instructions, edited while no session was open.\n",
    );
    r.quiet(&[], settle() + 1);

    let again = [live("fake-s2", &r.folders[0], None)];
    r.quiet(&again, settle() + 1);

    put(&file, "Fake instructions, edited again.\n");
    assert_eq!(r.settled(&again), [to("fake-s2", restart("instructions"))]);
}

#[test]
fn watched_folders_are_capped() {
    let cap = n(MAX_WATCHED_FOLDERS);
    // Folder names count down, so the oldest sessions' folders are not the first by path.
    let r = Rig::named((0..=cap).rev().map(|i| format!("fake-{i:03}")).collect());
    let s: Vec<LiveSession> = (0..=cap)
        .map(|i| live(&format!("fake-s{i:03}"), &r.folders[i], None))
        .collect();
    for i in 0..=cap {
        put(&r.project(i, "CLAUDE.md"), BODY);
    }
    r.quiet(&s, 1);

    for i in 0..=cap {
        put(&r.project(i, "CLAUDE.md"), "Fake instructions, edited.\n");
    }

    let want: Posts = (0..cap)
        .map(|i| to(&format!("fake-s{i:03}"), restart("instructions")))
        .collect();
    assert_eq!(r.settled(&s), want);
    r.quiet(&s, 1);
}
