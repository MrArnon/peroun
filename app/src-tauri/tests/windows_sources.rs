use std::fs;
use std::path::Path;

fn source(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

#[test]
fn start_times_start_no_powershell() {
    for file in ["src/agent/acp.rs", "src/guard.rs"] {
        assert!(
            !source(file).to_lowercase().contains("powershell"),
            "{file} still names powershell"
        );
    }
}

#[test]
fn the_sidecar_starts_without_a_window() {
    let host = source("src/agent/host.rs");
    let start = host
        .find("fn spawn_sidecar")
        .expect("src/agent/host.rs has no spawn_sidecar");
    let end = start
        + host[start..]
            .find(".spawn()")
            .expect("spawn_sidecar does not spawn");
    let body: String = host[start..end]
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect();
    assert!(
        body.contains("creation_flags(0x0800_0000)")
            || body.contains("creation_flags(CREATE_NO_WINDOW)"),
        "spawn_sidecar does not start the sidecar without a window"
    );
}
