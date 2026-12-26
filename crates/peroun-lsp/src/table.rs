use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// One language: the files it covers and the server that serves them.
pub struct Row {
    pub group: &'static str,
    pub name: &'static str,
    /// (extension without the dot, language id)
    pub files: &'static [(&'static str, &'static str)],
    /// Looked for in order on the `PATH`.
    pub programs: &'static [&'static str],
    pub args: &'static [&'static str],
    /// File names; `*.csproj` matches by suffix.
    pub root_markers: &'static [&'static str],
    /// The topmost marker wins, as for Rust workspaces.
    pub topmost_root: bool,
    /// The install command, shown as code.
    pub hint: &'static str,
    /// Answered to `workspace/configuration`.
    pub settings: fn() -> serde_json::Value,
    pub init_options: fn() -> serde_json::Value,
}

/// The first row whose files hold the path's extension, ignoring case, and its language id.
pub fn row_for<'a>(rows: &'a [Row], path: &Path) -> Option<(&'a Row, &'static str)> {
    let ext = path.extension()?.to_str()?;
    rows.iter().find_map(|row| {
        row.files
            .iter()
            .find(|(e, _)| e.eq_ignore_ascii_case(ext))
            .map(|(_, id)| (row, *id))
    })
}

/// The first of the row's programs found as an executable file in the absolute folders of
/// `path_var`; on Windows each name is tried with each of `pathext`'s extensions, then as is.
pub fn find_program(row: &Row, path_var: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf> {
    let folders: Vec<PathBuf> = std::env::split_paths(path_var)
        .filter(|dir| dir.is_absolute())
        .collect();
    let extensions = extensions(pathext);
    row.programs.iter().find_map(|name| {
        folders.iter().find_map(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{name}{ext}")))
                .find(|candidate| is_executable(candidate))
        })
    })
}

#[cfg(windows)]
fn extensions(pathext: Option<&OsStr>) -> Vec<String> {
    let list = pathext
        .and_then(OsStr::to_str)
        .unwrap_or(".COM;.EXE;.BAT;.CMD");
    let mut out: Vec<String> = list
        .split(';')
        .filter(|ext| !ext.is_empty())
        .map(str::to_string)
        .collect();
    out.push(String::new());
    out
}

#[cfg(not(windows))]
fn extensions(_pathext: Option<&OsStr>) -> Vec<String> {
    vec![String::new()]
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// The nearest folder from the file's up to `folder` holding one of the row's root markers (the
/// farthest with `topmost_root`); none, `folder`.
pub fn root_for(row: &Row, file: &Path, folder: &Path) -> PathBuf {
    let mut found = None;
    for dir in file.ancestors().skip(1) {
        if !dir.starts_with(folder) {
            break;
        }
        if has_marker(dir, row.root_markers) {
            found = Some(dir);
            if !row.topmost_root {
                break;
            }
        }
    }
    found.unwrap_or(folder).to_path_buf()
}

fn has_marker(dir: &Path, markers: &[&str]) -> bool {
    markers.iter().any(|marker| {
        if marker.contains('*') {
            std::fs::read_dir(dir).is_ok_and(|entries| {
                entries.flatten().any(|entry| {
                    entry.file_type().is_ok_and(|t| t.is_file())
                        && entry.file_name().to_str().is_some_and(|n| glob(marker, n))
                })
            })
        } else {
            dir.join(marker).exists()
        }
    })
}

/// Whether `name` matches `pattern`, where `*` stands for any run of characters.
fn glob(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(i) => rest = &rest[i + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}
