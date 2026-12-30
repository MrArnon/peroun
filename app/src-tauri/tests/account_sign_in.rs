#[path = "helpers/account_harness.rs"]
mod harness;

use std::process::Command;
use std::time::Duration;

use harness::*;
use peroun_lib::agents::account::{
    ACCOUNT_OUTPUT_MAX, ACCOUNT_RECOGNISE_MS, ACCOUNT_SIGN_IN_MS, AccountSignInEvent, choices_with,
    routed_with, sign_in_cancel, sign_in_with, sign_out_with, status_with,
};
use serde_json::{Map, Value, json};

const LABELS: [&str; 3] = [
    "Subscription account",
    "Organization account (SSO)",
    "Developer console account",
];
const GONE: Duration = Duration::from_secs(10);
// Wider than ACCOUNT_RECOGNISE_MS, so a run that waits for its recognise time still ends here.
const FALLBACK_WAIT: Duration = Duration::from_secs(45);

fn choice_id(parts: Parts, label: &str) -> String {
    let choices = serde_json::to_value(choices_with(&parts.deps())).unwrap();
    choices
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["label"] == label)
        .and_then(|c| c["id"].as_str())
        .unwrap_or_else(|| panic!("no choice labelled {label}: {choices}"))
        .to_string()
}

fn status_args_ok(run: &RunRecord) -> bool {
    run.args == ["auth", "status"] || run.args == ["auth", "status", "--json"]
}

fn signed_out_text() -> String {
    fixture("status-signed-out.json")["json"].to_string()
}

#[test]
fn status_reads_the_ruled_fields() {
    let lab = Lab::new();
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let deps = parts.deps();

    lab.status_answer(&signed_out_text(), 1);
    assert_eq!(
        status_json(&status_with(&deps)),
        json!({ "state": "signedOut", "kind": null, "routed": null })
    );

    let mut key = fixture("status-key.json")["json"].clone();
    key["email"] = json!("fake.person@example.invalid");
    key["orgName"] = json!("Fake Organisation");
    lab.status_answer(&key.to_string(), 0);
    let status = status_json(&status_with(&deps));
    assert_eq!(
        status,
        json!({ "state": "signedIn", "kind": "key", "routed": null })
    );
    let text = status.to_string();
    for private in ["fake.person", "Fake Organisation", "/work/config"] {
        assert!(!text.contains(private), "{private} in {text}");
    }

    let mut future = fixture("status-signed-out.json")["json"].clone();
    future["loggedIn"] = json!(true);
    future["authMethod"] = json!("_fake_future_method");
    lab.status_answer(&future.to_string(), 0);
    assert_eq!(
        status_json(&status_with(&deps)),
        json!({ "state": "signedIn", "kind": null, "routed": null }),
        "a kind the ruling does not name is not guessed"
    );

    let unreadable = [
        ("Not logged in. Run claude auth login to authenticate.\n", 1),
        (concat!("{\"loggedIn\": t", "ru"), 0),
        ("", 0),
        ("{\"authMethod\": \"api_key\"}", 0),
    ];
    for (text, exit) in unreadable {
        lab.status_answer(text, exit);
        assert_eq!(
            status_json(&status_with(&deps))["state"],
            "unknown",
            "{text:?}"
        );
    }
    let runs = lab.runs();
    assert_eq!(runs.len(), 3 + unreadable.len());
    assert!(runs.iter().all(status_args_ok), "{runs:?}");

    for version in ["2.1.357", "2.1.359", "", "not a version"] {
        let other = lab.parts(lab.owner_env(), version, Clock::real());
        assert_eq!(
            status_json(&status_with(&other.deps()))["state"],
            "unknown",
            "{version:?}"
        );
    }
    assert_eq!(
        lab.runs().len(),
        runs.len(),
        "no status run outside the ruled versions"
    );

    let slow = Lab::new();
    slow.status_answer(&signed_out_text(), 1);
    slow.status_sleep(60_000);
    let parts = slow.parts(slow.owner_env(), ruled_version(), Clock::manual());
    let answer = spawn_status(parts);
    assert!(answer.recv_timeout(Duration::from_millis(1500)).is_err());
    parts.clock.set_ms(29_000);
    assert!(
        answer.recv_timeout(Duration::from_millis(1500)).is_err(),
        "answered before its 30 s"
    );
    parts.clock.set_ms(30_001);
    let status = answer
        .recv_timeout(GONE)
        .expect("the status run is given up after 30 s");
    assert_eq!(status["state"], "unknown");
    assert_eq!(status["kind"], Value::Null);
    let run = slow.runs_of(&["auth", "status"]).pop().unwrap();
    assert!(gone_within(run.pid, GONE), "the timed-out run was stopped");
}

