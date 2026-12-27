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
    assert!(
        host.contains("0x0800_0000") || host.contains("CREATE_NO_WINDOW"),
        "src/agent/host.rs does not start the sidecar without a window"
    );
}
