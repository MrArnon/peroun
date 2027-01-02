#[path = "helpers/agent_account_lab.rs"]
mod lab;

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use lab::*;
use peroun_lib::PtyHub;
use peroun_lib::agents::account::{
    SignInTabs, agent_delete_with, agent_sign_in_terminal_with, agent_sign_out_with,
};
use peroun_lib::agents::agent_account::{delete_with, sign_out_with, status_with};
use serde_json::Value;

const CODEX: &str = "conn-fake-codex";
const KIMI: &str = "conn-fake-kimi";
const LOGOUT: [&str; 1] = ["logout"];

fn codex_lab() -> Option<Lab> {
    let lab = Lab::new();
    refused_here(&lab, "codex-acp");
    lab.place(CODEX, "codex-acp");
    lab.signed_in_file(CODEX);
    lab.answer("codex", &LOGOUT, "Successfully logged out\n", 0);
    Some(lab)
}

fn kimi_lab() -> Option<Lab> {
    let lab = Lab::new();
    refused_here(&lab, "kimi");
    let folder = lab.place(KIMI, "kimi");
    fs::create_dir_all(folder.join("credentials")).unwrap();
    fs::write(
        folder.join("credentials/kimi-code.json"),
        "{\"fake\":\"FAKE_0000\"}",
    )
    .unwrap();
    fs::write(
        folder.join("config.toml"),
        "[providers.\"managed:kimi-code\"]\n",
    )
    .unwrap();
    fs::write(folder.join("device_id"), "fake-device-0000").unwrap();
    Some(lab)
}

fn gone(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err()
}

fn done(answer: &impl serde::Serialize) -> bool {
    serde_json::to_value(answer).unwrap()["done"] == Value::Bool(true)
}

fn delete(lab: &Lab, id: &str, agent: Option<&str>) -> Result<bool, String> {
    let deps = agent.map(|a| lab.deps(a, id, true));
    delete_with(&lab.store, id, deps.as_ref(), &lab.consent, &nobody)
}

#[test]
fn a_failed_sign_out_keeps_the_folder() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);

    lab.consent.set(false);
    assert_eq!(delete(&lab, CODEX, Some("codex-acp")), Ok(false));
    assert!(!lab.consent.asked().is_empty(), "deleting asks first");
    assert!(lab.runs().is_empty(), "Cancel runs nothing");

    lab.consent.set(true);
    lab.answer("codex", &LOGOUT, "Error: fake failure\n", 1);
    let failed = delete(&lab, CODEX, Some("codex-acp"));
    assert!(failed.as_ref().is_err_and(|e| !e.is_empty()), "{failed:?}");
    assert_eq!(lab.runs_of("codex", &LOGOUT).len(), 1);
    assert!(folder.join("auth.json").is_file(), "the folder is kept");
    assert!(lab.listed(CODEX), "the connection is kept");
    assert!(lab.trash.calls().is_empty());
}

#[test]
fn delete_removes_the_folder_for_good() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    assert_eq!(delete(&lab, CODEX, Some("codex-acp")), Ok(true));
    let logouts = lab.runs_of("codex", &LOGOUT);
    assert_eq!(logouts.len(), 1, "{:?}", lab.runs());
    let home = logouts[0]
        .env
        .get("CODEX_HOME")
        .expect("the folder's variable");
    assert!(
        home.ends_with(CODEX),
        "the sign-out ran on the folder: {home}"
    );
    assert_eq!(lab.consent.asked().len(), 1, "{:?}", lab.consent.asked());
    assert!(gone(&folder), "removed");
    assert!(!lab.listed(CODEX));
    assert!(lab.trash.calls().is_empty(), "never the Trash");

    let Some(lab) = kimi_lab() else { return };
    let folder = lab.folder(KIMI);
    assert_eq!(delete(&lab, KIMI, Some("kimi")), Ok(true));
    assert_eq!(lab.consent.asked().len(), 1, "its clear is its sign-out");
    assert!(lab.runs().is_empty(), "{:?}", lab.runs());
    assert!(gone(&folder));
    assert!(!lab.listed(KIMI));
    assert!(lab.trash.calls().is_empty(), "never the Trash");
}

