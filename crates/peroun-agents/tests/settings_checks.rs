use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use peroun_agents::settings::{AgentSettings, CustomAgent, SETTINGS_FILE};

const NOTICE: &str =
    "Agent settings could not be read; they were kept as agents.json.bad and reset";

fn custom(id: &str, name: &str, args: &[&str], program: &str) -> CustomAgent {
    CustomAgent {
        id: id.to_string(),
        name: name.to_string(),
        program: PathBuf::from(program),
        args: args.iter().map(|a| a.to_string()).collect(),
    }
}

fn with(agents: Vec<CustomAgent>) -> AgentSettings {
    AgentSettings {
        custom: agents,
        next_custom: 2,
        ..AgentSettings::default()
    }
}

#[test]
fn edited_entries_the_dialogs_refuse_reset_the_file() {
    let long = "a".repeat(1_025);
    let many: Vec<&str> = vec!["--x"; 33];
    let mut chosen = BTreeMap::new();
    chosen.insert(
        "gemini".to_string(),
        PathBuf::from("/fake/bin/ge\u{200b}mini"),
    );
    let cases = vec![
        with(vec![custom(
            "custom-1",
            "Fake",
            &["--x\u{202e}txt.exe"],
            "/fake/bin/a",
        )]),
        with(vec![custom("custom-1", "Fa\u{7}ke", &[], "/fake/bin/a")]),
        with(vec![custom("custom-1", "", &[], "/fake/bin/a")]),
        with(vec![custom(
            "custom-1",
            "Fake",
            &[long.as_str()],
            "/fake/bin/a",
        )]),
        with(vec![custom("custom-1", "Fake", &many, "/fake/bin/a")]),
        with(vec![custom("custom-1", "Fake", &[], "/fake/bin/\u{202e}a")]),
        with(vec![custom("custom-1", "Fake", &[], "//fake-host/share/a")]),
        with(vec![custom("listed:x", "Fake", &[], "/fake/bin/a")]),
        with(vec![
            custom("custom-1", "Fake", &[], "/fake/bin/a"),
            custom("custom-1", "Other", &[], "/fake/bin/b"),
        ]),
        AgentSettings {
            chosen,
            ..AgentSettings::default()
        },
    ];
    for bad in cases {
        let tmp = tempfile::tempdir().unwrap();
        let text = serde_json::to_vec_pretty(&bad).unwrap();
        fs::write(tmp.path().join(SETTINGS_FILE), &text).unwrap();
        let (settings, notice) = AgentSettings::load(tmp.path()).unwrap();
        assert_eq!(settings, AgentSettings::default(), "{bad:?}");
        assert_eq!(notice.as_deref(), Some(NOTICE), "{bad:?}");
    }
    let good = with(vec![custom(
        "custom-1",
        "Fake",
        &["--acp", "a b"],
        "/fake/bin/a",
    )]);
    let tmp = tempfile::tempdir().unwrap();
    good.save(tmp.path()).unwrap();
    assert_eq!(AgentSettings::load(tmp.path()).unwrap(), (good, None));
}

#[cfg(unix)]
#[test]
fn a_file_that_could_not_be_read_is_never_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join(SETTINGS_FILE);
    with(vec![custom("custom-1", "Fake", &[], "/fake/bin/a")])
        .save(tmp.path())
        .unwrap();
    let before = fs::read(&file).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&file).is_ok() {
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    assert!(AgentSettings::load(tmp.path()).is_err());
    let saved = AgentSettings::default().save(tmp.path());
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(saved.is_err());
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn a_file_that_does_not_parse_is_never_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join(SETTINGS_FILE);
    fs::write(&file, b"{not json").unwrap();
    assert!(AgentSettings::default().save(tmp.path()).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"{not json");
}