fn env_map(pairs: &[(&str, &str)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), json!(v)))
        .collect()
}

fn env_list(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn use_my_settings_routed_elsewhere_refuses_sign_in() {
    let plain = env_list(&[("PATH", "/fake/bin"), ("ANTHROPIC_MODEL", "fake-model")]);
    assert_eq!(routed_with(&Map::new(), &plain), None);
    assert_eq!(
        routed_with(
            &env_map(&[("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")]),
            &plain
        ),
        None
    );

    let base = [("ANTHROPIC_BASE_URL", "https://gateway.example.invalid/v1")];
    assert_eq!(
        routed_with(&env_map(&base), &plain).as_deref(),
        Some("gateway.example.invalid"),
        "the owner's settings send runs to a base address"
    );
    let mut env = plain.clone();
    env.extend(env_list(&[(
        "ANTHROPIC_BASE_URL",
        "https://proxy.example.invalid/",
    )]));
    assert_eq!(
        routed_with(&Map::new(), &env).as_deref(),
        Some("proxy.example.invalid"),
        "Peroun's own environment sends runs to a base address"
    );

    let elsewhere = [
        ("ANTHROPIC_API_KEY", "FAKE_KEY_sample_0000"),
        ("ANTHROPIC_AUTH_TOKEN", "FAKE_TOKEN_sample_0000"),
        ("CLAUDE_CODE_USE_BEDROCK", "1"),
        ("CLAUDE_CODE_USE_VERTEX", "1"),
        ("CLAUDE_CODE_USE_FOUNDRY", "1"),
    ];
    for pair in elsewhere {
        assert_eq!(
            routed_with(&env_map(&[pair]), &plain).as_deref(),
            Some("another provider"),
            "settings: {pair:?}"
        );
        let mut env = plain.clone();
        env.extend(env_list(&[pair]));
        assert_eq!(
            routed_with(&Map::new(), &env).as_deref(),
            Some("another provider"),
            "environment: {pair:?}"
        );
    }
    assert_eq!(
        routed_with(
            &env_map(&[("apiKeyHelper", "/fake/bin/key-helper")]),
            &plain
        )
        .as_deref(),
        Some("another provider")
    );

    for blank in [
        "ANTHROPIC_BASE_URL",
        "ANTHROPIC_API_KEY",
        "CLAUDE_CODE_USE_BEDROCK",
    ] {
        assert_eq!(
            routed_with(&env_map(&[(blank, "")]), &plain),
            None,
            "{blank}"
        );
        let mut env = plain.clone();
        env.extend(env_list(&[(blank, "")]));
        assert_eq!(routed_with(&Map::new(), &env), None, "{blank}");
    }

    let lab = Lab::new();
    let ok = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let subscription = choice_id(ok, LABELS[0]);
    let mut routed = lab.owner_env();
    routed.extend(env_list(&base));
    let parts = lab.parts(routed, ruled_version(), Clock::real());
    let events = std::sync::Mutex::new(Vec::new());
    let emit = |e: AccountSignInEvent| {
        events
            .lock()
            .unwrap()
            .push(serde_json::to_value(&e).unwrap())
    };
    let refused = sign_in_with(&parts.deps(), &subscription, &emit)
        .expect_err("a sign-in that routes elsewhere is refused");
    assert!(refused.contains("gateway.example.invalid"), "{refused}");
    assert!(events.lock().unwrap().is_empty());
    assert!(lab.runs_of(&["auth", "login"]).is_empty());
}

fn quiet_sign_in(parts: Parts, choice: &str) -> (Result<String, String>, Vec<Value>) {
    let events = std::sync::Mutex::new(Vec::new());
    let emit = |e: AccountSignInEvent| {
        events
            .lock()
            .unwrap()
            .push(serde_json::to_value(&e).unwrap())
    };
    let result = sign_in_with(&parts.deps(), choice, &emit);
    (result, events.into_inner().unwrap())
}

#[test]
fn choices_follow_the_ruled_versions() {
    let lab = Lab::new();
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let choices = serde_json::to_value(choices_with(&parts.deps())).unwrap();
    let labels: Vec<&str> = choices
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["label"].as_str().unwrap())
        .collect();
    assert_eq!(labels, LABELS);
    let mut ids: Vec<&str> = choices
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert!(ids.iter().all(|id| !id.is_empty()));
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 3, "{choices}");
    let subscription = choice_id(parts, LABELS[0]);

    for version in ["2.1.357", "2.1.359", "2.0.358", "", "not a version"] {
        let other = lab.parts(lab.owner_env(), version, Clock::real());
        let none = serde_json::to_value(choices_with(&other.deps())).unwrap();
        assert_eq!(none, json!([]), "{version:?}");
        let (result, events) = quiet_sign_in(other, &subscription);
        assert!(result.is_err(), "{version:?}: no ruled choice to run");
        assert!(events.is_empty());
    }

    let (result, events) = quiet_sign_in(parts, "fake-unknown-choice");
    assert!(result.is_err(), "a choice id outside the list is refused");
    assert!(events.is_empty());
    assert!(lab.runs_of(&["auth", "login"]).is_empty());

    lab.sign_in(&lab.owner_config());
    let (result, events) = quiet_sign_in(parts, &subscription);
    assert!(result.is_err(), "a connection signed in already is refused");
    assert!(events.is_empty());
    assert!(lab.runs_of(&["auth", "login"]).is_empty());
}

