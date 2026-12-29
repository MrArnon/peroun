use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use peroun_test_tools::agent_env::{isolated_agent_env, isolated_agent_env_in};

const FOLDER_VARS: [&str; 9] = [
    "HOME",
    "USERPROFILE",
    "CLAUDE_CONFIG_DIR",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "APPDATA",
    "LOCALAPPDATA",
    "CLAUDE_SECURESTORAGE_CONFIG_DIR",
];
const KEY_VAR: &str = "ANTHROPIC_API_KEY";

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!(
            "peroun-agent-env-{tag}-{}-{nanos}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let dir = std::env::temp_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        Self(fs::canonicalize(&dir).unwrap())
    }

    fn sub(&self, rel: &str) -> PathBuf {
        let p = self.0.join(rel);
        fs::create_dir_all(&p).unwrap();
        p
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn as_map(env: Vec<(String, OsString)>) -> BTreeMap<String, OsString> {
    let names: Vec<&String> = env.iter().map(|(n, _)| n).collect();
    let distinct: BTreeSet<&String> = names.iter().copied().collect();
    assert_eq!(
        names.len(),
        distinct.len(),
        "a variable is set twice: {names:?}"
    );
    env.into_iter().collect()
}

fn path_of(env: &BTreeMap<String, OsString>, name: &str) -> PathBuf {
    PathBuf::from(env.get(name).unwrap_or_else(|| panic!("{name} is not set")))
}

fn home_from_drive(env: &BTreeMap<String, OsString>) -> PathBuf {
    let mut joined = env.get("HOMEDRIVE").expect("HOMEDRIVE is not set").clone();
    joined.push(env.get("HOMEPATH").expect("HOMEPATH is not set"));
    PathBuf::from(joined)
}

fn under(path: &Path, root: &Path) -> bool {
    path.starts_with(root) || fs::canonicalize(path).is_ok_and(|p| p.starts_with(root))
}

fn listing(dir: &Path) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                stack.push(p.clone());
            }
            out.insert(p);
        }
    }
    out
}

#[test]
fn agent_env_stays_under_its_root() {
    let scratch = Scratch::new("root");
    let real_home = scratch.sub("fake-real-home");
    let real_agent = scratch.sub("fake-real-home/.fake-agent");
    let root = scratch.sub("isolated");
    let before = listing(&real_home);

    let env = as_map(isolated_agent_env_in(&root, &real_home, &real_agent));

    for name in FOLDER_VARS {
        let p = path_of(&env, name);
        assert!(p.is_absolute(), "{name} is not absolute: {}", p.display());
        assert!(
            under(&p, &root),
            "{name} lies outside the root: {}",
            p.display()
        );
        assert!(p.is_dir(), "{name} names no folder: {}", p.display());
        assert!(!under(&p, &real_home), "{name} lies in the real home");
    }
    let drive_home = home_from_drive(&env);
    assert!(
        under(&drive_home, &root),
        "HOMEDRIVE and HOMEPATH lie outside the root: {}",
        drive_home.display()
    );
    assert_eq!(listing(&real_home), before, "the real home changed");

    let public_root = scratch.sub("public");
    let public = as_map(isolated_agent_env(&public_root));
    let names: BTreeSet<&String> = env.keys().collect();
    let public_names: BTreeSet<&String> = public.keys().collect();
    assert_eq!(
        public_names, names,
        "the public helper sets other variables"
    );
    for name in FOLDER_VARS {
        let p = path_of(&public, name);
        assert!(
            under(&p, &public_root),
            "{name} lies outside the root: {}",
            p.display()
        );
    }
}

fn panics(f: impl FnOnce()) -> bool {
    catch_unwind(AssertUnwindSafe(f)).is_err()
}

#[test]
fn agent_env_refuses_the_real_home() {
    let scratch = Scratch::new("refuse");
    let real_home = scratch.sub("fake-real-home");
    let real_agent = scratch.sub("fake-agent-config");

    let in_home = real_home.join("nested").join("isolated");
    assert!(
        panics(|| {
            isolated_agent_env_in(&in_home, &real_home, &real_agent);
        }),
        "a root inside the real home was accepted"
    );

    let in_agent = real_agent.join("isolated");
    assert!(
        panics(|| {
            isolated_agent_env_in(&in_agent, &real_home, &real_agent);
        }),
        "a root inside the real agent folder was accepted"
    );

    let beside = scratch.sub("isolated");
    assert!(
        !panics(|| {
            isolated_agent_env_in(&beside, &real_home, &real_agent);
        }),
        "a root beside the real folders was refused"
    );
}

#[test]
fn agent_env_sets_the_home_and_key_variables() {
    let scratch = Scratch::new("vars");
    let real_home = scratch.sub("fake-real-home");
    let real_agent = scratch.sub("fake-real-home/.fake-agent");
    let root = scratch.sub("isolated");

    let env = as_map(isolated_agent_env_in(&root, &real_home, &real_agent));

    for name in FOLDER_VARS
        .iter()
        .copied()
        .chain(["HOMEDRIVE", "HOMEPATH", KEY_VAR])
    {
        assert!(env.contains_key(name), "{name} is not set");
    }
    let home = path_of(&env, "HOME");
    assert_eq!(
        path_of(&env, "USERPROFILE"),
        home,
        "USERPROFILE is not the home"
    );
    assert_eq!(
        home_from_drive(&env),
        home,
        "HOMEDRIVE and HOMEPATH are not the home"
    );
    assert_eq!(
        path_of(&env, "CLAUDE_SECURESTORAGE_CONFIG_DIR"),
        path_of(&env, "CLAUDE_CONFIG_DIR"),
        "the secure storage folder is not the temporary config folder"
    );

    let key = env[KEY_VAR].to_str().expect("the key is not text");
    assert!(!key.is_empty(), "the key is empty");
    assert!(
        key.chars().all(|c| c.is_ascii_graphic()),
        "the key holds spaces or other characters"
    );
    assert!(!Path::new(key).is_absolute(), "the key is a path");
    if let Some(real) = std::env::var_os(KEY_VAR) {
        assert!(
            real != env[KEY_VAR],
            "the key is the real one from the environment"
        );
    }
}
