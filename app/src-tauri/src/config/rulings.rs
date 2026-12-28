//! The levels the agent's own order rules out of editing, kept for the app's run.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use peroun_config::{Level, Roots};

use super::types::{ConfigProvenance, TEXT_OTHER_CONFIG_DIR, TEXT_SAME_FILE};
use super::write::{canonical_form, same_name};

/// Each ruled canonical settings file and level, with its line, for the app's run.
#[derive(Default)]
pub struct Rulings {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    entries: Vec<Entry>,
    /// The folders recorded so far, `None` for everywhere.
    recorded: Vec<Option<PathBuf>>,
}

struct Entry {
    file: PathBuf,
    /// The folder the file was named in, before links are followed.
    dir: Option<PathBuf>,
    level: Level,
    line: &'static str,
    folder: Option<PathBuf>,
}

impl Rulings {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn real(path: &Path) -> PathBuf {
    canonical_form(path).unwrap_or_else(|| path.to_path_buf())
}

pub fn record(rulings: &Rulings, folder: Option<&Path>, ruled: &[(PathBuf, Level, &'static str)]) {
    let folder = folder.map(real);
    let entries = entries(&folder, ruled);
    put(&mut rulings.lock(), folder, entries);
}

fn entries(folder: &Option<PathBuf>, ruled: &[(PathBuf, Level, &'static str)]) -> Vec<Entry> {
    ruled
        .iter()
        .map(|(file, level, line)| Entry {
            file: real(file),
            dir: file.parent().map(real),
            level: *level,
            line,
            folder: folder.clone(),
        })
        .collect()
}

// The user level does not depend on the folder, so its entries go whatever folder records.
fn put(inner: &mut Inner, folder: Option<PathBuf>, ruled: Vec<Entry>) {
    inner
        .entries
        .retain(|e| e.level != Level::User && e.folder != folder);
    inner.entries.extend(ruled);
    if !inner.recorded.contains(&folder) {
        inner.recorded.push(folder);
    }
}

/// Reads the agent's order once, from the folder that stands for everywhere, when no overview
/// has recorded one yet; a failed read records nothing, so the next write asks again.
pub fn ensure_with(
    rulings: &Rulings,
    roots: &Roots,
    scratch: &Path,
    provenance: &dyn Fn(&Path) -> Result<ConfigProvenance, String>,
) {
    if !rulings.lock().recorded.is_empty() {
        return;
    }
    let Some(answer) = provenance(scratch).ok().filter(|a| a.error.is_none()) else {
        return;
    };
    let config = real(&roots.config);
    let outside = answer.tiers.iter().any(|t| {
        t.source == "user"
            && t.path
                .as_ref()
                .is_some_and(|p| !real(Path::new(p)).starts_with(&config))
    });
    let ruled = if outside {
        vec![(
            config.join("settings.json"),
            Level::User,
            TEXT_OTHER_CONFIG_DIR,
        )]
    } else {
        Vec::new()
    };
    let ruled = entries(&None, &ruled);
    let mut inner = rulings.lock();
    if inner.recorded.is_empty() {
        put(&mut inner, None, ruled);
    }
}

/// The line a write to `path` at `level` is refused with, if its level is ruled.
pub fn refusal(rulings: &Rulings, path: &Path, level: Level) -> Option<&'static str> {
    let path = real(path);
    let inner = rulings.lock();
    inner
        .entries
        .iter()
        .find(|e| refuses(e, &path, level))
        .map(|e| e.line)
}

// A user ruling covers every file of the config folder; a same-file ruling the project files of
// the folder that recorded it and of its .claude folder wherever that leads, not those of
// projects below it.
fn refuses(entry: &Entry, path: &Path, level: Level) -> bool {
    if entry.line == TEXT_OTHER_CONFIG_DIR {
        level == Level::User
            || entry
                .dir
                .as_deref()
                .is_some_and(|dir| below(path, dir).is_some())
    } else if entry.line == TEXT_SAME_FILE {
        level == Level::Project
            && (path == entry.file
                || entry.folder.as_deref().is_some_and(|f| {
                    own_file(path, f) || below(path, &real(&f.join(".claude"))).is_some()
                }))
    } else {
        level == entry.level && path == entry.file
    }
}

fn own_file(path: &Path, folder: &Path) -> bool {
    match below(path, folder).as_deref() {
        Some([_]) => true,
        Some([first, _, ..]) => first.to_str().is_some_and(|n| same_name(n, ".claude")),
        _ => false,
    }
}

// The names of `path` below `dir`, compared as the file system does.
fn below<'a>(path: &'a Path, dir: &Path) -> Option<Vec<&'a OsStr>> {
    let mut names = path.components();
    for want in dir.components() {
        let got = names.next()?;
        let same = got == want
            || matches!(
                (got.as_os_str().to_str(), want.as_os_str().to_str()),
                (Some(a), Some(b)) if same_name(a, b)
            );
        if !same {
            return None;
        }
    }
    Some(names.map(|c| c.as_os_str()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let home = real(t.path());
        fs_dirs(&home.join(".claude"));
        fs_dirs(&home.join("work/beta/.claude"));
        (t, home)
    }

    fn fs_dirs(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
    }

    #[test]
    fn same_file_ruling_spares_projects_below_the_folder() {
        let (_t, home) = home();
        let r = Rulings::default();
        let file = home.join(".claude/settings.json");
        record(
            &r,
            Some(&home),
            &[(file.clone(), Level::Project, TEXT_SAME_FILE)],
        );
        assert_eq!(refusal(&r, &file, Level::Project), Some(TEXT_SAME_FILE));
        assert_eq!(
            refusal(&r, &home.join("CLAUDE.md"), Level::Project),
            Some(TEXT_SAME_FILE)
        );
        assert_eq!(
            refusal(&r, &home.join(".claude/agents/a.md"), Level::Project),
            Some(TEXT_SAME_FILE)
        );
        assert_eq!(refusal(&r, &file, Level::User), None);
        assert_eq!(
            refusal(&r, &home.join(".claude/settings.local.json"), Level::Local),
            None
        );
        let beta = home.join("work/beta");
        assert_eq!(
            refusal(&r, &beta.join(".claude/settings.json"), Level::Project),
            None
        );
        assert_eq!(refusal(&r, &beta.join("CLAUDE.md"), Level::Project), None);
        assert_eq!(
            refusal(&r, &home.join("work/CLAUDE.md"), Level::Project),
            None
        );
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn same_file_ruling_folds_case_where_the_system_does() {
        let (_t, home) = home();
        let r = Rulings::default();
        let file = home.join(".claude/settings.json");
        record(&r, Some(&home), &[(file, Level::Project, TEXT_SAME_FILE)]);
        let other = home.join(".CLAUDE/commands/new.md");
        assert_eq!(refusal(&r, &other, Level::Project), Some(TEXT_SAME_FILE));
    }

    #[cfg(unix)]
    #[test]
    fn same_file_ruling_holds_through_a_linked_claude_folder() {
        let (_t, home) = home();
        let alpha = home.join("work/alpha");
        fs_dirs(&alpha);
        std::os::unix::fs::symlink(home.join(".claude"), alpha.join(".claude")).unwrap();
        let file = real(&alpha.join(".claude/settings.json"));
        let r = Rulings::default();
        record(&r, Some(&alpha), &[(file, Level::Project, TEXT_SAME_FILE)]);
        for path in [
            alpha.join(".claude/settings.json"),
            home.join(".claude/settings.json"),
            home.join(".claude/agents/new.md"),
            alpha.join(".claude/agents/new.md"),
            alpha.join("CLAUDE.md"),
        ] {
            assert_eq!(
                refusal(&r, &path, Level::Project),
                Some(TEXT_SAME_FILE),
                "{}",
                path.display()
            );
        }
        assert_eq!(
            refusal(&r, &home.join(".claude/settings.json"), Level::User),
            None
        );
        let beta = home.join("work/beta/.claude/settings.json");
        assert_eq!(refusal(&r, &beta, Level::Project), None);
    }

    #[cfg(unix)]
    #[test]
    fn user_ruling_covers_the_named_config_folder_not_a_link_target() {
        let t = tempfile::tempdir().unwrap();
        let base = real(t.path());
        let config = base.join("config");
        let elsewhere = base.join("elsewhere");
        fs_dirs(&config);
        fs_dirs(&elsewhere);
        std::fs::write(elsewhere.join("settings.json"), "{}").unwrap();
        std::os::unix::fs::symlink(
            elsewhere.join("settings.json"),
            config.join("settings.json"),
        )
        .unwrap();
        let r = Rulings::default();
        let ruled = [(
            config.join("settings.json"),
            Level::User,
            TEXT_OTHER_CONFIG_DIR,
        )];
        record(&r, None, &ruled);
        let memory = config.join("projects/p/memory/MEMORY.md");
        assert_eq!(
            refusal(&r, &memory, Level::Project),
            Some(TEXT_OTHER_CONFIG_DIR)
        );
        assert_eq!(
            refusal(&r, &elsewhere.join("CLAUDE.md"), Level::Project),
            None
        );
    }
}