#[cfg(unix)]
#[test]
fn a_link_in_the_folder_s_place_is_removed_as_a_link() {
    for agent in [None, Some("kimi")] {
        let (id, saved) = match agent {
            None => (CODEX, "codex-acp"),
            Some(_) => (KIMI, "kimi"),
        };
        let lab = Lab::new();
        if refused_here(&lab, saved) {
            return;
        }
        let folder = lab.save(id, saved).unwrap();
        let elsewhere = lab.root.path().join("elsewhere");
        fs::create_dir_all(elsewhere.join("inner")).unwrap();
        fs::write(elsewhere.join("kept.txt"), "fake").unwrap();
        fs::write(elsewhere.join("inner/kept.txt"), "fake").unwrap();
        fs::remove_dir(&folder).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();

        let answer = delete(&lab, id, agent);
        assert!(
            elsewhere.join("kept.txt").is_file(),
            "{agent:?}: the target is left"
        );
        assert!(
            elsewhere.join("inner/kept.txt").is_file(),
            "{agent:?}: nothing followed"
        );
        assert!(lab.runs().is_empty(), "{:?}", lab.runs());
        assert!(lab.trash.calls().is_empty());
        if agent.is_none() || answer == Ok(true) {
            assert_eq!(answer, Ok(true), "{agent:?}");
            assert!(gone(&folder), "{agent:?}: the link went");
            assert!(!lab.listed(id));
        }
    }
}

#[test]
fn clear_folder_sign_out_keeps_the_connection() {
    let Some(lab) = kimi_lab() else { return };
    let folder = lab.folder(KIMI);
    let deps = lab.deps("kimi", KIMI, true);

    lab.consent.set(false);
    assert!(!done(&sign_out_with(&deps, "Fake kimi", &nobody)));
    assert_eq!(lab.consent.asked().len(), 1, "a sign-out asks first");
    assert!(
        folder.join("credentials/kimi-code.json").is_file(),
        "Cancel clears nothing"
    );

    lab.consent.set(true);
    let answer = sign_out_with(&deps, "Fake kimi", &nobody);
    assert!(done(&answer), "{}", text_of(&answer));
    assert!(folder.is_dir(), "the folder stays");
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        0,
        "and holds nothing"
    );
    assert!(lab.listed(KIMI), "the connection stays");
    assert!(lab.runs().is_empty(), "no program runs: {:?}", lab.runs());
    assert!(lab.trash.calls().is_empty(), "never the Trash");
    assert_eq!(state_of(&status_with(&deps)), "signedOut", "fresh again");
    assert!(lab.runs().is_empty());
}

#[cfg(unix)]
#[test]
fn clear_folder_removes_a_link_inside_as_the_link() {
    let Some(lab) = kimi_lab() else { return };
    let folder = lab.folder(KIMI);
    let elsewhere = lab.root.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("kept.txt"), "fake").unwrap();
    fs::write(elsewhere.join("kept-file.txt"), "fake").unwrap();
    std::os::unix::fs::symlink(&elsewhere, folder.join("linked-dir")).unwrap();
    std::os::unix::fs::symlink(elsewhere.join("kept-file.txt"), folder.join("linked-file"))
        .unwrap();
    std::os::unix::fs::symlink(&elsewhere, folder.join("credentials/linked-inner")).unwrap();

    let answer = sign_out_with(&lab.deps("kimi", KIMI, true), "Fake kimi", &nobody);
    assert!(done(&answer), "{}", text_of(&answer));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    assert!(
        elsewhere.join("kept.txt").is_file(),
        "a linked folder's files are left"
    );
    assert!(
        elsewhere.join("kept-file.txt").is_file(),
        "a linked file is left"
    );
    assert!(lab.listed(KIMI));
}

#[test]
fn no_program_asks_twice_then_removes() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);

    lab.consent.set(false);
    assert_eq!(delete(&lab, CODEX, None), Ok(false));
    assert!(folder.join("auth.json").is_file());
    assert!(lab.listed(CODEX));

    lab.consent.set(true);
    lab.consent.forget();
    assert_eq!(delete(&lab, CODEX, None), Ok(true));
    let asked = lab.consent.asked();
    assert_eq!(asked.len(), 2, "the second question: {asked:?}");
    assert!(lab.runs().is_empty(), "no program runs: {:?}", lab.runs());
    assert!(gone(&folder), "removed for good");
    assert!(!lab.listed(CODEX));
    assert!(lab.trash.calls().is_empty(), "never the Trash");
    assert!(delete(&lab, CODEX, None).is_err(), "gone");
}

#[test]
fn the_default_agent_s_logout_never_runs() {
    let Some(lab) = codex_lab() else { return };
    let deps = lab.deps("codex-acp", CODEX, true);
    assert!(done(&sign_out_with(&deps, "Fake codex-acp", &nobody)));
    lab.signed_in_file(CODEX);
    assert_eq!(delete(&lab, CODEX, Some("codex-acp")), Ok(true));
    let runs = lab.runs();
    assert_eq!(runs.len(), 2, "{runs:?}");
    for run in &runs {
        assert!(
            run.is("codex", &LOGOUT),
            "only the row's own sign-out: {run:?}"
        );
    }
    assert!(runs.iter().all(|r| r.program != "claude"));
    assert!(!runs.iter().any(|r| r.args == ["auth", "logout"]));
}

