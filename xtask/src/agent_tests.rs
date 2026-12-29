//! The check that tests which reach the agent program do so only from an isolated home.
//! It reads text only: a file that names the helper, even in a comment, counts as isolated.

use std::fs;
use std::path::{Path, PathBuf};

const AGENT_LIBRARY: &str = concat!("@anthropic-ai/", "claude-agent-sdk");
// The agent finder's own crate runs it over synthetic folders only.
const FINDER_CRATE: &str = "crates/peroun-paths/";
const HELPERS: [&str; 2] = ["isolated_agent_env", "isolatedAgentEnv"];
const EXTENSIONS: [&str; 7] = ["rs", "ts", "tsx", "mts", "js", "mjs", "cjs"];

pub fn check(root: &Path) -> Result<(), String> {
    let mut bare = Vec::new();
    for dir in test_dirs(root) {
        let mut files = Vec::new();
        collect(&dir, &mut files);
        files.sort();
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let rel = file.strip_prefix(root).unwrap_or(&file);
            let rel = rel.to_string_lossy().replace('\\', "/");
            if starts_an_agent(&rel, &text) && !HELPERS.iter().any(|h| text.contains(h)) {
                bare.push(rel);
            }
        }
    }
    if bare.is_empty() {
        return Ok(());
    }
    Err(format!(
        "these tests start an agent without an isolated home; call `isolated_agent_env` \
         (Rust) or `isolatedAgentEnv` (sidecar/tests/helpers/isolated-env.ts) and pass its \
         variables to every agent they start:\n  {}",
        bare.join("\n  ")
    ))
}

fn test_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![root.join("app/src-tauri/tests"), root.join("sidecar/tests")];
    if let Ok(crates) = fs::read_dir(root.join("crates")) {
        let mut found: Vec<PathBuf> = crates
            .filter_map(Result::ok)
            .map(|e| e.path().join("tests"))
            .collect();
        found.sort();
        dirs.extend(found);
    }
    dirs
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "node_modules") {
                collect(&path, out);
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTENSIONS.contains(&e))
        {
            out.push(path);
        }
    }
}

fn starts_an_agent(rel: &str, text: &str) -> bool {
    text.contains("pathToClaudeCodeExecutable")
        || (text.contains("find_claude") && !rel.starts_with(FINDER_CRATE))
        || (text.contains("SidecarSpec") && !only_fake_sidecars(text))
        || imports_the_library_unmocked(text)
}

// A spec whose script is the fake sidecar starts no agent; the built sidecar does.
fn only_fake_sidecars(text: &str) -> bool {
    text.contains("fake-sidecar") && !text.contains("sidecar/dist")
}

fn imports_the_library_unmocked(text: &str) -> bool {
    let quoted = |q: char| format!("{q}{AGENT_LIBRARY}");
    let named = ['"', '\'', '`'].iter().any(|&q| text.contains(&quoted(q)));
    let mocked = ['"', '\'', '`']
        .iter()
        .any(|&q| text.contains(&format!("mock({}", quoted(q))));
    named && !mocked
}
