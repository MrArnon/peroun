use std::path::{Path, PathBuf};

use peroun_git::{WorktreeRule, default_rule};
use serde::Deserialize;

const FILE: &str = "settings.json";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(default)]
    worktree_rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RuleEntry {
    path_prefix: PathBuf,
    branch_template: Option<String>,
    base_command: Option<Vec<String>>,
    fetch_command: Option<Vec<String>>,
    #[serde(default)]
    requires_ticket: bool,
}

/// Reads the optional settings file; the app never writes it.
pub fn load_worktree_rules(data_dir: &Path) -> Result<Vec<WorktreeRule>, String> {
    let path = data_dir.join(FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let settings: Settings =
        serde_json::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))?;
    Ok(settings
        .worktree_rules
        .into_iter()
        .map(|r| WorktreeRule {
            path_prefix: r.path_prefix,
            branch_template: r
                .branch_template
                .unwrap_or_else(|| default_rule().branch_template),
            base_command: r.base_command,
            fetch_command: r.fetch_command,
            requires_ticket: r.requires_ticket,
        })
        .collect())
}
