use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::resolve::{Resolved, resolve};
use peroun_agents::settings::{
    AgentSettings, CustomAgent, MAX_CONSENTED, MAX_CUSTOM, MAX_SETTINGS_BYTES, SETTINGS_FILE,
    canonical,
};
use peroun_agents::table::AGENT_PATHEXT;
use tempfile::TempDir;

const NOTICE: &str =
    "Agent settings could not be read; they were kept as agents.json.bad and reset";
const TOO_MANY: &str = "Too many agent programs are allowed; forget one in Settings → Agents";
const BAD_FILE: &str = "agents.json.bad";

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

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn names(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

fn custom(n: u32, program: PathBuf) -> CustomAgent {
    CustomAgent {
        id: format!("custom-{n}"),
        name: format!("Fake agent {n}"),
        program,
        args: vec!["--acp".to_string(), "fake value".to_string()],
    }
}

fn sample(bin: &Path) -> AgentSettings {
    let mut chosen = BTreeMap::new();
    chosen.insert("gemini".to_string(), bin.join("fake-gemini"));
    let mut consented = BTreeSet::new();
    consented.insert(bin.join("fake-consented"));
    AgentSettings {
        chosen,
        custom: vec![
            custom(1, bin.join("fake-one")),
            custom(3, bin.join("fake-three")),
        ],
        next_custom: 3,
        consented,
    }
}

fn empty_json(len: usize) -> Vec<u8> {
    let mut text = br#"{"chosen":{},"custom":[],"nextCustom":0,"consented":[]}"#.to_vec();
    assert!(text.len() <= len);
    text.resize(len, b' ');
    text
}

fn assert_kept_aside(dir: &Path, bad: &[u8]) {
    let (settings, notice) = AgentSettings::load(dir).unwrap();
    assert_eq!(settings, AgentSettings::default());
    assert_eq!(notice.as_deref(), Some(NOTICE));
    assert!(!dir.join(SETTINGS_FILE).exists());
    assert_eq!(fs::read(dir.join(BAD_FILE)).unwrap(), bad);
}

#[test]
fn settings_round_trip() {
    let tmp = TempDir::new().unwrap();
    let (settings, notice) = AgentSettings::load(tmp.path()).unwrap();
    assert_eq!(settings, AgentSettings::default());
    assert_eq!(notice, None);
    assert!(!tmp.path().join(BAD_FILE).exists());

    let saved = sample(Path::new("/fake/bin"));
    saved.save(tmp.path()).unwrap();
    let text = fs::read_to_string(tmp.path().join(SETTINGS_FILE)).unwrap();
    assert!(text.trim_end().contains('\n'), "pretty JSON: {text}");
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["nextCustom"], 3);
    assert!(value["chosen"].is_object());
    assert!(value["custom"].is_array());
    assert!(value["consented"].is_array());

    let (loaded, notice) = AgentSettings::load(tmp.path()).unwrap();
    assert_eq!(loaded, saved);
    assert_eq!(notice, None);
    assert_eq!(
        names(tmp.path()),
        BTreeSet::from([SETTINGS_FILE.to_string()])
    );
}

#[test]
fn settings_are_read_only_up_to_the_limit() {
    let limit = usize::try_from(MAX_SETTINGS_BYTES).unwrap();
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join(SETTINGS_FILE), empty_json(limit)).unwrap();
    let (settings, notice) = AgentSettings::load(tmp.path()).unwrap();
    assert_eq!(settings, AgentSettings::default());
    assert_eq!(notice, None);
    assert!(tmp.path().join(SETTINGS_FILE).exists());

    let big = empty_json(limit + 1);
    fs::write(tmp.path().join(SETTINGS_FILE), &big).unwrap();
    assert_kept_aside(tmp.path(), &big);
}

