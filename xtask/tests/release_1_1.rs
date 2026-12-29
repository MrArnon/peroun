use std::fs;
use std::path::{Path, PathBuf};

use xtask::check::test_home_env;
use xtask::docker::{LINUX_TARGET_VOLUME_MAX, cap_linux_volume, volume_size};

const VOLUME: &str = "peroun-linux-target";
const SWITCH: &str = "PEROUN_SYSTEM_TRASH_TESTS";
const COLD: &str = "The Linux build volume passed 40 GB; starting a cold build";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn repo(rel: &str) -> String {
    let path = root().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn df(rows: &[(&str, &str)]) -> String {
    let mut out = String::from(
        "Images space usage:\n\nREPOSITORY   TAG   IMAGE ID   CREATED   SIZE   SHARED SIZE   \
         UNIQUE SIZE   CONTAINERS\nfake-image   1     0123456789ab   2 days ago   90GB   0B   \
         90GB   1\n\nLocal Volumes space usage:\n\nVOLUME NAME   LINKS   SIZE\n",
    );
    for (name, size) in rows {
        out.push_str(&format!("{name}   1   {size}\n"));
    }
    out.push_str("\nBuild cache usage: 0B\n");
    out
}

// Runs the cap over a faked `docker`, answering `system df -v` with `rows`.
fn capped(rows: &[(&str, &str)]) -> (Result<Option<String>, String>, Vec<Vec<String>>) {
    let mut calls: Vec<Vec<String>> = Vec::new();
    let listing = df(rows);
    let answer = cap_linux_volume(&mut |args: &[&str]| {
        calls.push(args.iter().map(|a| a.to_string()).collect());
        if args.starts_with(&["system", "df"]) {
            Ok(listing.clone())
        } else {
            Ok(String::new())
        }
    });
    (answer, calls)
}

fn removed(calls: &[Vec<String>]) -> bool {
    calls
        .iter()
        .any(|c| c.iter().any(|a| a == "rm") && c.iter().any(|a| a == VOLUME))
}

#[test]
fn linux_volume_is_capped() {
    assert_eq!(LINUX_TARGET_VOLUME_MAX, 40_000_000_000);
    assert_eq!(
        volume_size(&df(&[(VOLUME, "40GB")]), VOLUME),
        Some(40_000_000_000)
    );
    assert_eq!(volume_size(&df(&[(VOLUME, "1.5kB")]), VOLUME), Some(1_500));
    assert_eq!(
        volume_size(&df(&[(VOLUME, "39.25MB")]), VOLUME),
        Some(39_250_000)
    );
    assert_eq!(
        volume_size(&df(&[("other-fake-volume", "90GB")]), VOLUME),
        None
    );

    for kept in ["40GB", "39.99GB", "512MB", "0B"] {
        let (answer, calls) = capped(&[("other-fake-volume", "90GB"), (VOLUME, kept)]);
        assert_eq!(answer, Ok(None), "{kept}");
        assert!(!removed(&calls), "{kept}: {calls:?}");
        assert!(
            calls.iter().any(|c| c == &["system", "df", "-v"]),
            "read with docker system df -v: {calls:?}"
        );
    }
    for over in ["40000000001B", "40.01GB", "1.2TB"] {
        let (answer, calls) = capped(&[(VOLUME, over)]);
        assert_eq!(answer, Ok(Some(COLD.to_string())), "{over}");
        let rm: Vec<&Vec<String>> = calls
            .iter()
            .filter(|c| c.iter().any(|a| a == "rm"))
            .collect();
        assert_eq!(rm.len(), 1, "{over}: {calls:?}");
        assert_eq!(rm[0].first().map(String::as_str), Some("volume"));
        assert_eq!(
            rm[0].last().map(String::as_str),
            Some(VOLUME),
            "by its exact name"
        );
    }
    let (answer, calls) = capped(&[("other-fake-volume", "90GB")]);
    assert_eq!(answer, Ok(None), "no volume yet");
    assert!(!removed(&calls));
    for (_, calls) in [capped(&[(VOLUME, "41GB")]), capped(&[(VOLUME, "1GB")])] {
        assert!(
            calls.iter().flatten().all(|a| a != "prune"),
            "never a prune: {calls:?}"
        );
    }
}

#[test]
fn system_trash_switch_is_set_where_it_runs() {
    let docker = repo("xtask/src/docker.rs");
    for needle in [format!("{SWITCH}=1"), "PEROUN_LINUX_GATE=1".to_string()] {
        assert!(
            docker.contains(&needle),
            "the container's environment holds {needle}"
        );
    }

    let ci = repo(".github/workflows/ci.yml");
    let gate = ci
        .find("- name: Quality gate")
        .expect("ci.yml has the quality gate step");
    let step_end = ci[gate + 1..]
        .find("\n      - name:")
        .map_or(ci.len(), |i| gate + 1 + i);
    let step = &ci[gate..step_end];
    let job_start = ci[..gate]
        .rfind("\n  check:")
        .or_else(|| ci[..gate].rfind("runs-on:"));
    let job_env = job_start.map_or("", |at| &ci[at..gate]);
    let set = |text: &str| {
        text.lines().any(|l| {
            let l = l.trim();
            l == format!("{SWITCH}: \"1\"")
                || l == format!("{SWITCH}: '1'")
                || l == format!("{SWITCH}: 1")
        })
    };
    assert!(
        set(step) || set(job_env),
        "the hosted gate's step sets {SWITCH}: {step}"
    );
    assert!(
        !step.contains("if: runner.os") && !step.contains("if: matrix"),
        "on every hosted runner: {step}"
    );

    let check = repo("xtask/src/check.rs");
    assert!(!check.contains(SWITCH), "the desk gate never sets it");
    let vars = test_home_env(&root(), 1);
    assert!(vars.iter().all(|(name, _)| *name != SWITCH), "{vars:?}");
}

#[test]
fn the_agent_tests_check_runs_after_the_references() {
    let check = repo("xtask/src/check.rs");
    let refs = check
        .find("references::")
        .expect("the gate runs the references check");
    let agents = check
        .find("agent_tests::check(")
        .expect("the gate runs the agent tests' check");
    assert!(agents > refs, "after the references check");
    assert_eq!(xtask::agent_tests::check(&root()), Ok(()));
}
