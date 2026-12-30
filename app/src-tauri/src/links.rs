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

// Document types no OS runs when opened. Everything else is only revealed.
const OPEN_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "rst", "adoc", "csv", "tsv", "json", "jsonc", "jsonl", "ndjson",
    "yaml", "yml", "toml", "ini", "cfg", "conf", "log", "lock", "diff", "patch", "xml", "rs", "ts",
    "tsx", "jsx", "go", "java", "kt", "kts", "scala", "c", "h", "cpp", "hpp", "cc", "cs", "swift",
    "m", "mm", "sql", "graphql", "proto", "css", "scss", "less", "vue", "svelte", "png", "jpg",
    "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "ico", "avif", "pdf", "docx", "xlsx",
    "pptx", "odt", "ods", "odp", "rtf", "ipynb",
];

/// What `open_action` needs to know about an item, gathered by `entry_facts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EntryFacts {
    pub is_file: bool,
    pub executable: bool,
    /// A Finder alias, or a file bound to an app of its own by an Open With choice.
    pub alias: bool,
}

/// Whether a click opens the item with its default app or only shows it in the file manager.
pub fn open_action(path: &Path, facts: EntryFacts) -> OpenAction {
    if !facts.is_file || facts.executable || facts.alias {
        return OpenAction::Reveal;
    }
    let document = path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .is_some_and(|e| OPEN_EXTENSIONS.iter().any(|o| o.eq_ignore_ascii_case(e)));
    if document {
        OpenAction::Open
    } else {
        OpenAction::Reveal
    }
}

const BOOKMARK_MAGIC: &[u8; 12] = b"book\0\0\0\0mark";

/// Whether the file starts like a macOS bookmark (the data fork of a modern Finder alias).
pub fn has_bookmark_magic(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 12];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|()| &head == BOOKMARK_MAGIC)
}

#[cfg(target_os = "macos")]
fn finder_alias_flag(path: &Path) -> bool {
    const IS_ALIAS: u16 = 0x8000;
    matches!(
        xattr::get(path, "com.apple.FinderInfo"),
        Ok(Some(info)) if info.len() >= 10 && u16::from_be_bytes([info[8], info[9]]) & IS_ALIAS != 0
    )
}

// An Open With choice stored on the file can name any app, including one inside the folder.
// An attribute Peroun cannot read may still be readable by Launch Services, so it counts.
#[cfg(target_os = "macos")]
fn open_with_override(path: &Path) -> bool {
    !matches!(
        xattr::get(path, "com.apple.LaunchServices.OpenWith"),
        Ok(None)
    )
}

#[cfg(not(target_os = "macos"))]
fn finder_alias_flag(_path: &Path) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
fn open_with_override(_path: &Path) -> bool {
    false
}

pub fn entry_facts(path: &Path, meta: &std::fs::Metadata) -> EntryFacts {
    let is_file = meta.is_file();
    EntryFacts {
        is_file,
        executable: is_executable(meta),
        alias: is_file
            && (has_bookmark_magic(path) || finder_alias_flag(path) || open_with_override(path)),
    }
}

/// Whether a Windows path names an alternate data stream: a ':' after its drive or `\\?\` prefix.
pub fn names_a_stream(path: &str) -> bool {
    let rest = path.strip_prefix(r"\\?\").unwrap_or(path);
    let rest = match rest.as_bytes() {
        [d, b':', ..] if d.is_ascii_alphabetic() => &rest[2..],
        _ => rest,
    };
    rest.contains(':')
}

#[cfg(windows)]
fn refused_name(path: &Path) -> bool {
    names_a_stream(&path.to_string_lossy())
}

#[cfg(not(windows))]
fn refused_name(_path: &Path) -> bool {
    false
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

/// A path as the system writes it: on Windows without the verbatim `\\?\` or `\\?\UNC\` prefix.
pub(crate) fn plain_form(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    if let Some(text) = path.to_str() {
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{rest}").into();
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return rest.into();
        }
    }
    path
}

/// A cheap filter run before touching the filesystem, so an absolute path elsewhere (on Windows,
/// a network share) is never opened just to be refused. On Windows the case and the verbatim
/// prefix are ignored.
pub(crate) fn lexically_under(candidate: &Path, root: &Path) -> bool {
    #[cfg(windows)]
    {
        let lower = |p: &Path| {
            let plain = plain_form(p.to_path_buf());
            PathBuf::from(plain.to_string_lossy().to_lowercase())
        };
        lower(candidate).starts_with(lower(root))
    }
    #[cfg(not(windows))]
    {
        candidate.starts_with(root)
    }
}

pub(crate) fn anchored(path: &Path) -> bool {
    path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_)))
}

