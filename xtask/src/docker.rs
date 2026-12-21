use std::fs;
use std::path::Path;

use crate::check::{Outcome, cmd, run};

const LINUX_IMAGE: &str = "simargl-linux";
const CACHE_DIRS: &[&str] = &[
    "/work/target",
    "/work/node_modules",
    "/work/app/ui/node_modules",
    "/cache/cargo/registry",
    "/cache/cargo/advisory-dbs",
    "/cache/npm",
];

fn docker(root: &Path, args: &[&str]) -> Result<(), String> {
    match run(&mut cmd(root, "docker", args)) {
        Outcome::Fail(msg) => Err(msg),
        _ => Ok(()),
    }
}

/// The `channel` of `rust-toolchain.toml`, so containers build with the same compiler.
pub fn toolchain_channel(toolchain_toml: &str) -> Option<String> {
    toolchain_toml.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "channel").then(|| value.trim().trim_matches('"').to_string())
    })
}

fn build_image(root: &Path, tag: &str, dockerfile: &str) -> Result<(), String> {
    let toml_path = root.join("rust-toolchain.toml");
    let toml =
        fs::read_to_string(&toml_path).map_err(|e| format!("{}: {e}", toml_path.display()))?;
    let channel = toolchain_channel(&toml)
        .ok_or_else(|| format!("{}: no toolchain channel", toml_path.display()))?;
    let file = format!("xtask/docker/{dockerfile}");
    let arg = format!("RUST_TOOLCHAIN={channel}");
    docker(
        root,
        &[
            "build",
            "--build-arg",
            &arg,
            "-t",
            tag,
            "-f",
            &file,
            "xtask/docker",
        ],
    )
}

fn mount(root: &Path) -> String {
    format!("{}:/work", root.display())
}

/// The owner of the checkout, so files the container writes into it belong to that user.
#[cfg(unix)]
fn host_user(root: &Path) -> Result<Option<String>, String> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(root).map_err(|e| format!("{}: {e}", root.display()))?;
    Ok(Some(format!("{}:{}", meta.uid(), meta.gid())))
}

// Docker Desktop on Windows maps bind-mount ownership itself.
#[cfg(not(unix))]
fn host_user(_root: &Path) -> Result<Option<String>, String> {
    Ok(None)
}

fn linux_volumes() -> Vec<String> {
    [
        ("simargl-linux-target", "/work/target"),
        ("simargl-linux-node-modules", "/work/node_modules"),
        ("simargl-linux-ui-node-modules", "/work/app/ui/node_modules"),
        ("simargl-linux-cargo-registry", "/cache/cargo/registry"),
        ("simargl-linux-advisory-db", "/cache/cargo/advisory-dbs"),
        ("simargl-linux-npm-cache", "/cache/npm"),
    ]
    .iter()
    .flat_map(|(name, at)| ["-v".to_string(), format!("{name}:{at}")])
    .collect()
}

/// Arguments for `docker run` of the Linux gate; `user` is `uid:gid` or none to run as root.
pub fn linux_run_args(root: &Path, user: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = ["run", "--rm", "-v"].map(String::from).to_vec();
    args.push(mount(root));
    args.extend(linux_volumes());
    if let Some(user) = user {
        args.extend(["--user".to_string(), user.to_string()]);
    }
    for env in [
        "HOME=/tmp",
        "CARGO_HOME=/cache/cargo",
        "npm_config_cache=/cache/npm",
    ] {
        args.extend(["-e".to_string(), env.to_string()]);
    }
    args.extend(
        [
            "-w",
            "/work",
            LINUX_IMAGE,
            "sh",
            "-c",
            "npm ci --no-audit --no-fund && cargo xtask check",
        ]
        .map(String::from),
    );
    args
}

/// Hands the cache volumes, which earlier runs may have filled as root, to `user`.
fn own_volumes(root: &Path, user: &str) -> Result<(), String> {
    let uid = user.split(':').next().unwrap_or(user);
    let dirs = CACHE_DIRS.join(" ");
    let script = format!("find {dirs} ! -user {uid} -exec chown -h {user} {{}} +");
    let mut args: Vec<String> = ["run", "--rm", "--user", "0:0"].map(String::from).to_vec();
    args.extend(linux_volumes());
    args.extend([LINUX_IMAGE, "sh", "-c", &script].map(String::from));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    docker(root, &args)
}

/// Runs the full gate in Linux; `target` and `node_modules` live in volumes so host builds and
/// host-native npm packages never mix with the container's.
pub fn linux(root: &Path) -> Result<(), String> {
    build_image(root, LINUX_IMAGE, "linux.Dockerfile")?;
    let user = host_user(root)?;
    if let Some(user) = &user {
        own_volumes(root, user)?;
    }
    let args = linux_run_args(root, user.as_deref());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    docker(root, &args)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_pinned_channel() {
        let toml = "[toolchain]\nchannel = \"1.100.1\"\ncomponents = [\"clippy\"]\n";
        assert_eq!(toolchain_channel(toml).as_deref(), Some("1.100.1"));
        assert_eq!(toolchain_channel("[toolchain]\n"), None);
    }

    #[test]
    fn the_repository_pins_an_exact_version() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let toml = fs::read_to_string(root.join("rust-toolchain.toml")).unwrap();
        let channel = toolchain_channel(&toml).unwrap();
        assert_eq!(channel.split('.').count(), 3, "{channel}");
        assert!(channel.split('.').all(|p| p.parse::<u32>().is_ok()));
    }

    #[test]
    fn runs_as_the_given_user_with_writable_caches() {
        let args = linux_run_args(Path::new("/repo"), Some("501:20"));
        let joined = args.join(" ");
        assert!(joined.contains("--user 501:20"), "{joined}");
        assert!(joined.contains("-e CARGO_HOME=/cache/cargo"), "{joined}");
        assert!(
            joined.contains("-e npm_config_cache=/cache/npm"),
            "{joined}"
        );
        assert!(joined.contains("-e HOME=/tmp"), "{joined}");
        assert!(joined.contains("/repo:/work"), "{joined}");
        for dir in CACHE_DIRS {
            assert!(joined.contains(&format!(":{dir}")), "{dir}");
        }
        assert!(!linux_run_args(Path::new("/repo"), None).contains(&"--user".to_string()));
    }

    #[cfg(unix)]
    #[test]
    fn host_user_is_the_owner_of_the_checkout() {
        let dir = tempfile::tempdir().unwrap();
        let user = host_user(dir.path()).unwrap().unwrap();
        let (uid, gid) = user.split_once(':').unwrap();
        assert!(uid.parse::<u32>().is_ok() && gid.parse::<u32>().is_ok());
    }
}
