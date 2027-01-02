#[path = "helpers/agent_account_lab.rs"]
mod lab;

use std::fs;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use lab::*;
use peroun_lib::agents::agent_account::{AgentAccountDeps, read_answer, status_with};

const CODEX: &str = "conn-fake-codex";
const KIMI: &str = "conn-fake-kimi";
const CODEX_STATUS: [&str; 2] = ["login", "status"];
const KIMI_STATUS: [&str; 2] = ["provider", "list"];

fn saved(lab: &Lab) {
    lab.save(CODEX, "codex-acp").unwrap();
    lab.save(KIMI, "kimi").unwrap();
    lab.answer("codex", &CODEX_STATUS, CODEX_SIGNED_IN, 0);
    lab.answer("kimi", &KIMI_STATUS, KIMI_SIGNED_IN, 0);
}

fn status(lab: &Lab, agent: &str, id: &str) -> String {
    state_of(&status_with(&lab.deps(agent, id, true)))
}

fn read(agent: &str, code: i32, out: &str) -> String {
    let answer = read_answer(&spec_of(agent).status, code, out);
    serde_json::to_value(answer)
        .unwrap()
        .as_str()
        .unwrap_or("")
        .to_string()
}

#[test]
fn a_fresh_folder_is_signed_out_without_a_run() {
    let lab = Lab::new();
    if refused_here(&lab, "codex-acp") {
        return;
    }
    saved(&lab);
    for (agent, id) in [("codex-acp", CODEX), ("kimi", KIMI)] {
        assert_eq!(status(&lab, agent, id), "signedOut", "{agent}: empty");
        assert_eq!(
            status(&lab, agent, id),
            "signedOut",
            "{agent}: the fixed file only"
        );
        fs::remove_dir_all(lab.folder(id)).unwrap();
        assert_eq!(status(&lab, agent, id), "signedOut", "{agent}: missing");
    }
    let left: Vec<_> = fs::read_dir(lab.folder(CODEX))
        .map(|d| d.map(|e| e.unwrap().file_name()).collect())
        .unwrap_or_default();
    assert!(left.iter().all(|n| n == CONFIG), "{left:?}");
    assert!(lab.runs().is_empty(), "no status run: {:?}", lab.runs());

    lab.signed_in_file(CODEX);
    lab.signed_in_file(KIMI);
    assert_eq!(status(&lab, "codex-acp", CODEX), "signedIn");
    assert_eq!(status(&lab, "kimi", KIMI), "signedIn");
    assert_eq!(lab.runs().len(), 2, "{:?}", lab.runs());
}

#[test]
fn codex_answers_read_by_exit_and_line() {
    let lab = Lab::new();
    if refused_here(&lab, "codex-acp") {
        return;
    }
    saved(&lab);
    lab.signed_in_file(CODEX);
    for (out, code, state) in [
        (CODEX_SIGNED_IN, 0, "signedIn"),
        ("", 0, "signedIn"),
        (CODEX_SIGNED_OUT, 0, "signedIn"),
        (CODEX_SIGNED_OUT, 1, "signedOut"),
        (
            "Reading the fake folder\nNot logged in yet\n",
            1,
            "signedOut",
        ),
        ("Error: fake failure\n", 1, "unknown"),
        ("", 1, "unknown"),
        (CODEX_SIGNED_OUT, 2, "unknown"),
    ] {
        lab.answer("codex", &CODEX_STATUS, out, code);
        assert_eq!(
            status(&lab, "codex-acp", CODEX),
            state,
            "{out:?} exit {code}"
        );
        assert_eq!(
            read("codex-acp", code, out),
            state,
            "read_answer {out:?} {code}"
        );
    }
}

#[test]
fn kimi_answers_read_by_line() {
    let lab = Lab::new();
    if refused_here(&lab, "kimi") {
        return;
    }
    saved(&lab);
    lab.signed_in_file(KIMI);
    let listed = format!("Providers:\n  {KIMI_SIGNED_IN}");
    for (out, code, state) in [
        (KIMI_SIGNED_IN, 0, "signedIn"),
        (listed.as_str(), 0, "signedIn"),
        (KIMI_SIGNED_OUT, 0, "signedOut"),
        ("managed:other-fake  type=fake\n", 0, "unknown"),
        ("managed:kimi-code  type=other\n", 0, "unknown"),
        ("", 0, "unknown"),
        (KIMI_SIGNED_IN, 1, "unknown"),
        (KIMI_SIGNED_OUT, 1, "unknown"),
    ] {
        lab.answer("kimi", &KIMI_STATUS, out, code);
        assert_eq!(status(&lab, "kimi", KIMI), state, "{out:?} exit {code}");
        assert_eq!(read("kimi", code, out), state, "read_answer {out:?} {code}");
    }
}

