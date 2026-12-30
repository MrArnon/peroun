use std::fs;
use std::path::{Path, PathBuf};

use crate::check::{Outcome, cmd, run};

const LINUX_IMAGE: &str = "peroun-linux";
const LINUX_TARGET_VOLUME: &str = "peroun-linux-target";
/// Past this the Linux gate's build volume is removed and the next build starts cold.
pub const LINUX_TARGET_VOLUME_MAX: u64 = 40_000_000_000;
const COLD_BUILD: &str = "The Linux build volume passed 40 GB; starting a cold build";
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
        (LINUX_TARGET_VOLUME, "/work/target"),
        ("peroun-linux-node-modules", "/work/node_modules"),
        ("peroun-linux-ui-node-modules", "/work/app/ui/node_modules"),
        ("peroun-linux-cargo-registry", "/cache/cargo/registry"),
        ("peroun-linux-advisory-db", "/cache/cargo/advisory-dbs"),
        ("peroun-linux-npm-cache", "/cache/npm"),
    ]
    .iter()
    .flat_map(|(name, at)| ["-v".to_string(), format!("{name}:{at}")])
    .collect()
}

/// The repository's shared git folder when `root` is a worktree outside it: the worktree's
/// `.git` file points there by absolute path, so the container needs it at the same path.
pub fn git_common_dir(root: &Path, reported: &str) -> Option<PathBuf> {
    let dir = Path::new(reported.trim());
    let dir = if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        root.join(dir)
    };
    let real = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
    let inside = fs::canonicalize(root).is_ok_and(|r| real.starts_with(r));
    (!inside && dir.to_str().is_some_and(|d| d.starts_with('/'))).then_some(dir)
}

