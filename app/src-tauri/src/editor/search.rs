//! Search in a known folder's files.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use peroun_config::Roots;
use peroun_config::locations::roots;
use peroun_git::{DEFAULT_LIMITS, GitError, GrepQuery, GrepResult};
use peroun_paths::Env;
use tauri::{AppHandle, Manager};

use super::{SearchFile, SearchHit, SearchQuery, SearchResults};
use crate::changes::{git_error_message, with_git};
use crate::config::files::text_refused;
use crate::known_folder::{NOT_KNOWN, check_known, known_folders};

const NOT_VALID: &str = "This search is not valid";

/// The running search's stop flag: a newer search sets it, so one runs at a time.
#[derive(Default)]
pub struct SearchRuns {
    running: Mutex<Option<Arc<AtomicBool>>>,
}

impl SearchRuns {
    fn start(&self) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(older) = running.replace(stop.clone()) {
            older.store(true, Ordering::SeqCst);
        }
        stop
    }

    fn stop_older(&self) {
        let stop = self.start();
        self.finish(&stop);
    }

    fn finish(&self, stop: &Arc<AtomicBool>) {
        let mut running = self.running.lock().unwrap_or_else(|e| e.into_inner());
        if running.as_ref().is_some_and(|r| Arc::ptr_eq(r, stop)) {
            *running = None;
        }
    }
}

/// A search with the agent's config locations of this process's environment.
pub fn files_search_with(
    runs: &SearchRuns,
    cwd: &str,
    query: &SearchQuery,
    known: &[PathBuf],
    git: &Path,
) -> Result<SearchResults, String> {
    let roots = roots(&Env::current(), None);
    files_search_in(runs, cwd, query, known, git, &roots)
}

/// A search that leaves out every settings file the editor refuses to open as text, so a value
/// the forms mask never reaches the webview.
pub fn files_search_in(
    runs: &SearchRuns,
    cwd: &str,
    query: &SearchQuery,
    known: &[PathBuf],
    git: &Path,
    config: &Roots,
) -> Result<SearchResults, String> {
    let folder = match check_known(cwd, known) {
        Ok(folder) if super::save::in_git(&folder) => {
            runs.stop_older();
            return Err(NOT_KNOWN.to_string());
        }
        Ok(folder) => folder,
        Err(e) => {
            runs.stop_older();
            return Err(e);
        }
    };
    let grep_query = GrepQuery {
        text: query.text.clone(),
        match_case: query.match_case,
        whole_word: query.whole_word,
        regex: query.regex,
        include: query.include.clone(),
    };
    let stop = runs.start();
    let got = peroun_git::grep(&folder, git, &grep_query, DEFAULT_LIMITS, &stop);
    runs.finish(&stop);
    if stop.load(Ordering::SeqCst) {
        return Ok(SearchResults::default());
    }
    match got {
        Ok(result) => Ok(without_secret_files(
            results(result),
            &folder,
            config,
            known,
        )),
        Err(GitError::Failed(reason)) if reason == NOT_VALID => Err(reason),
        Err(e) => Err(git_error_message(&e)),
    }
}

fn without_secret_files(
    mut found: SearchResults,
    folder: &Path,
    config: &Roots,
    known: &[PathBuf],
) -> SearchResults {
    let mut dropped = 0usize;
    found.files.retain(|f| {
        let json = Path::new(&f.path)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        let refused = json && text_refused(&folder.join(&f.path), config, known).is_some();
        if refused {
            dropped += f.hits.len();
        }
        !refused
    });
    let dropped = u32::try_from(dropped).unwrap_or(u32::MAX);
    found.matches = found.matches.saturating_sub(dropped);
    found
}

fn results(result: GrepResult) -> SearchResults {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    SearchResults {
        files: result
            .files
            .into_iter()
            .map(|f| SearchFile {
                path: f.path,
                hits: f
                    .hits
                    .into_iter()
                    .map(|h| SearchHit {
                        line: h.line,
                        column: h.column,
                        length: h.length,
                        text: h.text,
                        cut: h.cut,
                    })
                    .collect(),
            })
            .collect(),
        matches: count(result.matches),
        capped: result.capped,
        timed_out: result.timed_out,
        error: result.error,
    }
}

#[tauri::command]
pub async fn files_search(
    app: AppHandle,
    cwd: String,
    query: SearchQuery,
) -> Result<SearchResults, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let known = known_folders(&app);
        let runs = app.state::<SearchRuns>();
        if let Err(e) = check_known(&cwd, &known) {
            runs.stop_older();
            return Err(e);
        }
        let env = crate::config::agent_env(&app).unwrap_or_else(|_| Env::current());
        let config = roots(&env, None);
        with_git(|git| files_search_in(&runs, &cwd, &query, &known, git, &config))
    })
    .await
    .map_err(|_| "The search could not run".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_search_still_stops_the_older() {
        let runs = SearchRuns::default();
        let older = runs.start();
        let tmp = tempfile::TempDir::new().unwrap();
        let query = SearchQuery {
            text: "alpha".to_string(),
            match_case: false,
            whole_word: false,
            regex: false,
            include: None,
        };
        let cwd = tmp.path().to_string_lossy().into_owned();
        let got = files_search_with(&runs, &cwd, &query, &[], Path::new("no-git-here"));
        assert!(got.is_err());
        assert!(older.load(Ordering::SeqCst));
        assert!(runs.running.lock().unwrap().is_none());
    }

    #[test]
    fn a_folder_inside_git_is_never_searched() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        let git_dir = root.join(".git");
        std::fs::create_dir_all(git_dir.join("hooks")).unwrap();
        std::fs::write(git_dir.join("config"), "fake-needle\n").unwrap();
        let query = SearchQuery {
            text: "fake-needle".to_string(),
            match_case: false,
            whole_word: false,
            regex: false,
            include: None,
        };
        let known = [root.clone()];
        for cwd in [git_dir.clone(), git_dir.join("hooks")] {
            let runs = SearchRuns::default();
            let older = runs.start();
            let cwd = cwd.to_string_lossy().into_owned();
            let got = files_search_with(&runs, &cwd, &query, &known, Path::new("no-git-here"));
            assert_eq!(got, Err(NOT_KNOWN.to_string()), "{cwd}");
            assert!(older.load(Ordering::SeqCst));
        }
    }
}