#[test]
fn bad_settings_are_kept_aside() {
    let mut too_many_custom = sample(Path::new("/fake/bin"));
    too_many_custom.custom = (1..=u32::try_from(MAX_CUSTOM + 1).unwrap())
        .map(|n| custom(n, PathBuf::from(format!("/fake/bin/agent-{n}"))))
        .collect();
    too_many_custom.next_custom = u32::try_from(MAX_CUSTOM + 1).unwrap();
    let too_many_consented = AgentSettings {
        consented: (0..=MAX_CONSENTED)
            .map(|n| PathBuf::from(format!("/fake/bin/consented-{n}")))
            .collect(),
        ..AgentSettings::default()
    };
    let cases: Vec<Vec<u8>> = vec![
        b"{not json".to_vec(),
        br#"{"chosen":"gemini","custom":[],"consented":[]}"#.to_vec(),
        b"[1, 2, 3]".to_vec(),
        serde_json::to_vec_pretty(&too_many_custom).unwrap(),
        serde_json::to_vec_pretty(&too_many_consented).unwrap(),
    ];
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join(BAD_FILE), b"an older damaged file").unwrap();
    for bad in cases {
        fs::write(tmp.path().join(SETTINGS_FILE), &bad).unwrap();
        assert_kept_aside(tmp.path(), &bad);
        let (_, notice) = AgentSettings::load(tmp.path()).unwrap();
        assert_eq!(notice, None);
    }
}

#[cfg(unix)]
#[test]
fn settings_are_written_atomically() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().join("config");
    fs::create_dir_all(&dir).unwrap();
    let old = sample(Path::new("/fake/old"));
    old.save(&dir).unwrap();
    let before = fs::read(dir.join(SETTINGS_FILE)).unwrap();

    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let result = sample(Path::new("/fake/new")).save(&dir);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(result.is_err());
    assert_eq!(fs::read(dir.join(SETTINGS_FILE)).unwrap(), before);
    assert_eq!(names(&dir), BTreeSet::from([SETTINGS_FILE.to_string()]));
    assert_eq!(AgentSettings::load(&dir).unwrap(), (old, None));
}

#[test]
fn consent_is_per_canonical_path() {
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    let real = program(&bin, "fake-agent");
    let target = canonical(&real).unwrap();
    assert_eq!(target, dunce_free(&real));

    let mut settings = AgentSettings::default();
    #[cfg(unix)]
    {
        let link = bin.join("fake-link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(canonical(&link).as_ref(), Some(&target));
        settings.consent(&link).unwrap();
        assert!(settings.is_consented(&real));
        assert!(settings.is_consented(&link));
        assert_eq!(settings.consented, BTreeSet::from([target.clone()]));
    }
    #[cfg(not(unix))]
    {
        settings.consent(&real).unwrap();
    }
    assert!(settings.is_consented(&real));
    assert!(settings.is_consented(&target));

    let missing = bin.join("fake-missing");
    assert_eq!(canonical(&missing), None);
    assert!(!settings.is_consented(&missing));
    let _ = settings.consent(&missing);
    assert!(!settings.is_consented(&missing));

    let mut full = AgentSettings::default();
    for n in 0..MAX_CONSENTED {
        full.consent(&program(&bin, &format!("fake-many-{n}")))
            .unwrap();
    }
    let extra = program(&bin, "fake-one-too-many");
    assert_eq!(full.consent(&extra), Err(TOO_MANY.to_string()));
    assert_eq!(full.consented.len(), MAX_CONSENTED);
    assert!(!full.is_consented(&extra));

    #[cfg(windows)]
    {
        let text = target.to_string_lossy().into_owned();
        assert!(!text.starts_with(r"\\?\"), "{text}");
    }
}

fn dunce_free(path: &Path) -> PathBuf {
    let canonical = fs::canonicalize(path).unwrap();
    let text = canonical.to_string_lossy().into_owned();
    match text.strip_prefix(r"\\?\") {
        Some(plain) if cfg!(windows) => PathBuf::from(plain),
        _ => canonical,
    }
}

#[test]
fn a_new_path_asks_again() {
    let tmp = TempDir::new().unwrap();
    let (one, two) = (tmp.path().join("one"), tmp.path().join("two"));
    let first = program(&one, "gemini");
    program(&two, "gemini");
    let mut settings = AgentSettings::default();
    settings.consent(&first).unwrap();

    assert!(matches!(
        resolve(&settings, "gemini", &path_of(&[&one]), pathext()),
        Resolved::Ready(_)
    ));
    match resolve(&settings, "gemini", &path_of(&[&two]), pathext()) {
        Resolved::NeedsConsent(launch) => assert!(!settings.is_consented(&launch.program)),
        other => panic!("{other:?}"),
    }
}