#[test]
fn delete_ends_the_tab_and_waits_for_sessions() {
    // An agent tab is the folder kind's own sign-in, which Windows does not offer.
    if refused_here(&Lab::new(), "codex-acp") {
        return;
    }
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    fs::remove_file(folder.join("auth.json")).unwrap();
    lab.answer("codex", &["login", "status"], CODEX_SIGNED_OUT, 1);
    lab.waits(
        "codex",
        &["login", "--device-auth"],
        "https://auth.example.invalid/device\r\n",
    );
    let hub = PtyHub::default();
    let tabs = SignInTabs::with_clock(Box::new(Instant::now));
    let deps = lab.deps("codex-acp", CODEX, true);
    let opened = agent_sign_in_terminal_with(&deps, &hub, &tabs, CODEX).expect("the tab opens");
    let pty = serde_json::to_value(opened).unwrap()["ptyId"]
        .as_str()
        .unwrap()
        .to_string();
    let sign_in = lab.wait_run("codex", &["login", "--device-auth"]);
    lab.signed_in_file(CODEX);

    let seen = Mutex::new(Vec::new());
    let live = |id: &str| {
        seen.lock().unwrap().push(id.to_string());
        true
    };
    let refused = agent_delete_with(
        &lab.store,
        CODEX,
        Some(&deps),
        &lab.consent,
        &live,
        &hub,
        &tabs,
    );
    assert!(
        refused.as_ref().is_err_and(|e| e.contains(SESSIONS)),
        "{refused:?}"
    );
    assert!(
        gone_within(sign_in.pid, Duration::from_secs(10)),
        "the tab was ended first"
    );
    let info = hub.list().into_iter().find(|i| i.id == pty);
    assert!(
        info.is_none_or(|i| i.exited.is_some()),
        "the tab's program ended"
    );
    assert!(
        seen.lock().unwrap().iter().all(|id| id == CODEX),
        "{seen:?}"
    );
    assert!(!seen.lock().unwrap().is_empty(), "live was asked");
    assert!(folder.join("auth.json").is_file(), "the folder is kept");
    assert!(lab.listed(CODEX), "the connection is kept");
    assert!(lab.runs_of("codex", &LOGOUT).is_empty(), "no sign-out ran");

    let out = agent_sign_out_with(&deps, &hub, &tabs, CODEX, "Fake codex-acp", &live);
    assert!(text_of(&out).contains(SESSIONS), "{}", text_of(&out));
    assert!(!done(&out));
    let out = sign_out_with(&deps, "Fake codex-acp", &live);
    assert!(text_of(&out).contains(SESSIONS), "{}", text_of(&out));
    assert!(lab.runs_of("codex", &LOGOUT).is_empty(), "no sign-out ran");
    let refused = delete_with(&lab.store, CODEX, Some(&deps), &lab.consent, &live);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains(SESSIONS)),
        "{refused:?}"
    );

    let deleted = agent_delete_with(
        &lab.store,
        CODEX,
        Some(&deps),
        &lab.consent,
        &nobody,
        &hub,
        &tabs,
    );
    assert_eq!(deleted, Ok(true), "once the sessions are closed");
    assert!(gone(&folder));
    for info in hub.list() {
        hub.close(&info.id);
    }
}

#[cfg(unix)]
fn is_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
}

#[cfg(unix)]
#[test]
fn a_partial_clear_reports_and_keeps() {
    use std::os::unix::fs::PermissionsExt;
    if is_root() {
        return;
    }
    let Some(lab) = kimi_lab() else { return };
    let folder = lab.folder(KIMI);
    let locked = folder.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("token.json"), "{\"fake\":\"FAKE_1111\"}").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    let deps = lab.deps("kimi", KIMI, true);

    let answer = sign_out_with(&deps, "Fake kimi", &nobody);
    let text = text_of(&answer);
    assert!(!done(&answer), "{text}");
    assert!(text.contains("Could not sign out of Fake kimi: "), "{text}");
    assert!(lab.listed(KIMI), "the connection is kept");
    assert!(folder.join(MARKER).is_file(), "the marker is kept");
    assert!(locked.join("token.json").is_file());
    let status = status_with(&deps);
    assert_eq!(state_of(&status), "unknown");
    assert!(
        text_of(&status).contains(NOT_FINISHED),
        "{}",
        text_of(&status)
    );

    let failed = delete(&lab, KIMI, Some("kimi"));
    assert!(
        failed
            .as_ref()
            .is_err_and(|e| e.contains("Could not sign out of Fake kimi: ")),
        "{failed:?}"
    );
    assert!(lab.listed(KIMI), "a failed delete keeps the connection");
    assert!(folder.join(MARKER).is_file());
    assert!(lab.runs().is_empty(), "{:?}", lab.runs());

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        done(&sign_out_with(&deps, "Fake kimi", &nobody)),
        "signing out again works"
    );
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        0,
        "the marker went last"
    );
}

