//! Finding Node.js and grading its version.

use std::path::{Path, PathBuf};

use crate::{Env, Os, is_candidate};

/// The oldest major the sidecar runs on.
pub const NODE_MIN_MAJOR: u32 = 22;

/// `(major, minor, patch)`.
pub type NodeVersion = (u32, u32, u32);

/// `(year, month, day)`.
pub type Day = (i32, u32, u32);

const ENDING_SOON_DAYS: i64 = 183;

// From the project's release schedule page (the Node.js Release Working Group's schedule).
const END_OF_LIFE: [(u32, Day); 9] = [
    (18, (2025, 4, 30)),
    (19, (2023, 6, 1)),
    (20, (2026, 4, 30)),
    (21, (2024, 6, 1)),
    (22, (2027, 4, 30)),
    (23, (2025, 6, 1)),
    (24, (2028, 4, 30)),
    (25, (2026, 6, 1)),
    (26, (2029, 4, 30)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    Ok,
    Missing,
    TooOld,
    PastEndOfLife,
    EndingSoon,
    Unreadable,
}

impl NodeState {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeState::Ok => "ok",
            NodeState::Missing => "missing",
            NodeState::TooOld => "tooOld",
            NodeState::PastEndOfLife => "pastEndOfLife",
            NodeState::EndingSoon => "endingSoon",
            NodeState::Unreadable => "unreadable",
        }
    }
}

fn program(os: Os) -> &'static str {
    if os == Os::Windows {
        "node.exe"
    } else {
        "node"
    }
}

// A variable's folder, only when it is set and absolute.
fn var(env: &Env, name: &str) -> Option<PathBuf> {
    let key = if env.os == Os::Windows {
        name.to_ascii_uppercase()
    } else {
        name.to_string()
    };
    let value = env.vars.get(&key).filter(|v| !v.is_empty())?;
    Some(PathBuf::from(value)).filter(|p| absolute(env.os, p))
}

// Absolute on the system the folders are for, which a test may name on another one.
fn absolute(os: Os, path: &Path) -> bool {
    if os == Os::Windows {
        path.is_absolute()
    } else {
        path.has_root()
    }
}

fn home(env: &Env) -> Option<PathBuf> {
    let home = if env.os == Os::Windows {
        var(env, "USERPROFILE").unwrap_or_else(|| env.home.clone())
    } else {
        env.home.clone()
    };
    Some(home).filter(|h| absolute(env.os, h))
}

fn under(base: Option<PathBuf>, rel: &[&str]) -> Option<PathBuf> {
    base.map(|b| rel.iter().fold(b, |p, part| p.join(part)))
}

// The highest version's folder under `root` (then `sub` in it) that holds the program.
fn newest(root: Option<PathBuf>, sub: &[&str], os: Os) -> Option<PathBuf> {
    std::fs::read_dir(root?)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let version = parse_version(e.file_name().to_str()?)?;
            let dir = sub.iter().fold(e.path(), |p, part| p.join(part));
            is_candidate(&dir.join(program(os)), os).then_some((version, dir))
        })
        .max_by_key(|(v, _)| *v)
        .map(|(_, dir)| dir)
}

// Each manager's variable first, then its documented default.
fn unix_dirs(env: &Env) -> Vec<Option<PathBuf>> {
    let os = env.os;
    let h = |rel: &[&str]| under(home(env), rel);
    let v = |name: &str, rel: &[&str]| under(var(env, name), rel);
    let fnm: &[&str] = if os == Os::Macos {
        &["Library", "Application Support", "fnm"]
    } else {
        &[".local", "share", "fnm"]
    };
    let mut dirs = vec![
        v("VOLTA_HOME", &["bin"]),
        h(&[".volta", "bin"]),
        newest(v("NVM_DIR", &["versions", "node"]), &["bin"], os),
        newest(
            v("XDG_CONFIG_HOME", &["nvm", "versions", "node"]),
            &["bin"],
            os,
        ),
        newest(h(&[".nvm", "versions", "node"]), &["bin"], os),
        newest(v("MISE_DATA_DIR", &["installs", "node"]), &["bin"], os),
        newest(
            v("XDG_DATA_HOME", &["mise", "installs", "node"]),
            &["bin"],
            os,
        ),
        newest(
            h(&[".local", "share", "mise", "installs", "node"]),
            &["bin"],
            os,
        ),
        v("ASDF_DATA_DIR", &["shims"]),
        h(&[".asdf", "shims"]),
        v("NODENV_ROOT", &["shims"]),
        h(&[".nodenv", "shims"]),
    ];
    for root in [
        v("FNM_DIR", &[]),
        v("XDG_DATA_HOME", &["fnm"]),
        h(fnm),
        h(&[".fnm"]),
    ] {
        dirs.push(under(root, &["aliases", "default", "bin"]));
    }
    dirs.extend([v("N_PREFIX", &["bin"]), h(&["n", "bin"])]);
    let system: &[&str] = if os == Os::Macos {
        &["/opt/homebrew/bin", "/usr/local/bin"]
    } else {
        &["/usr/local/bin", "/usr/bin", "/snap/bin"]
    };
    dirs.extend(system.iter().map(|d| Some(PathBuf::from(d))));
    dirs
}

