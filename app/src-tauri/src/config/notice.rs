//! Telling open sessions that their configuration changed.

use std::path::{Path, PathBuf};

use peroun_config::applies::{Applies, applies};
use peroun_config::{Category, ItemKind, Level};
use tauri::{AppHandle, Manager};

use super::types::{
    CATEGORY_WORDS, Reach, TEXT_NOTICE_NEW, TEXT_NOTICE_NOW, TEXT_NOTICE_RESTART, Written,
};
use crate::LiveSession;
use crate::agent::{AgentHost, AgentState};
use crate::links::is_inside;

/// Which sessions under the written folder read the write.
enum Under {
    Nobody,
    Everyone,
    Folder(PathBuf),
    FolderAndInside(PathBuf),
}

fn under(written: &Written) -> Under {
    let folder = written
        .folder
        .as_ref()
        .map(|f| std::fs::canonicalize(f).unwrap_or_else(|_| f.clone()));
    match (written.level, written.kind, folder) {
        (Level::User, _, _) => Under::Everyone,
        (Level::Managed | Level::CommandLine, _, _) | (_, _, None) => Under::Nobody,
        // A session in a subfolder never reads the project's own settings file.
        (Level::Project, ItemKind::Settings, Some(f)) => Under::Folder(f),
        (Level::Local, ItemKind::Settings, Some(f)) if !f.join(".git").exists() => Under::Folder(f),
        (_, _, Some(f)) => Under::FolderAndInside(f),
    }
}

fn same(a: &Path, b: &Path) -> bool {
    is_inside(a, b) && is_inside(b, a)
}

/// The keys of the sessions the write reaches.
pub fn reached(written: &Written, live: &[LiveSession]) -> Vec<String> {
    let rule = under(written);
    if matches!(rule, Under::Nobody) {
        return Vec::new();
    }
    live.iter()
        .filter(|s| s.agent_id.is_none() && s.state != "closed")
        .filter(|s| {
            let cwd = || std::fs::canonicalize(&s.cwd).ok();
            match &rule {
                Under::Nobody => false,
                Under::Everyone => true,
                Under::Folder(f) => cwd().is_some_and(|c| same(&c, f)),
                Under::FolderAndInside(f) => cwd().is_some_and(|c| is_inside(&c, f)),
            }
        })
        .map(|s| s.key.clone())
        .collect()
}

fn words(categories: &[Category]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for c in categories {
        let word = CATEGORY_WORDS.iter().find(|(k, _)| k == c).map(|(_, w)| *w);
        if let Some(word) = word
            && !found.iter().any(|w| w == word)
        {
            found.push(word.to_string());
        }
    }
    found
}

/// The latest point at which any of the categories applies.
fn when(categories: &[Category]) -> Applies {
    let all: Vec<Applies> = categories.iter().map(|c| applies(*c)).collect();
    if all.contains(&Applies::Restart) {
        Applies::Restart
    } else if all.contains(&Applies::NewSession) {
        Applies::NewSession
    } else {
        Applies::Now
    }
}

fn notice_text(categories: &[Category]) -> String {
    let template = match when(categories) {
        Applies::Restart => TEXT_NOTICE_RESTART,
        Applies::NewSession => TEXT_NOTICE_NEW,
        Applies::Now => TEXT_NOTICE_NOW,
    };
    template.replace("{list}", &words(categories).join(", "))
}

pub fn reach_of(written: &Written, live: &[LiveSession]) -> Reach {
    let sessions = u32::try_from(reached(written, live).len()).unwrap_or(u32::MAX);
    let restarts = !written.categories.is_empty() && when(&written.categories) == Applies::Restart;
    Reach {
        sessions,
        restart: if restarts { sessions } else { 0 },
        categories: words(&written.categories),
    }
}

pub fn announce_with(host: &AgentHost, live: &[LiveSession], written: &Written) {
    if written.categories.is_empty() {
        return;
    }
    let text = notice_text(&written.categories);
    for key in reached(written, live) {
        host.post_notice(&key, &text);
    }
}

pub fn announce(app: &AppHandle, written: &Written) {
    let Some(agents) = app.try_state::<AgentState>() else {
        return;
    };
    let live = agents.list();
    if !live.is_empty() {
        announce_with(agents.host(), &live, written);
    }
}
