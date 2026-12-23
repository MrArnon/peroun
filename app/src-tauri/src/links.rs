use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

const MAX_CANDIDATE_LEN: usize = 4096;
pub const RESOLVED_PATHS_CAP: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenAction {
    Open,
    Reveal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathRefusal {
    NotResolved,
    Outside,
    NotFound,
}

impl fmt::Display for PathRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotResolved => "not a path shown in this session",
            Self::Outside => "outside the session folder",
            Self::NotFound => "not found",
        })
    }
}

// Opening any of these can run code or follow a link to something that does.
const REVEAL_EXTENSIONS: &[&str] = &[
    "app",
    "command",
    "sh",
    "bash",
    "zsh",
    "fish",
    "py",
    "pl",
    "rb",
    "js",
    "mjs",
    "cjs",
    "exe",
    "bat",
    "cmd",
    "com",
    "ps1",
    "psm1",
    "vbs",
    "msi",
    "msix",
    "appx",
    "jar",
    "scpt",
    "applescript",
    "workflow",
    "action",
    "terminal",
    "tool",
    "desktop",
    "appimage",
    "deb",
    "rpm",
    "pkg",
    "dmg",
    "run",
    "bin",
    "lnk",
    "url",
    "webloc",
    "inetloc",
    "reg",
    "scr",
    "cpl",
    "hta",
    "wsf",
    "fileloc",
    "jnlp",
    "vbe",
    "jse",
    "wsh",
    "msc",
    "pif",
    "scf",
    "application",
    "appref-ms",
    "settingcontent-ms",
    "chm",
    "ps1xml",
    "psd1",
    "iso",
    "img",
    "vhd",
    "vhdx",
    "msixbundle",
    "appxbundle",
];

/// Whether a click opens the item with its default app or only shows it in the file manager.
pub fn open_action(path: &Path, is_file: bool, executable: bool) -> OpenAction {
    if !is_file || executable {
        return OpenAction::Reveal;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return OpenAction::Reveal;
    };
    // Windows ignores trailing dots and spaces, so "run.exe." is still an executable.
    let name = name.trim_end_matches(['.', ' ']);
    let risky = name.rsplit_once('.').is_some_and(|(_, ext)| {
        REVEAL_EXTENSIONS
            .iter()
            .any(|r| r.eq_ignore_ascii_case(ext))
    });
    if risky {
        OpenAction::Reveal
    } else {
        OpenAction::Open
    }
}

#[cfg(windows)]
fn comparable(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

#[cfg(not(windows))]
fn comparable(path: &Path) -> PathBuf {
    path.to_path_buf()
}

/// Component-wise containment of two canonical paths: `/a/bc` is not inside `/a/b`.
pub fn is_inside(path: &Path, root: &Path) -> bool {
    comparable(path).starts_with(comparable(root))
}

// A cheap filter run before touching the filesystem, so an absolute path elsewhere (on Windows,
// a network share) is never opened just to be refused.
fn lexically_under(candidate: &Path, root: &Path) -> bool {
    #[cfg(windows)]
    {
        let lower = |p: &Path| PathBuf::from(comparable(p).to_string_lossy().to_lowercase());
        lower(candidate).starts_with(lower(root))
    }
    #[cfg(not(windows))]
    {
        candidate.starts_with(root)
    }
}

fn anchored(path: &Path) -> bool {
    path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_)))
}

/// The canonical form of `candidate`, relative to `root` or absolute, when it exists inside
/// `root` after resolving symlinks and `..`.
pub fn resolve_inside(root: &Path, candidate: &str) -> Option<PathBuf> {
    if candidate.is_empty() || candidate.len() > MAX_CANDIDATE_LEN || candidate.contains('\0') {
        return None;
    }
    let root_real = std::fs::canonicalize(root).ok()?;
    if !root_real.is_dir() {
        return None;
    }
    let given = Path::new(candidate);
    let full = if anchored(given) {
        if !lexically_under(given, root) && !lexically_under(given, &root_real) {
            return None;
        }
        given.to_path_buf()
    } else {
        root_real.join(given)
    };
    let real = std::fs::canonicalize(full).ok()?;
    is_inside(&real, &root_real).then_some(real)
}

/// Paths this app run resolved for the UI, each with the canonical root it was found inside.
/// Only these may be opened or revealed.
pub struct ResolvedPaths {
    cap: usize,
    inner: Mutex<(HashMap<String, PathBuf>, VecDeque<String>)>,
}

impl ResolvedPaths {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            inner: Mutex::new((HashMap::new(), VecDeque::new())),
        }
    }

    pub fn remember(&self, shown: String, root: PathBuf) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let (map, order) = &mut *guard;
        if map.insert(shown.clone(), root).is_none() {
            order.push_back(shown);
            while order.len() > self.cap {
                if let Some(old) = order.pop_front() {
                    map.remove(&old);
                }
            }
        }
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The path's current canonical form, if it was resolved before and is still inside its root.
    pub fn check(&self, shown: &str) -> Result<PathBuf, PathRefusal> {
        let root = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0
            .get(shown)
            .cloned()
            .ok_or(PathRefusal::NotResolved)?;
        let real = std::fs::canonicalize(shown).map_err(|_| PathRefusal::NotFound)?;
        if is_inside(&real, &root) {
            Ok(real)
        } else {
            Err(PathRefusal::Outside)
        }
    }
}

#[cfg(unix)]
pub fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
pub fn is_executable(_meta: &std::fs::Metadata) -> bool {
    false
}
