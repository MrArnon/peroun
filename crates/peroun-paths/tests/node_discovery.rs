use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use peroun_paths::node::{discover, node_dirs};
use peroun_paths::{Env, Os};

fn env_with(os: Os, home: &Path, vars: &[(&str, &Path)], path: Vec<PathBuf>) -> Env {
    Env {
        os,
        home: home.to_path_buf(),
        vars: vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.to_string_lossy().into_owned()))
            .collect::<HashMap<_, _>>(),
        path,
    }
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"#!/bin/sh\necho v22.12.0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn home_in(tmp: &Path) -> PathBuf {
    let home = tmp.join("home");
    fs::create_dir_all(&home).unwrap();
    home
}

// Windows' folders all come from variables or the home, so a fixture home sees no real Node.
fn windows_env(home: &Path, vars: &[(&str, &Path)]) -> Env {
    let mut all: Vec<(&str, &Path)> = vec![("USERPROFILE", home)];
    all.extend_from_slice(vars);
    env_with(Os::Windows, home, &all, Vec::new())
}

// One process-wide current folder holding a `node`, a `node.exe` and `rel/` trees, so a relative
// entry that is wrongly followed finds something.
fn relative_fixture() -> &'static Path {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        for rel in [
            "node",
            "node.exe",
            "rel/bin/node",
            "rel/bin/node.exe",
            "rel/apps/nodejs-lts/current/node.exe",
        ] {
            touch(&dir.path().join(rel));
        }
        std::env::set_current_dir(dir.path()).unwrap();
        dir
    })
    .path()
}

fn not_from(found: Option<PathBuf>, fixture: &Path) {
    if let Some(p) = found {
        assert!(p.is_absolute(), "a relative result: {}", p.display());
        let real = fs::canonicalize(&p).unwrap_or(p.clone());
        let fixture = fs::canonicalize(fixture).unwrap();
        assert!(
            !real.starts_with(&fixture),
            "found through a relative entry: {}",
            p.display()
        );
    }
}

#[test]
fn node_on_path_first() {
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    touch(&home.join(".volta/bin/node"));
    touch(&home.join(".nvm/versions/node/v24.1.0/bin/node"));
    let empty = tmp.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let on_path = tmp.path().join("bin/node");
    touch(&on_path);
    for os in [Os::Linux, Os::Macos] {
        let env = env_with(os, &home, &[], vec![empty.clone(), tmp.path().join("bin")]);
        assert_eq!(discover(&env), Some(on_path.clone()));
    }
}

#[test]
fn nvm_newest_version_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let bin = |v: &str| home.join(".nvm/versions/node").join(v).join("bin/node");
    for v in ["v20.1.0", "v22.12.0", "v9.0.0"] {
        touch(&bin(v));
    }
    let env = env_with(Os::Linux, &home, &[], Vec::new());
    assert_eq!(discover(&env), Some(bin("v22.12.0")));
}

#[test]
fn nvm_dir_and_xdg_config_are_read() {
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let custom = tmp.path().join("custom-nvm");
    let node = custom.join("versions/node/v22.12.0/bin/node");
    touch(&node);
    let env = env_with(
        Os::Linux,
        &home,
        &[("NVM_DIR", custom.as_path())],
        Vec::new(),
    );
    assert_eq!(discover(&env), Some(node));

    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let config = tmp.path().join("config");
    let node = config.join("nvm/versions/node/v22.12.0/bin/node");
    touch(&node);
    let env = env_with(
        Os::Macos,
        &home,
        &[("XDG_CONFIG_HOME", config.as_path())],
        Vec::new(),
    );
    assert_eq!(discover(&env), Some(node));
}