fn host_git_common_dir(root: &Path) -> Option<PathBuf> {
    let out = cmd(root, "git", &["rev-parse", "--git-common-dir"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    git_common_dir(root, &String::from_utf8_lossy(&out.stdout))
}

/// Arguments for `docker run` of the Linux gate; `user` is `uid:gid` or none to run as root,
/// and `git_dir` is mounted read-only at its own path.
pub fn linux_run_args(root: &Path, user: Option<&str>, git_dir: Option<&Path>) -> Vec<String> {
    let mut args: Vec<String> = ["run", "--rm", "-v"].map(String::from).to_vec();
    args.push(mount(root));
    if let Some(dir) = git_dir {
        let dir = dir.display();
        args.extend(["-v".to_string(), format!("{dir}:{dir}:ro")]);
    }
    args.extend(linux_volumes());
    if let Some(user) = user {
        args.extend(["--user".to_string(), user.to_string()]);
    }
    for env in [
        "HOME=/tmp",
        "CARGO_HOME=/cache/cargo",
        "npm_config_cache=/cache/npm",
        // Two test builds and two coverage builds with full debug info fill the VM's disk, as in CI.
        "CARGO_PROFILE_DEV_DEBUG=line-tables-only",
        "CARGO_PROFILE_TEST_DEBUG=line-tables-only",
        // The real Trash and the cross-device rename run only in the container and on CI.
        "PEROUN_SYSTEM_TRASH_TESTS=1",
        "PEROUN_LINUX_GATE=1",
        // HOME is /tmp, so temporary roots go one folder deeper, where the agent-test rule allows them.
        "TMPDIR=/tmp/peroun-tmp",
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
            "mkdir -p /tmp/peroun-tmp && npm ci --no-audit --no-fund && cargo fetch --locked && cargo xtask check",
        ]
        .map(String::from),
    );
    args
}

/// The size `docker system df -v` gives the volume `name`, in bytes.
pub fn volume_size(df: &str, name: &str) -> Option<u64> {
    let mut in_volumes = false;
    for line in df.lines() {
        if line.trim_end().ends_with("space usage:") || line.starts_with("Build cache") {
            in_volumes = line.starts_with("Local Volumes");
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if in_volumes && words.first() == Some(&name) {
            return words.last().and_then(|size| bytes(size));
        }
    }
    None
}

// Docker's sizes: a decimal number and a unit of powers of 1,000.
fn bytes(size: &str) -> Option<u64> {
    let unit_at = size.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = size.split_at(unit_at);
    let scale: u64 = match unit {
        "B" => 1,
        "kB" | "KB" => 1_000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        "TB" => 1_000_000_000_000,
        _ => return None,
    };
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let mut value = whole.parse::<u64>().ok()?.checked_mul(scale)?;
    let mut place = scale;
    for digit in fraction.chars() {
        place /= 10;
        value = value.checked_add(u64::from(digit.to_digit(10)?) * place)?;
    }
    Some(value)
}

/// Removes the Linux build volume by its exact name once it passes the cap; answers the line to
/// show when it did. `docker` runs one docker command and answers what it printed.
pub fn cap_linux_volume(
    docker: &mut dyn FnMut(&[&str]) -> Result<String, String>,
) -> Result<Option<String>, String> {
    let df = docker(&["system", "df", "-v"])?;
    match volume_size(&df, LINUX_TARGET_VOLUME) {
        Some(size) if size > LINUX_TARGET_VOLUME_MAX => {
            docker(&["volume", "rm", LINUX_TARGET_VOLUME])?;
            Ok(Some(COLD_BUILD.to_string()))
        }
        _ => Ok(None),
    }
}

fn docker_output(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = cmd(root, "docker", args)
        .output()
        .map_err(|e| format!("could not start docker: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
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
    match cap_linux_volume(&mut |args| docker_output(root, args)) {
        Ok(Some(line)) => println!("{line}"),
        Ok(None) => {}
        Err(e) => println!("could not check the Linux build volume: {e}"),
    }
    let user = host_user(root)?;
    if let Some(user) = &user {
        own_volumes(root, user)?;
    }
    let git_dir = host_git_common_dir(root);
    let args = linux_run_args(root, user.as_deref(), git_dir.as_deref());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    docker(root, &args)
}

/// Compiles and lints every target for `x86_64-pc-windows-gnu`; it does not run anything.
pub fn windows_check(root: &Path) -> Result<(), String> {
    build_image(root, "peroun-windows-check", "windows.Dockerfile")?;
    let target = format!("CARGO_TARGET_DIR={}", windows_target(root));
    docker(
        root,
        &[
            "run",
            "--rm",
            "-v",
            &mount(root),
            "-v",
            "peroun-windows-target:/work/target",
            "-e",
            &target,
            "-v",
            "peroun-windows-cargo-registry:/usr/local/cargo/registry",
            "-w",
            "/work",
            "peroun-windows-check",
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

// Every checkout mounts at /work, and cargo trusts file times, so one checkout's build would
// pass for another's sources; each checkout builds in its own folder of the shared volume.
fn windows_target(root: &Path) -> String {
    let path = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let hash = path
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("/work/target/{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkouts_build_in_their_own_windows_target() {
        let (a, b) = (Path::new("/fake/peroun-a"), Path::new("/fake/peroun-b"));
        assert_eq!(windows_target(a), windows_target(a));
        assert_ne!(windows_target(a), windows_target(b));
        assert!(windows_target(a).starts_with("/work/target/"));
    }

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

    // The reader's tree test runs `cargo metadata --offline`, which needs every target's crates.
    #[test]
    fn linux_gate_fetches_every_target_first() {
        let joined = linux_run_args(Path::new("/repo"), None, None).join(" ");
        assert!(
            joined.contains("cargo fetch --locked && cargo xtask check"),
            "{joined}"
        );
    }

    #[test]
    fn linux_gate_keeps_temporary_roots_below_its_home() {
        let joined = linux_run_args(Path::new("/repo"), None, None).join(" ");
        assert!(joined.contains("-e HOME=/tmp"), "{joined}");
        assert!(joined.contains("-e TMPDIR=/tmp/peroun-tmp"), "{joined}");
        assert!(joined.contains("mkdir -p /tmp/peroun-tmp && "), "{joined}");
    }

    #[test]
    fn linux_gate_keeps_line_tables_only() {
        let joined = linux_run_args(Path::new("/repo"), None, None).join(" ");
        assert!(
            joined.contains("-e CARGO_PROFILE_DEV_DEBUG=line-tables-only"),
            "{joined}"
        );
        assert!(
            joined.contains("-e CARGO_PROFILE_TEST_DEBUG=line-tables-only"),
            "{joined}"
        );
    }

    #[test]
    fn runs_as_the_given_user_with_writable_caches() {
        let args = linux_run_args(Path::new("/repo"), Some("501:20"), None);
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
        assert!(!linux_run_args(Path::new("/repo"), None, None).contains(&"--user".to_string()));
        assert!(!joined.contains(":ro"), "{joined}");
    }

    #[cfg(unix)]
    #[test]
    fn a_worktree_mounts_the_shared_git_folder_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let (main, tree) = (dir.path().join("main"), dir.path().join("tree"));
        fs::create_dir_all(main.join(".git")).unwrap();
        fs::create_dir_all(&tree).unwrap();
        let common = main.join(".git");
        let found = git_common_dir(&tree, &format!("{}\n", common.display())).unwrap();
        assert_eq!(found, common);
        assert_eq!(git_common_dir(&main, ".git\n"), None);
        assert_eq!(git_common_dir(&main, &common.display().to_string()), None);

        let args = linux_run_args(&tree, None, Some(&found)).join(" ");
        let shared = common.display();
        assert!(args.contains(&format!("-v {shared}:{shared}:ro")), "{args}");
        assert!(
            args.contains(&format!("{}:/work", tree.display())),
            "{args}"
        );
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
