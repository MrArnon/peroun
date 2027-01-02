// Items are imported by module glob, so where each one lives inside the crate stays free.
#![allow(unused_imports)]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::PathBuf;

use peroun_agents::NOT_AVAILABLE;
use peroun_agents::custom::*;
use peroun_agents::resolve::*;
use peroun_agents::rows::*;
use peroun_agents::settings::*;
use peroun_agents::table::*;
use serde_json::json;

#[test]
fn agents_crate_smoke() {
    assert_eq!(NOT_AVAILABLE, "Not available yet");
    assert_eq!(AGENT_PATHEXT, ".COM;.EXE;.BAT;.CMD");
    assert_eq!(SETTINGS_FILE, "agents.json");
    let _: &[AgentRow] = rows();

    let fake_row = AgentRow {
        id: "fake-agent",
        programs: &["fake-agent"],
        args: &["--fake-acp"],
        hint: "fake-installer",
        licence: "Apache-2.0",
        account: None,
    };
    assert_eq!(fake_row.id, "fake-agent");
    let _: Option<&'static AgentRow> = row("fake-agent");
    let _: String = command(&fake_row);
    let _: Option<PathBuf> = find(&fake_row, OsStr::new(""), Some(OsStr::new(AGENT_PATHEXT)));

    let settings = AgentSettings::default();
    assert_eq!(settings.next_custom, 0);
    assert!(settings.chosen.is_empty() && settings.custom.is_empty());
    assert!(settings.consented.is_empty());
    let read: AgentSettings =
        serde_json::from_value(json!({ "chosen": {}, "custom": [], "consented": [] })).unwrap();
    assert_eq!(read, settings);
    assert_eq!(read.next_custom, 0);

    let custom = CustomAgent {
        id: "custom-1".to_string(),
        name: "Fake custom".to_string(),
        program: PathBuf::from("/opt/fake/bin/fake-agent"),
        args: vec!["--fake-acp".to_string()],
    };
    let full = AgentSettings {
        chosen: BTreeMap::from([("fake-agent".to_string(), PathBuf::from("/opt/fake/a"))]),
        custom: vec![custom.clone()],
        next_custom: 1,
        consented: BTreeSet::from([PathBuf::from("/opt/fake/a")]),
    };
    let value = serde_json::to_value(&full).unwrap();
    assert_eq!(value["nextCustom"], 1);
    assert_eq!(value["custom"][0]["name"], "Fake custom");

    for id in ["fake-agent", ""] {
        let resolved = resolve(&full, id, OsStr::new(""), None);
        assert_eq!(resolved, Resolved::Unknown, "{id}");
    }
    assert_eq!(
        resolve(
            &settings,
            "fake-agent",
            OsStr::new(""),
            Some(OsStr::new(AGENT_PATHEXT))
        ),
        Resolved::Unknown
    );
    let launch = Launch {
        agent_id: "fake-agent".to_string(),
        name: "fake-agent --fake-acp".to_string(),
        program: PathBuf::from("/opt/fake/bin/fake-agent"),
        args: vec!["--fake-acp".to_string()],
    };
    for other in [
        Resolved::Ready(launch.clone()),
        Resolved::NeedsConsent(launch),
        Resolved::NotFound {
            hint: "fake-installer".to_string(),
        },
        Resolved::Refused {
            reason: "fake reason".to_string(),
        },
    ] {
        assert_ne!(other, Resolved::Unknown);
    }
    let _: Vec<AgentInfo> = infos(&full, OsStr::new(""), None);
    let info = AgentInfo {
        id: "fake-agent".to_string(),
        name: "fake-agent --fake-acp".to_string(),
        command: "fake-agent --fake-acp".to_string(),
        found: None,
        chosen: None,
        hint: Some("fake-installer".to_string()),
        licence: None,
        custom: false,
        consented: false,
    };
    assert_eq!(serde_json::to_value(&info).unwrap()["id"], "fake-agent");

    let _: u64 = MAX_SETTINGS_BYTES;
    let _: [usize; 5] = [
        MAX_CUSTOM,
        MAX_CONSENTED,
        MAX_CUSTOM_NAME_CHARS,
        MAX_CUSTOM_ARGS,
        MAX_CUSTOM_ARG_CHARS,
    ];
    let _: fn(&std::path::Path) -> Result<(AgentSettings, Option<String>), String> =
        AgentSettings::load;
    let _: fn(&AgentSettings, &std::path::Path) -> Result<(), String> = AgentSettings::save;
    let _: fn(&AgentSettings, &std::path::Path) -> bool = AgentSettings::is_consented;
    let _: fn(&mut AgentSettings, &std::path::Path) -> Result<(), String> = AgentSettings::consent;
    let _: fn(&mut AgentSettings, &std::path::Path) = AgentSettings::forget;
    let _: fn(&std::path::Path) -> Option<PathBuf> = canonical;
    let _: fn(&str) -> bool = has_hidden;
    let _: fn(&str, &[String]) -> Result<(), String> = validate_custom;
    let _: fn(&mut AgentSettings, &str, PathBuf, Vec<String>) -> Result<String, String> =
        add_custom;
    let _: fn(&mut AgentSettings, &str, &str, Vec<String>) -> Result<(), String> = update_custom;
    let _: fn(&mut AgentSettings, &str) = remove_custom;
}