// (os, variable set to `<tmp>/var`, where the node sits: under the home, or under the variable)
fn managers() -> Vec<(Os, Option<&'static str>, &'static str)> {
    vec![
        (Os::Linux, None, "~/.volta/bin/node"),
        (Os::Macos, Some("VOLTA_HOME"), "$/bin/node"),
        (Os::Linux, None, "~/.asdf/shims/node"),
        (Os::Linux, Some("ASDF_DATA_DIR"), "$/shims/node"),
        (Os::Macos, None, "~/.nodenv/shims/node"),
        (Os::Linux, Some("NODENV_ROOT"), "$/shims/node"),
        (Os::Linux, Some("FNM_DIR"), "$/aliases/default/bin/node"),
        (
            Os::Linux,
            Some("XDG_DATA_HOME"),
            "$/fnm/aliases/default/bin/node",
        ),
        (
            Os::Linux,
            None,
            "~/.local/share/fnm/aliases/default/bin/node",
        ),
        (
            Os::Macos,
            None,
            "~/Library/Application Support/fnm/aliases/default/bin/node",
        ),
        (Os::Linux, None, "~/.fnm/aliases/default/bin/node"),
        (Os::Linux, Some("N_PREFIX"), "$/bin/node"),
        (Os::Macos, None, "~/n/bin/node"),
    ]
}

#[test]
fn each_manager_folder_is_looked_in() {
    for (os, var, at) in managers() {
        let tmp = tempfile::tempdir().unwrap();
        let home = home_in(tmp.path());
        let base = tmp.path().join("var");
        let node = match at.split_once('/') {
            Some(("~", rest)) => home.join(rest),
            Some(("$", rest)) => base.join(rest),
            _ => unreachable!(),
        };
        touch(&node);
        let vars: Vec<(&str, &Path)> = var.iter().map(|v| (*v, base.as_path())).collect();
        let env = env_with(os, &home, &vars, Vec::new());
        assert_eq!(discover(&env), Some(node), "{var:?} {at}");
    }
}

#[test]
fn mise_is_read_behind_its_shims() {
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let mise = home.join(".local/share/mise");
    let shim = mise.join("shims/node");
    touch(&shim);
    let env = env_with(Os::Linux, &home, &[], Vec::new());
    assert_ne!(discover(&env), Some(shim.clone()), "the shim was used");

    let installed = mise.join("installs/node/22.12.0/bin/node");
    touch(&installed);
    touch(&mise.join("installs/node/20.11.1/bin/node"));
    assert_eq!(discover(&env), Some(installed));
    assert!(
        !node_dirs(&env)
            .iter()
            .any(|d| d.starts_with(mise.join("shims"))),
        "{:?}",
        node_dirs(&env)
    );

    let data = tmp.path().join("mise-data");
    let installed = data.join("installs/node/22.12.0/bin/node");
    touch(&installed);
    touch(&data.join("shims/node"));
    let env = env_with(
        Os::Macos,
        &home,
        &[("MISE_DATA_DIR", data.as_path())],
        Vec::new(),
    );
    assert_eq!(discover(&env), Some(installed));
}

fn position(dirs: &[PathBuf], dir: &str) -> usize {
    dirs.iter()
        .position(|d| d == Path::new(dir))
        .unwrap_or_else(|| panic!("{dir} is not looked in: {dirs:?}"))
}

#[test]
fn linux_usr_local_bin() {
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let linux = node_dirs(&env_with(Os::Linux, &home, &[], Vec::new()));
    let local = position(&linux, "/usr/local/bin");
    assert!(local < position(&linux, "/usr/bin"), "{linux:?}");
    assert!(local < position(&linux, "/snap/bin"), "{linux:?}");
    assert!(local > position(&linux, &home.join("n/bin").to_string_lossy()));

    let mac = node_dirs(&env_with(Os::Macos, &home, &[], Vec::new()));
    assert!(position(&mac, "/opt/homebrew/bin") < position(&mac, "/usr/local/bin"));
}

#[test]
fn windows_folders_are_looked_in() {
    let cases: [(&str, &str); 5] = [
        ("ProgramFiles", "$/nodejs/node.exe"),
        ("NVM_SYMLINK", "$/node.exe"),
        ("LOCALAPPDATA", "$/Volta/bin/node.exe"),
        ("SCOOP", "$/apps/nodejs-lts/current/node.exe"),
        ("", "~/scoop/apps/nodejs-lts/current/node.exe"),
    ];
    for (var, at) in cases {
        let tmp = tempfile::tempdir().unwrap();
        let home = home_in(tmp.path());
        let base = tmp.path().join("var");
        let node = match at.split_once('/') {
            Some(("~", rest)) => home.join(rest),
            Some(("$", rest)) => base.join(rest),
            _ => unreachable!(),
        };
        touch(&node);
        let mut vars: Vec<(&str, &Path)> = Vec::new();
        if !var.is_empty() {
            vars.push((var, base.as_path()));
        }
        if var == "ProgramFiles" {
            vars.push(("PROGRAMFILES", base.as_path()));
        }
        assert_eq!(discover(&windows_env(&home, &vars)), Some(node), "{var}");
    }

    for under_var in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let home = home_in(tmp.path());
        let scoop = tmp.path().join("scoop-root");
        let root = if under_var {
            scoop.clone()
        } else {
            home.join("scoop")
        };
        touch(&root.join("shims/node.exe"));
        let vars: Vec<(&str, &Path)> = if under_var {
            vec![("SCOOP", scoop.as_path())]
        } else {
            Vec::new()
        };
        let env = windows_env(&home, &vars);
        assert_eq!(discover(&env), None, "Scoop's shims were looked in");
        assert!(
            !node_dirs(&env)
                .iter()
                .any(|d| d.starts_with(root.join("shims"))),
            "{:?}",
            node_dirs(&env)
        );
    }
}