// A stored record of a connection off its systems, as a profiles file from another system holds it.
fn stored_off_its_systems(lab: &Lab, id: &str, agent: &str) {
    lab.store
        .save(
            peroun_lib::Profile {
                id: "acct-fake-kept".into(),
                name: "Fake account".into(),
                kind: peroun_lib::ProfileKind::Account {
                    sign_in: peroun_lib::AccountSignIn::Subscription,
                },
                models: None,
                default_model: None,
                has_secret: false,
            },
            None,
        )
        .unwrap();
    let file = lab.app.join("profiles.json");
    let mut text: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let list = match text.as_array_mut() {
        Some(_) => &mut text,
        None => text
            .as_object_mut()
            .unwrap()
            .values_mut()
            .find(|v| v.is_array())
            .expect("the profiles list"),
    };
    let record = serde_json::to_value(connection(id, &format!("Fake {agent}"), agent)).unwrap();
    list.as_array_mut().unwrap().push(record);
    fs::write(&file, text.to_string()).unwrap();
    let folder = lab.folder(id);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("auth.json"), "{\"fake\":\"FAKE_2222\"}").unwrap();
}

#[test]
fn off_its_systems_delete_removes_without_a_run() {
    let lab = Lab::new();
    let on_here = peroun_agents::table::account_on(agent_row("codex-acp"), this_os()).is_some();
    if on_here {
        lab.save(CODEX, "codex-acp").unwrap();
        lab.signed_in_file(CODEX);
    } else {
        stored_off_its_systems(&lab, CODEX, "codex-acp");
    }
    assert!(lab.listed(CODEX), "a stored connection is listed");
    let folder = lab.folder(CODEX);

    assert_eq!(delete(&lab, CODEX, None), Ok(true));
    assert_eq!(lab.consent.asked().len(), 2, "{:?}", lab.consent.asked());
    assert!(lab.runs().is_empty(), "no program runs: {:?}", lab.runs());
    assert!(gone(&folder), "removed for good");
    assert!(!lab.listed(CODEX));
    assert!(lab.trash.calls().is_empty(), "never the Trash");
    assert!(
        lab.listed("acct-fake-kept") || on_here,
        "another connection is kept"
    );

    #[cfg(windows)]
    {
        let lab = Lab::new();
        stored_off_its_systems(&lab, KIMI, "kimi");
        let folder = lab.folder(KIMI);
        let elsewhere = lab.root.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("kept.txt"), "fake").unwrap();
        fs::remove_dir_all(&folder).unwrap();
        // A directory link needs a privilege the runner may not hold; without it, no link case.
        if std::os::windows::fs::symlink_dir(&elsewhere, &folder).is_ok() {
            assert_eq!(delete(&lab, KIMI, None), Ok(true));
            assert!(gone(&folder), "the link went");
            assert!(elsewhere.join("kept.txt").is_file(), "its target is left");
            assert!(!lab.listed(KIMI));
        }
    }
}

#[test]
fn a_session_started_during_delete_puts_the_record_back() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    // A session starts once the sign-out has run, while the record is away.
    let asked = Mutex::new(Vec::new());
    let live = |id: &str| {
        let after = !lab.runs_of("codex", &LOGOUT).is_empty();
        asked.lock().unwrap().push((id.to_string(), after));
        after
    };

    let refused = delete_with(
        &lab.store,
        CODEX,
        Some(&lab.deps("codex-acp", CODEX, true)),
        &lab.consent,
        &live,
    );
    assert!(
        refused.as_ref().is_err_and(|e| e.contains(SESSIONS)),
        "{refused:?}"
    );
    let asked = asked.lock().unwrap().clone();
    assert!(asked.iter().all(|(id, _)| id == CODEX), "{asked:?}");
    assert!(
        asked.iter().any(|(_, after)| !after),
        "asked before the sign-out: {asked:?}"
    );
    assert!(
        asked.iter().any(|(_, after)| *after),
        "asked again after it: {asked:?}"
    );
    assert_eq!(
        lab.runs_of("codex", &LOGOUT).len(),
        1,
        "the sign-out ran in between"
    );
    assert!(lab.listed(CODEX), "the record is put back");
    assert!(folder.is_dir(), "the folder is kept");
    assert!(lab.trash.calls().is_empty());
}