fn windows_dirs(env: &Env) -> Vec<Option<PathBuf>> {
    let v = |name: &str, rel: &[&str]| under(var(env, name), rel);
    let mut dirs = vec![
        v("ProgramFiles", &["nodejs"]),
        v("NVM_SYMLINK", &[]),
        v("VOLTA_HOME", &["bin"]),
        v("LOCALAPPDATA", &["Volta", "bin"]),
        v("ProgramFiles", &["Volta"]),
    ];
    for root in [v("SCOOP", &[]), under(home(env), &["scoop"])] {
        dirs.push(under(root.clone(), &["apps", "nodejs-lts", "current"]));
        dirs.push(under(root, &["apps", "nodejs", "current"]));
    }
    dirs.extend([
        v("FNM_DIR", &["aliases", "default"]),
        v("APPDATA", &["fnm", "aliases", "default"]),
        newest(v("MISE_DATA_DIR", &["installs", "node"]), &[], Os::Windows),
        newest(
            v("LOCALAPPDATA", &["mise", "installs", "node"]),
            &[],
            Os::Windows,
        ),
    ]);
    dirs
}

/// The version managers' and installers' folders looked in after PATH.
pub fn node_dirs(env: &Env) -> Vec<PathBuf> {
    let dirs = if env.os == Os::Windows {
        windows_dirs(env)
    } else {
        unix_dirs(env)
    };
    let mut listed: Vec<PathBuf> = Vec::new();
    for dir in dirs.into_iter().flatten() {
        if absolute(env.os, &dir) && !listed.contains(&dir) {
            listed.push(dir);
        }
    }
    listed
}

/// PATH's absolute folders, then [`node_dirs`].
pub fn searched(env: &Env) -> Vec<PathBuf> {
    let mut listed: Vec<PathBuf> = Vec::new();
    let path = env.path.iter().filter(|d| absolute(env.os, d)).cloned();
    for dir in path.chain(node_dirs(env)) {
        if !listed.contains(&dir) {
            listed.push(dir);
        }
    }
    listed
}

/// The first `node` in [`searched`]'s folders.
pub fn discover(env: &Env) -> Option<PathBuf> {
    searched(env)
        .into_iter()
        .map(|dir| dir.join(program(env.os)))
        .find(|candidate| is_candidate(candidate, env.os))
}

fn number(part: &str) -> Option<u32> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

fn known_suffix(suffix: &str) -> bool {
    if let Some(rest) = suffix.strip_prefix("nightly") {
        return !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric());
    }
    suffix
        .strip_prefix("rc.")
        .is_some_and(|n| number(n).is_some())
}

/// Reads `node --version`'s answer: `v<major>.<minor>.<patch>`, the `v` optional, with a
/// `-nightly…` or `-rc.N` suffix allowed.
pub fn parse_version(line: &str) -> Option<NodeVersion> {
    let line = line.trim_end_matches(['\r', '\n']);
    let line = line.strip_prefix('v').unwrap_or(line);
    let (core, suffix) = match line.split_once('-') {
        Some((core, suffix)) => (core, Some(suffix)),
        None => (line, None),
    };
    if suffix.is_some_and(|s| !known_suffix(s)) {
        return None;
    }
    let mut parts = core.split('.');
    let version = (
        number(parts.next()?)?,
        number(parts.next()?)?,
        number(parts.next()?)?,
    );
    parts.next().is_none().then_some(version)
}

/// The last day a major gets security fixes.
pub fn end_of_life(major: u32) -> Option<Day> {
    END_OF_LIFE
        .iter()
        .find(|(m, _)| *m == major)
        .map(|(_, day)| *day)
}

// Days since 1970-01-01 in the proleptic Gregorian calendar.
fn days(day: Day) -> i64 {
    let (y, m, d) = day;
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn grade(version: Option<NodeVersion>, found: bool, today: Day) -> NodeState {
    let Some((major, _, _)) = version.filter(|_| found) else {
        return if found {
            NodeState::Unreadable
        } else {
            NodeState::Missing
        };
    };
    if major < NODE_MIN_MAJOR {
        return NodeState::TooOld;
    }
    match end_of_life(major).map(|end| days(end) - days(today)) {
        Some(left) if left < 0 => NodeState::PastEndOfLife,
        Some(left) if left <= ENDING_SOON_DAYS => NodeState::EndingSoon,
        _ => NodeState::Ok,
    }
}