#[test]
fn a_relative_path_entry_is_skipped() {
    let cwd = relative_fixture();
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let relative = vec![PathBuf::from("."), PathBuf::new(), PathBuf::from("rel/bin")];
    for os in [Os::Linux, Os::Macos] {
        not_from(discover(&env_with(os, &home, &[], relative.clone())), cwd);
    }
    let mut env = windows_env(&home, &[]);
    env.path = relative.clone();
    assert_eq!(discover(&env), None);

    let absolute = tmp.path().join("bin");
    let mut entries = relative;
    entries.push(absolute.clone());
    touch(&absolute.join("node"));
    touch(&absolute.join("node.exe"));
    let env = env_with(Os::Linux, &home, &[], entries.clone());
    assert_eq!(discover(&env), Some(absolute.join("node")));
    let mut env = windows_env(&home, &[]);
    env.path = entries;
    assert_eq!(discover(&env), Some(absolute.join("node.exe")));
}

#[test]
fn a_relative_variable_is_skipped() {
    let cwd = relative_fixture();
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let rel = Path::new("rel");
    let env = env_with(Os::Linux, &home, &[("N_PREFIX", rel)], Vec::new());
    not_from(discover(&env), cwd);
    assert!(
        node_dirs(&env).iter().all(|d| d.is_absolute()),
        "{:?}",
        node_dirs(&env)
    );
    let default = home.join("n/bin/node");
    touch(&default);
    assert_eq!(discover(&env), Some(default));

    let vars = [("SCOOP", rel), ("NVM_SYMLINK", Path::new("rel/bin"))];
    let env = windows_env(&home, &vars);
    assert_eq!(discover(&env), None);
    assert!(node_dirs(&env).iter().all(|d| d.is_absolute()));
    let default = home.join("scoop/apps/nodejs-lts/current/node.exe");
    touch(&default);
    assert_eq!(discover(&env), Some(default));
}

#[test]
fn nothing_found_lists_the_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let home = home_in(tmp.path());
    let pf = tmp.path().join("pf");
    let local = tmp.path().join("local");
    let roaming = tmp.path().join("roaming");
    let env = windows_env(
        &home,
        &[
            ("ProgramFiles", pf.as_path()),
            ("PROGRAMFILES", pf.as_path()),
            ("LOCALAPPDATA", local.as_path()),
            ("APPDATA", roaming.as_path()),
        ],
    );
    assert_eq!(discover(&env), None);
    let listed = node_dirs(&env);
    for dir in [
        pf.join("nodejs"),
        local.join("Volta/bin"),
        pf.join("Volta"),
        home.join("scoop/apps/nodejs-lts/current"),
        home.join("scoop/apps/nodejs/current"),
        roaming.join("fnm/aliases/default"),
    ] {
        assert!(
            listed.contains(&dir),
            "{} not listed: {listed:?}",
            dir.display()
        );
    }

    let linux = node_dirs(&env_with(Os::Linux, &home, &[], Vec::new()));
    for dir in [
        home.join(".volta/bin"),
        home.join(".asdf/shims"),
        home.join(".nodenv/shims"),
        home.join(".local/share/fnm/aliases/default/bin"),
        home.join(".fnm/aliases/default/bin"),
        home.join("n/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/snap/bin"),
    ] {
        assert!(
            linux.contains(&dir),
            "{} not listed: {linux:?}",
            dir.display()
        );
    }
}
