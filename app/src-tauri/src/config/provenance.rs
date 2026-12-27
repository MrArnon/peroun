//! Which source the agent's own merge took each setting from, asked of the sidecar.

use std::path::Path;
use std::time::Duration;

use peroun_config::limits::{MAX_PATH_CHARS, MAX_STYLE_NAME_CHARS};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use super::types::{ConfigProvenance, TEXT_NOT_KNOWN};
use crate::NOT_AVAILABLE;
use crate::agent::{AgentHost, AgentState, PERMISSION_MODES};
use crate::links::plain_form;
use crate::profiles::valid_model_id;

// The sidecar's limits of the same names, which its answer keeps.
const PROVENANCE_TIMEOUT_MS: u64 = 10_000;
const MAX_TIER_KEYS: usize = 5_000;
const MAX_KEY_PATH_CHARS: usize = 512;
const MAX_TIERS: usize = 8;
const MAX_SOURCE_CHARS: usize = 32;
const MAX_ERROR_CHARS: usize = 200;
const WAIT_MARGIN_MS: u64 = 2_000;
const UNREADABLE: &str = "The agent's settings answer could not be read";

pub fn resolve_with(host: &AgentHost, cwd: &Path) -> Result<ConfigProvenance, String> {
    if !cwd.is_absolute() {
        return Err(TEXT_NOT_KNOWN.to_string());
    }
    let folder = std::fs::canonicalize(cwd).map_err(|_| TEXT_NOT_KNOWN.to_string())?;
    // The sidecar takes a drive path, not the verbatim form canonicalizing gives on Windows.
    let folder = plain_form(folder);
    let folder = folder.to_str().ok_or(TEXT_NOT_KNOWN)?;
    let wait = Duration::from_millis(PROVENANCE_TIMEOUT_MS + WAIT_MARGIN_MS);
    let answer = ask(host, json!({ "cwd": folder }), wait)?;
    decode(answer).ok_or_else(|| UNREADABLE.to_string())
}

// Until the host can ask its sidecar outside a session, provenance falls back.
fn ask(host: &AgentHost, params: Value, wait: Duration) -> Result<Value, String> {
    let _ = (host, params, wait);
    Err(NOT_AVAILABLE.to_string())
}

pub fn resolve(app: &AppHandle, cwd: &Path) -> Result<ConfigProvenance, String> {
    let agents = app.try_state::<AgentState>().ok_or(NOT_AVAILABLE)?;
    resolve_with(agents.host(), cwd)
}

fn plain_text(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.chars().count()) && !s.chars().any(char::is_control)
}

fn known_mode(mode: &str) -> bool {
    PERMISSION_MODES.contains(&mode) || mode == "bypassPermissions"
}

/// The sidecar's answer, held to the limits it keeps; `None` when it breaks one.
fn decode(answer: Value) -> Option<ConfigProvenance> {
    let mut found: ConfigProvenance = serde_json::from_value(answer).ok()?;
    if found.tiers.len() > MAX_TIERS {
        return None;
    }
    for tier in &mut found.tiers {
        let keys_fit = tier.keys.len() <= MAX_TIER_KEYS
            && tier.keys.iter().all(|k| plain_text(k, MAX_KEY_PATH_CHARS));
        if !plain_text(&tier.source, MAX_SOURCE_CHARS) || !keys_fit {
            return None;
        }
        tier.path = tier.path.take().filter(|p| {
            p.chars().count() <= MAX_PATH_CHARS && !p.contains('\0') && Path::new(p).is_absolute()
        });
    }
    let shown = &mut found.effective;
    for model in [&mut shown.model, &mut shown.env_model] {
        *model = model.take().filter(|m| valid_model_id(m));
    }
    shown.default_mode = shown.default_mode.take().filter(|m| known_mode(m));
    shown.output_style = shown
        .output_style
        .take()
        .filter(|s| plain_text(s, MAX_STYLE_NAME_CHARS));
    if found
        .error
        .as_deref()
        .is_some_and(|e| !plain_text(e, MAX_ERROR_CHARS))
    {
        return None;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(error: &str) -> Value {
        json!({
            "tiers": [],
            "effective": {
                "model": null, "envModel": null, "defaultMode": null, "outputStyle": null,
                "disableAllHooks": false, "managedHooksOnly": false, "managedRulesOnly": false
            },
            "error": error
        })
    }

    #[test]
    fn error_text_has_its_own_cap() {
        let fits = "e".repeat(MAX_ERROR_CHARS);
        assert!(decode(answer(&fits)).is_some());
        assert!(decode(answer(&format!("{fits}e"))).is_none());
        assert!(decode(answer("bad\u{7}text")).is_none());
    }
}
