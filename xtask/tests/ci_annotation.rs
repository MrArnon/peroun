#![cfg(unix)]

use std::path::Path;
use std::process::Command;

fn annotation_line() -> String {
    let ci = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/ci.yml");
    let text = std::fs::read_to_string(ci).unwrap();
    text.lines()
        .find(|l| l.contains("::error title=Quality gate::"))
        .expect("no annotation step")
        .trim()
        .to_string()
}

#[test]
fn annotation_strips_colour_and_escapes_carriage_returns() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("gate.log");
    std::fs::write(
        &log,
        "\x1b[1m\x1b[32m==>\x1b[0m tests\r\nnoise\r\n\x1b[31merror:\x1b[0m bad\rworse\r\n",
    )
    .unwrap();
    let line = annotation_line().replace("\"${RUNNER_TEMP}/gate.log\"", "\"$GATE_LOG\"");
    let out = Command::new("bash")
        .args(["-o", "pipefail", "-c", &line])
        .env("GATE_LOG", &log)
        .output()
        .unwrap();
    let shown = String::from_utf8(out.stdout).unwrap();
    assert!(
        shown.starts_with("::error title=Quality gate::==> tests%0A"),
        "{shown:?}"
    );
    assert!(shown.contains("error: bad%0Dworse%0A"), "{shown:?}");
    assert!(
        !shown.contains('\x1b') && !shown.contains('\r'),
        "{shown:?}"
    );
    assert!(!shown.contains("noise"), "{shown:?}");
}
