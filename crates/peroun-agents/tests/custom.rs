use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::custom::{
    add_custom, has_hidden, program_refusal, remove_custom, update_custom, validate_custom,
};
use peroun_agents::resolve::{Resolved, resolve};
use peroun_agents::settings::{
    AgentSettings, CustomAgent, MAX_CUSTOM, MAX_CUSTOM_ARG_CHARS, MAX_CUSTOM_ARGS,
    MAX_CUSTOM_NAME_CHARS,
};
use peroun_agents::table::AGENT_PATHEXT;
use tempfile::TempDir;

const NAME_HIDDEN: &str = "The name holds a hidden or control character";
const PATH_HIDDEN: &str = "This program's path holds hidden characters";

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

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn repeated(n: usize) -> Vec<String> {
    (0..n).map(|_| "-v".to_string()).collect()
}

#[test]
fn custom_names_and_args_are_validated() {
    assert_eq!(MAX_CUSTOM_NAME_CHARS, 100);
    assert_eq!(MAX_CUSTOM_ARGS, 32);
    assert_eq!(MAX_CUSTOM_ARG_CHARS, 1_024);

    assert_eq!(validate_custom("Fake agent", &[]), Ok(()));
    assert_eq!(validate_custom("x", &args(&["--acp"])), Ok(()));
    assert_eq!(validate_custom(&"a".repeat(100), &[]), Ok(()));
    assert_eq!(validate_custom(&"é".repeat(100), &[]), Ok(()));
    let empty = validate_custom("", &[]).unwrap_err();
    let long_name = validate_custom(&"a".repeat(101), &[]).unwrap_err();
    assert!(validate_custom(&"é".repeat(101), &[]).is_err());

    assert_eq!(validate_custom("Fake agent", &repeated(32)), Ok(()));
    let many = validate_custom("Fake agent", &repeated(33)).unwrap_err();
    assert_eq!(validate_custom("Fake agent", &["a".repeat(1_024)]), Ok(()));
    assert_eq!(validate_custom("Fake agent", &["é".repeat(1_024)]), Ok(()));
    let long_arg = validate_custom("Fake agent", &["a".repeat(1_025)]).unwrap_err();
    assert!(validate_custom("Fake agent", &["é".repeat(1_025)]).is_err());
    assert_eq!(validate_custom("Fake agent", &[String::new()]), Ok(()));

    let hidden_name = validate_custom("Fake\u{202E}agent", &[]).unwrap_err();
    assert_eq!(hidden_name, NAME_HIDDEN);
    let hidden_arg = validate_custom("Fake agent", &args(&["a\u{200B}b"])).unwrap_err();

    let lines = [&long_name, &many, &long_arg, &hidden_name];
    for (i, a) in lines.iter().enumerate() {
        assert!(!a.is_empty());
        for b in &lines[i + 1..] {
            assert_ne!(a, b);
        }
    }
    for other in [&many, &long_arg, &hidden_name, &hidden_arg] {
        assert_ne!(&empty, other);
    }
    assert_ne!(&hidden_arg, &long_name);
    assert_ne!(&hidden_arg, &many);
    assert_ne!(&hidden_arg, &long_arg);

    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    let good = program(&bin, "fake-agent");
    let mut s = AgentSettings::default();
    let refused = [
        PathBuf::from("fake-agent"),
        bin.clone(),
        bin.join("fake-missing"),
    ];
    for bad in refused {
        assert!(
            add_custom(&mut s, "Fake agent", bad.clone(), vec![]).is_err(),
            "{}",
            bad.display()
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let plain = bin.join("fake-plain-file");
        fs::write(&plain, b"fake").unwrap();
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(add_custom(&mut s, "Fake agent", plain, vec![]).is_err());
    }
    assert!(add_custom(&mut s, "", good.clone(), vec![]).is_err());
    assert!(add_custom(&mut s, "Fake agent", good.clone(), repeated(33)).is_err());
    assert!(s.custom.is_empty());
    assert_eq!(s.next_custom, 0);
    assert_eq!(
        add_custom(&mut s, "Fake agent", good, args(&["--acp"])),
        Ok("custom-1".to_string())
    );
    assert!(update_custom(&mut s, "custom-1", "", vec![]).is_err());
    assert_eq!(s.custom[0].name, "Fake agent");
}

#[test]
fn custom_agents_are_capped() {
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    let mut s = AgentSettings::default();
    for n in 1..=MAX_CUSTOM {
        let prog = program(&bin, &format!("fake-agent-{n}"));
        let id = add_custom(&mut s, &format!("Fake agent {n}"), prog, vec![]).unwrap();
        assert_eq!(id, format!("custom-{n}"));
    }
    let extra = program(&bin, "fake-agent-extra");
    assert!(add_custom(&mut s, "One too many", extra, vec![]).is_err());
    assert_eq!(s.custom.len(), MAX_CUSTOM);
    assert_eq!(s.next_custom, u32::try_from(MAX_CUSTOM).unwrap());
    assert!(s.custom.iter().all(|c| c.name != "One too many"));
}

#[test]
fn custom_ids_are_never_reused() {
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    let (one, two) = (program(&bin, "fake-one"), program(&bin, "fake-two"));
    let mut s = AgentSettings::default();
    assert_eq!(
        add_custom(&mut s, "One", one.clone(), args(&["--acp"])),
        Ok("custom-1".to_string())
    );
    assert_eq!(
        add_custom(&mut s, "Two", two.clone(), vec![]),
        Ok("custom-2".to_string())
    );
    s.chosen.insert("gemini".to_string(), two.clone());
    s.chosen.insert("qwen".to_string(), one.clone());
    s.consent(&two).unwrap();

    remove_custom(&mut s, "custom-2");
    assert_eq!(ids(&s), ["custom-1"]);
    assert!(!s.chosen.values().any(|p| p == &two));
    assert_eq!(s.chosen.get("qwen"), Some(&one));
    assert!(s.is_consented(&two));

    let three = program(&bin, "fake-three");
    assert_eq!(
        add_custom(&mut s, "Three", three, vec![]),
        Ok("custom-3".to_string())
    );
    assert_eq!(s.next_custom, 3);

    update_custom(
        &mut s,
        "custom-1",
        "Renamed",
        args(&["--stdio", "fake value"]),
    )
    .unwrap();
    let first = s.custom.iter().find(|c| c.id == "custom-1").unwrap();
    assert_eq!(
        first,
        &CustomAgent {
            id: "custom-1".to_string(),
            name: "Renamed".to_string(),
            program: one.clone(),
            args: args(&["--stdio", "fake value"]),
        }
    );
    assert!(update_custom(&mut s, "custom-2", "Gone", vec![]).is_err());

    let folder = tmp.path().join("config");
    fs::create_dir_all(&folder).unwrap();
    s.save(&folder).unwrap();
    let (mut loaded, _) = AgentSettings::load(&folder).unwrap();
    assert_eq!(loaded.next_custom, 3);
    remove_custom(&mut loaded, "custom-3");
    let four = program(&bin, "fake-four");
    assert_eq!(
        add_custom(&mut loaded, "Four", four, vec![]),
        Ok("custom-4".to_string())
    );
    assert_eq!(ids(&loaded), ["custom-1", "custom-4"]);
}

fn ids(s: &AgentSettings) -> Vec<&str> {
    s.custom.iter().map(|c| c.id.as_str()).collect()
}

#[test]
fn hidden_characters_are_refused() {
    for name in ["Fake\u{202E}agent", "Fake\u{200B}agent"] {
        assert_eq!(
            validate_custom(name, &[]),
            Err(NAME_HIDDEN.to_string()),
            "{name:?}"
        );
    }
    let arg_lines: Vec<String> = ["--x\u{202E}", "a\u{200B}b", "a\tb"]
        .into_iter()
        .map(|arg| validate_custom("Fake agent", &args(&[arg])).unwrap_err())
        .collect();
    assert!(!arg_lines[0].is_empty());
    assert!(
        arg_lines.iter().all(|line| line == &arg_lines[0]),
        "{arg_lines:?}"
    );
    assert_eq!(
        validate_custom("Caf\u{e9} agent", &args(&["a b", "caf\u{e9}"])),
        Ok(())
    );

    for text in [
        "\u{202E}", "\u{200B}", "\u{FEFF}", "\t", "\n", "\r", "\u{7}", "\u{2066}",
    ] {
        assert!(has_hidden(&format!("fake{text}text")), "{text:?}");
    }
    for text in [
        "",
        "fake text",
        "caf\u{e9}",
        "--api-key=fake",
        "C:\\fake\\agent.exe",
    ] {
        assert!(!has_hidden(text), "{text:?}");
    }

    let program = PathBuf::from(if cfg!(windows) {
        "C:\\fake\\ag\u{202E}ent.exe"
    } else {
        "/fake/ag\u{202E}ent"
    });
    assert_eq!(program_refusal(&program), Some(PATH_HIDDEN));
    let s = AgentSettings {
        custom: vec![CustomAgent {
            id: "custom-1".to_string(),
            name: "Fake agent".to_string(),
            program,
            args: vec![],
        }],
        next_custom: 1,
        ..AgentSettings::default()
    };
    assert_eq!(
        resolve(&s, "custom-1", OsStr::new(""), pathext()),
        Resolved::Refused {
            reason: PATH_HIDDEN.to_string()
        }
    );

    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let program = Path::new(OsStr::from_bytes(b"/fake/ag\xffent")).to_path_buf();
        assert_eq!(program_refusal(&program), Some(PATH_HIDDEN));
        let mut s = s.clone();
        s.custom[0].program = program;
        assert_eq!(
            resolve(&s, "custom-1", OsStr::new(""), pathext()),
            Resolved::Refused {
                reason: PATH_HIDDEN.to_string()
            }
        );
    }
}