/// The file system calls path resolution makes, so a test can see which paths it touches.
pub trait PathFs {
    fn canonicalize(&self, p: &Path) -> std::io::Result<PathBuf>;
}

pub(crate) struct RealFs;

impl PathFs for RealFs {
    fn canonicalize(&self, p: &Path) -> std::io::Result<PathBuf> {
        std::fs::canonicalize(p)
    }
}

/// `.` and `..` removed without touching the file system; `None` when `..` climbs past the root.
fn normalised(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    let mut depth = 0usize;
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                out.pop();
            }
            Component::Normal(name) => {
                depth += 1;
                out.push(name);
            }
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

fn names_a_scheme(candidate: &str) -> bool {
    let Some((scheme, _)) = candidate.split_once("://") else {
        return false;
    };
    scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
}

/// The canonical form of `candidate` when it exists inside one of `roots` after resolving
/// symlinks and `..`. A relative candidate is taken inside the first root. An absolute one must lie
/// lexically under a root, as given or canonical, before anything else touches the file system,
/// so a network share or an automounted path is never opened just to be refused.
pub fn resolve_inside_with(fs: &dyn PathFs, roots: &[PathBuf], candidate: &str) -> Option<PathBuf> {
    if candidate.is_empty()
        || candidate.len() > MAX_CANDIDATE_LEN
        || candidate.contains('\0')
        || names_a_scheme(candidate)
    {
        return None;
    }
    let given = Path::new(candidate);
    let full = if anchored(given) {
        let plain = normalised(given)?;
        let lexical = |reals: &[PathBuf]| {
            roots
                .iter()
                .chain(reals)
                .any(|r| lexically_under(&plain, r))
        };
        if !lexical(&[]) {
            let reals: Vec<PathBuf> = roots
                .iter()
                .filter_map(|r| fs.canonicalize(r).ok())
                .collect();
            if !lexical(&reals) {
                return None;
            }
        }
        plain
    } else {
        fs.canonicalize(roots.first()?).ok()?.join(given)
    };
    let real = fs.canonicalize(&full).ok()?;
    if refused_name(&real) {
        return None;
    }
    roots
        .iter()
        .filter_map(|r| fs.canonicalize(r).ok())
        .any(|r| is_inside(&real, &r))
        .then_some(real)
}

/// [`resolve_inside_with`] on the real file system, inside one folder.
pub fn resolve_inside(root: &Path, candidate: &str) -> Option<PathBuf> {
    if !root.is_dir() {
        return None;
    }
    resolve_inside_with(&RealFs, &[root.to_path_buf()], candidate)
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
        self.check_with_root(shown).map(|(real, _)| real)
    }

    /// What [`Self::check`] answers, with the root the path was resolved in.
    pub fn check_with_root(&self, shown: &str) -> Result<(PathBuf, PathBuf), PathRefusal> {
        let root = self
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .0
            .get(shown)
            .cloned()
            .ok_or(PathRefusal::NotResolved)?;
        let real = std::fs::canonicalize(shown).map_err(|_| PathRefusal::NotFound)?;
        if refused_name(&real) {
            return Err(PathRefusal::NotFound);
        }
        if is_inside(&real, &root) {
            Ok((real, root))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexical_containment_is_by_component() {
        assert!(lexically_under(Path::new("/r/a/b.txt"), Path::new("/r/a")));
        assert!(!lexically_under(
            Path::new("/r/ab/b.txt"),
            Path::new("/r/a")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn verbatim_and_plain_forms_compare_alike() {
        for (path, root) in [
            (r"\\?\UNC\Srv\Share\a.txt", r"\\srv\share"),
            (r"\\srv\share\a.txt", r"\\?\UNC\srv\Share"),
            (r"\\?\C:\R\a.txt", r"c:\r"),
        ] {
            assert!(
                lexically_under(Path::new(path), Path::new(root)),
                "{path} {root}"
            );
        }
        let other = Path::new(r"\\?\UNC\srv\other\a.txt");
        assert!(!lexically_under(other, Path::new(r"\\srv\share")));
    }
}
