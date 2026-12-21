use std::path::Path;

use crate::check::{Outcome, cmd, run};

fn docker(root: &Path, args: &[&str]) -> Result<(), String> {
    match run(&mut cmd(root, "docker", args)) {
        Outcome::Fail(msg) => Err(msg),
        _ => Ok(()),
    }
}

fn build_image(root: &Path, tag: &str, dockerfile: &str) -> Result<(), String> {
    let file = format!("xtask/docker/{dockerfile}");
    docker(root, &["build", "-t", tag, "-f", &file, "xtask/docker"])
}

fn mount(root: &Path) -> String {
    format!("{}:/work", root.display())
}

/// Runs the full gate in Linux; `target` and `node_modules` live in volumes so host builds and
/// host-native npm packages never mix with the container's.
pub fn linux(root: &Path) -> Result<(), String> {
    build_image(root, "simargl-linux", "linux.Dockerfile")?;
    docker(
        root,
        &[
            "run",
            "--rm",
            "-v",
            &mount(root),
            "-v",
            "simargl-linux-target:/work/target",
            "-v",
            "simargl-linux-node-modules:/work/node_modules",
            "-v",
            "simargl-linux-ui-node-modules:/work/app/ui/node_modules",
            "-v",
            "simargl-linux-cargo-registry:/usr/local/cargo/registry",
            "-v",
            "simargl-linux-advisory-db:/usr/local/cargo/advisory-dbs",
            "-w",
            "/work",
            "simargl-linux",
            "sh",
            "-c",
            "npm ci --no-audit --no-fund && cargo xtask check",
        ],
    )
}

/// Compiles and lints every target for `x86_64-pc-windows-gnu`; it does not run anything.
pub fn windows_check(root: &Path) -> Result<(), String> {
    build_image(root, "simargl-windows-check", "windows.Dockerfile")?;
    docker(
        root,
        &[
            "run",
            "--rm",
            "-v",
            &mount(root),
            "-v",
            "simargl-windows-target:/work/target",
            "-v",
            "simargl-windows-cargo-registry:/usr/local/cargo/registry",
            "-w",
            "/work",
            "simargl-windows-check",
            "cargo",
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--target",
            "x86_64-pc-windows-gnu",
            "--",
            "-D",
            "warnings",
        ],
    )
}