// The recorded lines, the program opening its own page right after the address.
fn browser_flow(fixture_name: &str, url: &str, then: &[&str]) -> Vec<String> {
    let mut steps = Vec::new();
    for step in login_steps(fixture_name, url) {
        let address = step == format!("print {url}");
        steps.push(step);
        if address {
            steps.push(format!("browser {url}"));
        }
    }
    steps.extend(then.iter().map(|s| s.to_string()));
    steps
}

#[test]
fn sign_in_opens_the_address_once_and_waits() {
    let cases = [
        (LABELS[0], "login-subscription.json", None),
        (LABELS[1], "login-sso.json", Some("--sso")),
        (LABELS[2], "login-console.json", Some("--console")),
    ];
    for (label, name, flag) in cases {
        let lab = Lab::new();
        let url = fake_url("once");
        lab.script(&browser_flow(
            name,
            &url,
            &["sleep 800", "credentials", "exit 0"],
        ));
        let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
        let id = choice_id(parts, label);
        let (events, result) = spawn_sign_in(parts, &id).finish(WAIT * 2);
        let login_id = result.expect("the sign-in runs");
        assert!(!login_id.is_empty());
        let phases: Vec<&str> = events.iter().map(phase).collect();
        assert_eq!(phases, ["url", "done"], "{label}: {events:?}");
        assert!(
            events
                .iter()
                .all(|e| field(e, "loginId") == Some(login_id.as_str()))
        );
        assert_eq!(field(&events[0], "url"), Some(url.as_str()));

        let opened: Vec<String> = parts
            .opened()
            .into_iter()
            .chain(lab.program_opens())
            .collect();
        assert_eq!(
            opened,
            std::slice::from_ref(&url),
            "{label}: one sign-in opens one page"
        );
        assert!(parts.tabs().is_empty());

        let logins = lab.runs_of(&["auth", "login"]);
        assert_eq!(logins.len(), 1, "{label}");
        let rest: Vec<&str> = logins[0].args[2..].iter().map(String::as_str).collect();
        match flag {
            Some(flag) => assert_eq!(rest, [flag], "{label}"),
            None => assert!(
                rest.is_empty() || rest == ["--claudeai"],
                "{label}: {rest:?}"
            ),
        }
        let ended = logins[0].end.expect("the login ran to its end");
        assert!(
            lab.runs().iter().any(|r| status_args_ok(r) && r.at > ended),
            "{label}: the status is asked after the program exits"
        );
    }

    let lab = Lab::new();
    let url = fake_url("disagrees");
    lab.script(&browser_flow(
        "login-subscription.json",
        &url,
        &["sleep 200", "exit 0"],
    ));
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let (events, _) = spawn_sign_in(parts, &choice_id(parts, LABELS[0])).finish(WAIT * 2);
    assert_eq!(
        events.last().map(phase),
        Some("failed"),
        "exit 0 with a signed-out status is no sign-in: {events:?}"
    );
    assert!(events.iter().all(|e| phase(e) != "done"));

    let lab = Lab::new();
    let url = fake_url("refused");
    let last = "fake-login-failure: the browser answer was refused";
    lab.script(&browser_flow(
        "login-subscription.json",
        &url,
        &["sleep 200", &format!("print {last}"), "exit 1"],
    ));
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let (events, _) = spawn_sign_in(parts, &choice_id(parts, LABELS[0])).finish(WAIT * 2);
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "failed", "{events:?}");
    assert_eq!(field(end, "message"), Some(last));
}