#[test]
fn escapes_and_cr_are_cleaned() {
    let lab = Lab::new();
    if refused_here(&lab, "kimi") {
        return;
    }
    saved(&lab);
    lab.signed_in_file(KIMI);
    lab.signed_in_file(CODEX);
    let painted = [
        (
            "kimi",
            "\x1b[1m  managed:kimi-code  type=kimi\x1b[0m  models=1\r\n",
            0,
            "signedIn",
        ),
        (
            "kimi",
            "\x1b[2K\rNo providers \x1b[33mconfigured.\x1b[0m\r\n",
            0,
            "signedOut",
        ),
        ("kimi", "   No providers configured.\r", 0, "signedOut"),
        (
            "codex-acp",
            "\x1b[31mNot logged in\x1b[39m\r\n",
            1,
            "signedOut",
        ),
        (
            "codex-acp",
            "\r\n\x1b[0m\x1b[2mNot logged in\r\n",
            1,
            "signedOut",
        ),
    ];
    for (agent, out, code, state) in painted {
        assert_eq!(read(agent, code, out), state, "read_answer {agent} {out:?}");
        let (program, args, id) = match agent {
            "kimi" => ("kimi", KIMI_STATUS, KIMI),
            _ => ("codex", CODEX_STATUS, CODEX),
        };
        lab.answer(program, &args, out, code);
        assert_eq!(status(&lab, agent, id), state, "{agent} {out:?}");
    }
}

#[test]
fn a_slow_status_is_unknown() {
    let lab = Lab::new();
    if refused_here(&lab, "codex-acp") {
        return;
    }
    saved(&lab);
    lab.signed_in_file(CODEX);
    lab.hang("codex", &CODEX_STATUS);
    let started = Instant::now();
    let (tx, rx) = channel();
    let (program, folder) = (lab.program_for("codex-acp"), lab.folder(CODEX));
    let (consent, trash, owner_env) = (&lab.consent, &lab.trash, &lab.owner_env);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let deps = AgentAccountDeps {
                program: &program,
                folder: &folder,
                spec: spec_of("codex-acp"),
                owner_env,
                consent,
                trash,
                consented: true,
            };
            let _ = tx.send(state_of(&status_with(&deps)));
        });
        // No clock seam reaches this call, so the real 30 s pass.
        assert!(
            rx.recv_timeout(Duration::from_secs(25)).is_err(),
            "answered before its 30 s"
        );
        let state = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("the status run is given up after 30 s");
        assert!(
            started.elapsed() >= Duration::from_secs(29),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(state, "unknown");
    });
    let run = lab.wait_run("codex", &CODEX_STATUS);
    assert!(
        gone_within(run.pid, Duration::from_secs(10)),
        "the slow run was stopped"
    );
}

#[test]
fn an_unconsented_companion_never_runs() {
    let lab = Lab::new();
    if refused_here(&lab, "codex-acp") {
        return;
    }
    saved(&lab);
    lab.signed_in_file(CODEX);
    lab.signed_in_file(KIMI);
    for (agent, id) in [("codex-acp", CODEX), ("kimi", KIMI)] {
        let status = status_with(&lab.deps(agent, id, false));
        assert_eq!(
            state_of(&status),
            "notChecked",
            "{agent}: {}",
            text_of(&status)
        );
    }
    assert!(
        lab.runs().is_empty(),
        "nothing unconsented runs: {:?}",
        lab.runs()
    );
    assert!(
        lab.consent.asked().is_empty(),
        "a status asks nothing itself"
    );

    // A check the user pressed, and answered yes, gives the call a consented path.
    assert_eq!(status(&lab, "codex-acp", CODEX), "signedIn");
    let run = lab.wait_run("codex", &CODEX_STATUS);
    assert_eq!(
        run.program, "codex",
        "the companion beside the row's program"
    );
    assert!(lab.runs().iter().all(|r| r.program != "codex-acp"));
    assert_eq!(status(&lab, "kimi", KIMI), "signedIn");
}

#[test]
fn a_marked_folder_reads_unknown_without_a_run() {
    let lab = Lab::new();
    if refused_here(&lab, "kimi") {
        return;
    }
    saved(&lab);
    for (agent, id) in [("kimi", KIMI), ("codex-acp", CODEX)] {
        let folder = lab.folder(id);
        fs::write(folder.join(MARKER), "").unwrap();
        let status = status_with(&lab.deps(agent, id, true));
        assert_eq!(state_of(&status), "unknown", "{agent}: the marker alone");
        assert!(
            text_of(&status).contains(NOT_FINISHED),
            "{}",
            text_of(&status)
        );

        lab.signed_in_file(id);
        fs::write(folder.join("config.toml"), "[fake]\nleft = true\n").unwrap();
        let status = status_with(&lab.deps(agent, id, true));
        assert_eq!(state_of(&status), "unknown", "{agent}: left entries");
        assert!(
            text_of(&status).contains(NOT_FINISHED),
            "{}",
            text_of(&status)
        );
        assert!(folder.join(MARKER).exists(), "the marker stays");
    }
    assert!(lab.runs().is_empty(), "no status run: {:?}", lab.runs());
}
