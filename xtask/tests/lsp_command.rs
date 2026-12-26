use std::process::{Command, Output};

fn xtask(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("xtask runs")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn lsp_is_a_subcommand() {
    let usage = text(&xtask(&["fake-no-such-command"]));
    assert!(
        usage
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .any(|word| word == "lsp"),
        "the usage text lists lsp:\n{usage}"
    );

    let out = xtask(&["lsp"]);
    let shown = text(&out);
    assert!(!out.status.success(), "{shown}");
    // With no group named, the command lists the language groups instead of the usage.
    assert!(
        shown.to_lowercase().contains("python"),
        "a message, not the usage:\n{shown}"
    );
    assert_ne!(shown, usage, "lsp answered with the usage");
}