// A fallback: the run's own process group stopped, the tab opened for the same choice.
fn assert_fell_back(lab: &Lab, parts: Parts, id: &str, events: &[Value], login_id: &str) {
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "fallback", "{events:?}");
    assert_eq!(field(end, "ptyId"), Some(TAB_ID));
    assert!(events.iter().all(|e| phase(e) != "done"));
    assert!(events.iter().all(|e| field(e, "loginId") == Some(login_id)));
    assert_eq!(
        parts.tabs(),
        [Some(id.to_string())],
        "the tab runs the same choice"
    );
    for run in lab.runs_of(&["auth", "login"]) {
        assert!(gone_within(run.pid, GONE), "the hidden login was stopped");
    }
    if let Some(pid) = lab.sleeper_pid() {
        assert!(gone_within(pid, GONE), "its process group was stopped");
    }
}

#[test]
fn an_unknown_prompt_falls_back_to_a_tab() {
    let lab = Lab::new();
    lab.script(&[
        "print Opening browser to sign in…".into(),
        "sleeper".into(),
        "prompt Choose an organization for this sign-in [1-2] > ".into(),
        "wait".into(),
    ]);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let id = choice_id(parts, LABELS[1]);
    let (events, result) = spawn_sign_in(parts, &id).finish(FALLBACK_WAIT);
    let login_id = result.expect("the run started");
    assert!(events.iter().all(|e| phase(e) != "url"), "{events:?}");
    assert_fell_back(&lab, parts, &id, &events, &login_id);
    assert!(parts.opened().is_empty());
}

#[test]
fn a_paste_code_prompt_falls_back() {
    let lab = Lab::new();
    let url = fake_url("paste");
    lab.script(&[
        "print Opening browser to sign in…".into(),
        "print If the browser didn't open, visit:".into(),
        format!("print {url}"),
        "sleeper".into(),
        "prompt Paste the code shown in the browser here > ".into(),
        "wait".into(),
    ]);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let id = choice_id(parts, LABELS[0]);
    let (events, result) = spawn_sign_in(parts, &id).finish(FALLBACK_WAIT);
    let login_id = result.expect("the run started");
    assert!(
        events
            .iter()
            .all(|e| ["url", "fallback"].contains(&phase(e))),
        "{events:?}"
    );
    assert_fell_back(&lab, parts, &id, &events, &login_id);
}

#[test]
fn silence_falls_back_after_20_s() {
    assert_eq!(ACCOUNT_RECOGNISE_MS, 20_000);
    assert_eq!(ACCOUNT_SIGN_IN_MS, 600_000);
    let lab = Lab::new();
    lab.script(&["sleeper".into(), "wait".into()]);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::manual());
    let id = choice_id(parts, LABELS[0]);
    let run = spawn_sign_in(parts, &id);
    assert!(run.nothing_for(Duration::from_millis(1500)));
    parts.clock.set_ms(ACCOUNT_RECOGNISE_MS - 1_000);
    assert!(
        run.nothing_for(Duration::from_millis(1500)),
        "no fallback before the recognise time"
    );
    parts.clock.set_ms(ACCOUNT_RECOGNISE_MS + 1);
    let (events, result) = run.finish(WAIT);
    let login_id = result.expect("the run started");
    assert_fell_back(&lab, parts, &id, &events, &login_id);
}

