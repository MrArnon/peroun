//! The native questions before a file goes to the Trash, a change is discarded or a sign-in
//! terminal runs, and their texts.

use std::sync::Mutex;

use peroun_cli::text::is_invisible_format;
use tauri::AppHandle;

use crate::config::confirm::confirm_fits;
use crate::config::consent::ask;

pub const MAX_SHOWN_NAMES: usize = 10;

const DELETE_TITLE: &str = "Move to the Trash?";
const DELETE_BUTTON: &str = "Move to Trash";
const DISCARD_TITLE: &str = "Discard changes?";
const DISCARD_BUTTON: &str = "Discard";
const RUN_BUTTON: &str = "Run";
const NOT_CHECKED: &str = "Peroun could not check every item for a nested repository.";

pub trait EditConsent: Send + Sync {
    fn confirm_delete(&self, name: &str, folder_items: Option<(u32, bool)>) -> bool;
    fn confirm_discard(&self, names: &[String], kept: &[String], hunk: bool) -> bool;
    fn confirm_run(&self, title: &str, text: &str) -> bool;
}

/// Asks in the system's own dialog, "Cancel" first; a text too long to show whole is refused.
pub struct NativeConsent(pub AppHandle);

impl EditConsent for NativeConsent {
    fn confirm_delete(&self, name: &str, folder_items: Option<(u32, bool)>) -> bool {
        delete_text(name, folder_items)
            .is_some_and(|text| ask(&self.0, DELETE_TITLE, text, DELETE_BUTTON))
    }

    fn confirm_discard(&self, names: &[String], kept: &[String], hunk: bool) -> bool {
        discard_text(names, kept, hunk)
            .is_some_and(|text| ask(&self.0, DISCARD_TITLE, text, DISCARD_BUTTON))
    }

    fn confirm_run(&self, title: &str, text: &str) -> bool {
        confirm_fits(text) && ask(&self.0, title, text.to_string(), RUN_BUTTON)
    }
}

/// Tests' consent: every question answered the same, and recorded.
pub struct FakeConsent {
    yes: bool,
    asked: Mutex<Vec<String>>,
}

impl FakeConsent {
    pub fn answering(yes: bool) -> FakeConsent {
        FakeConsent {
            yes,
            asked: Mutex::new(Vec::new()),
        }
    }

    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().map(|a| a.clone()).unwrap_or_default()
    }

    fn record(&self, text: String) -> bool {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push(text);
        }
        self.yes
    }
}

impl EditConsent for FakeConsent {
    fn confirm_delete(&self, name: &str, folder_items: Option<(u32, bool)>) -> bool {
        self.record(delete_text(name, folder_items).unwrap_or_default())
    }

    fn confirm_discard(&self, names: &[String], kept: &[String], hunk: bool) -> bool {
        self.record(discard_text(names, kept, hunk).unwrap_or_default())
    }

    fn confirm_run(&self, title: &str, text: &str) -> bool {
        self.record(format!("{title}\n{text}"))
    }
}

/// The delete question, or None when the dialog could not show it whole.
pub fn delete_text(name: &str, folder_items: Option<(u32, bool)>) -> Option<String> {
    let name = shown(name);
    let text = match folder_items {
        None => format!("Move {name} to the Trash?"),
        Some((items, false)) => format!(
            "Move the folder {name} and its {} items to the Trash?",
            grouped(items)
        ),
        Some((items, true)) => format!(
            "Move the folder {name} and its {} or more items to the Trash? {NOT_CHECKED}",
            grouped(items)
        ),
    };
    fitting(text)
}

/// The discard question for files, or one hunk of the first; `kept` are named as left alone.
pub fn discard_text(names: &[String], kept: &[String], hunk: bool) -> Option<String> {
    let mut text = match (names, hunk) {
        ([one, ..], true) => format!(
            "Discard this change in {}? A copy of the current file goes to the Trash.",
            shown(one)
        ),
        ([one], false) => format!(
            "Discard changes to {}? The current file goes to the Trash.",
            shown(one)
        ),
        (many, false) => format!(
            "Discard changes to {} files? The current files go to the Trash: {}.",
            grouped(u32::try_from(many.len()).unwrap_or(u32::MAX)),
            listed(many)
        ),
        ([], true) => return None,
    };
    if !kept.is_empty() {
        text.push_str(&format!(" Left as they are: {}.", listed(kept)));
    }
    fitting(text)
}

fn fitting(text: String) -> Option<String> {
    confirm_fits(&text).then_some(text)
}

// At most MAX_SHOWN_NAMES names, then "and N more".
fn listed(names: &[String]) -> String {
    let shown_names: Vec<String> = names
        .iter()
        .take(MAX_SHOWN_NAMES)
        .map(|n| shown(n))
        .collect();
    let more = names.len().saturating_sub(MAX_SHOWN_NAMES);
    match more {
        0 => shown_names.join(", "),
        n => format!("{} and {n} more", shown_names.join(", ")),
    }
}

fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// Hidden and control characters as their codes, so what is shown is what is named.
fn shown(s: &str) -> String {
    s.chars()
        .map(|c| match c.is_control() || is_invisible_format(c) {
            true => format!("<U+{:04X}>", u32::from(c)),
            false => c.to_string(),
        })
        .collect()
}