#[test]
fn cancel_stops_the_process_group() {
    let lab = Lab::new();
    let url = fake_url("cancel");
    let mut steps = vec!["sleeper".to_string()];
    steps.extend(browser_flow("login-subscription.json", &url, &["wait"]));
    lab.script(&steps);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let run = spawn_sign_in(parts, &choice_id(parts, LABELS[0]));
    let first = run.next_event(WAIT).expect("the address is shown");
    assert_eq!(phase(&first), "url", "{first}");
    let login_id = field(&first, "loginId").unwrap().to_string();
    sign_in_cancel(&login_id);
    let (events, result) = run.finish(WAIT);
    let end = events.last().expect("an outcome");
    assert_eq!(phase(end), "failed", "{events:?}");
    assert_eq!(field(end, "message"), Some("Cancelled"));
    assert_eq!(field(end, "loginId"), Some(login_id.as_str()));
    assert_eq!(result.ok().as_deref(), Some(login_id.as_str()));
    assert!(parts.tabs().is_empty(), "a cancel opens no tab");
    let login = lab.runs_of(&["auth", "login"]).pop().unwrap();
    assert!(gone_within(login.pid, GONE), "the login was stopped");
    let sleeper = lab.sleeper_pid().expect("the login started a child");
    assert!(gone_within(sleeper, GONE), "its process group was stopped");
}

const LOG_CHILD: &str = "PEROUN_FAKE_ACCOUNT_LOG_CHILD";
const LAST_LINE: &str = "fake-last-line: the sign-in could not finish";

// Prints `total` bytes in all: the recorded lines, filler, then `last`; then exits 1.
fn capped_steps(url: &str, total: usize, last: &str) -> Vec<String> {
    let mut steps: Vec<String> = login_steps("login-subscription.json", url)
        .into_iter()
        .filter(|s| s.starts_with("print "))
        .collect();
    let printed: usize = steps.iter().map(|s| s.len() - "print ".len() + 1).sum();
    let fill = total - printed - (last.len() + 1);
    steps.push(format!("fill {fill}"));
    steps.push(format!("print {last}"));
    steps.push("exit 1".into());
    steps
}

#[test]
fn output_is_capped_and_never_logged() {
    if std::env::var_os(LOG_CHILD).is_none() {
        let name = "output_is_capped_and_never_logged";
        let out = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(LOG_CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{stdout}{stderr}");
        assert!(stdout.contains("1 passed"), "{stdout}{stderr}");
        let all = format!("{stdout}{stderr}");
        for kept in [
            "example.invalid",
            "fake-filler",
            "fake-last-line",
            "zzzzzzzz",
            "Opening browser",
            "Paste code",
            "fake-state",
        ] {
            assert!(
                !all.contains(kept),
                "the log holds the program's output: {kept}"
            );
        }
        return;
    }
    assert_eq!(ACCOUNT_OUTPUT_MAX, 65_536);
    let long = format!("\u{1b}[31mfake-last-line {}\u{1b}[0m", "z".repeat(385));
    for (total, last) in [
        (ACCOUNT_OUTPUT_MAX, LAST_LINE.to_string()),
        (ACCOUNT_OUTPUT_MAX + 1, long),
    ] {
        let lab = Lab::new();
        let url = fake_url("capped");
        lab.script(&capped_steps(&url, total, &last));
        let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
        let (events, _) = spawn_sign_in(parts, &choice_id(parts, LABELS[0])).finish(WAIT * 2);
        let end = events.last().expect("an outcome");
        if phase(end) != "failed" {
            panic!("{total} bytes: the run ended as {}", phase(end));
        }
        let message = field(end, "message").unwrap_or_default();
        if total == ACCOUNT_OUTPUT_MAX {
            assert!(message == LAST_LINE, "{total} bytes: not the last line");
        } else {
            assert!(
                !message.contains('\u{1b}'),
                "the last line keeps its colour codes"
            );
            assert!(
                message.chars().count() <= 300,
                "the last line is over 300 characters"
            );
            assert!(message.starts_with("fake-last-line z"), "not the last line");
        }
    }
}

fn address_of_length(chars: usize) -> String {
    let head = "https://example.invalid/oauth/authorize?state=";
    format!("{head}{}", "a".repeat(chars - head.len()))
}

fn address_run(lab: &Lab, url: &str) -> (Parts, String, SignInRun) {
    lab.script(&[
        "print Opening browser to sign in…".into(),
        "print If the browser didn't open, visit:".into(),
        format!("print {url}"),
        "sleeper".into(),
        "prompt Paste code here if prompted > ".into(),
        "wait".into(),
    ]);
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let id = choice_id(parts, LABELS[0]);
    let run = spawn_sign_in(parts, &id);
    (parts, id, run)
}

#[test]
fn a_bad_address_falls_back() {
    let bad = [
        "http://example.invalid/oauth/authorize?state=fake-state".to_string(),
        address_of_length(2_049),
        "https://example.invalid/oauth/authorize?state=fake\u{202e}state".to_string(),
        "https://example.invalid/oauth/authorize?state=fake\u{85}state".to_string(),
    ];
    let runs: Vec<(Lab, String, Parts, String, SignInRun)> = bad
        .into_iter()
        .map(|url| {
            let lab = Lab::new();
            let (parts, id, run) = address_run(&lab, &url);
            (lab, url, parts, id, run)
        })
        .collect();
    let good = Lab::new();
    let longest = address_of_length(2_048);
    let (good_parts, _, good_run) = address_run(&good, &longest);

    for (lab, url, parts, id, run) in &runs {
        let (events, result) = run.finish(FALLBACK_WAIT);
        let shown = url.escape_debug().to_string();
        assert!(
            events.iter().all(|e| phase(e) != "url"),
            "{shown}: a bad address is never shown: {events:?}"
        );
        assert!(parts.opened().is_empty(), "{shown}: never opened by Peroun");
        let login_id = result.expect("the run started");
        assert_fell_back(lab, *parts, id, &events, &login_id);
    }

    let first = good_run
        .next_event(WAIT)
        .expect("the longest address is shown");
    assert_eq!(phase(&first), "url");
    assert_eq!(field(&first, "url"), Some(longest.as_str()));
    sign_in_cancel(field(&first, "loginId").unwrap());
    let (events, _) = good_run.finish(WAIT);
    assert_eq!(events.last().map(phase), Some("failed"));
    assert!(good_parts.tabs().is_empty());
}

#[test]
fn sign_out_asks_first() {
    let lab = Lab::new();
    lab.sign_in(&lab.owner_config());
    let credentials = lab.owner_config().join(".credentials.json");
    let parts = lab.parts(lab.owner_env(), ruled_version(), Clock::real());
    let deps = parts.deps();

    parts.consent.set(false);
    let answer = serde_json::to_value(sign_out_with(&deps, "Fake account")).unwrap();
    assert_eq!(answer, json!({ "supported": true, "done": false }));
    let asked = parts.consent.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    let question = format!("{} {}", asked[0].0, asked[0].1);
    assert!(question.contains("Sign out of Fake account?"), "{question}");
    assert!(
        question.contains("Its sessions stop working until you sign in again."),
        "{question}"
    );
    assert!(
        lab.runs_of(&["auth", "logout"]).is_empty(),
        "Cancel runs nothing"
    );
    assert!(credentials.is_file());

    parts.consent.set(true);
    let answer = serde_json::to_value(sign_out_with(&deps, "Fake account")).unwrap();
    assert_eq!(answer, json!({ "supported": true, "done": true }));
    assert_eq!(parts.consent.asked().len(), 2);
    let logouts = lab.runs_of(&["auth", "logout"]);
    assert_eq!(logouts.len(), 1);
    assert_eq!(logouts[0].args, ["auth", "logout"]);
    assert!(!credentials.exists(), "the program's own logout ran");

    lab.logout_exit(1);
    let answer = serde_json::to_value(sign_out_with(&deps, "Fake account")).unwrap();
    assert_eq!(answer, json!({ "supported": true, "done": false }));

    let before = lab.runs().len();
    let other = lab.parts(lab.owner_env(), "2.1.357", Clock::real());
    let answer = serde_json::to_value(sign_out_with(&other.deps(), "Fake account")).unwrap();
    assert_eq!(answer, json!({ "supported": false, "done": false }));
    assert!(
        other.consent.asked().is_empty(),
        "nothing to ask without a logout"
    );
    assert_eq!(lab.runs().len(), before);
}
