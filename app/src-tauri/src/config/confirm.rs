//! The native code confirmation's message: one builder for every path that asks it.

use peroun_cli::text::is_invisible_format;

use super::types::{
    CodeChange, MAX_CONFIRM_CHARS, MAX_CONFIRM_LINES, TEXT_CONFIRM_CODE, TEXT_CONFIRM_RUN,
};

/// The question line, then per change an empty line, its place and its text's lines.
pub fn confirm_text(changes: &[CodeChange]) -> String {
    let mut lines = vec![TEXT_CONFIRM_CODE.to_string()];
    for change in changes {
        lines.push(String::new());
        lines.push(shown(&change.place, true));
        lines.extend(change.text.split('\n').map(|line| shown(line, false)));
    }
    lines.join("\n")
}

/// The test-run question: its line, an empty line, the shell's line, then the command's lines.
pub fn run_text(command: &str, shell: &str) -> String {
    let lines: Vec<String> = command.split('\n').map(|l| shown(l, true)).collect();
    format!(
        "{TEXT_CONFIRM_RUN}\n\nShell: `{}`\n{}",
        shown(shell, true),
        lines.join("\n")
    )
}

/// Whether the system dialog shows the text whole.
pub fn confirm_fits(text: &str) -> bool {
    text.chars().count() <= MAX_CONFIRM_CHARS as usize
        && text.matches('\n').count() < MAX_CONFIRM_LINES as usize
}

// Tag characters spell hidden text a dialog does not draw.
fn hidden(c: char) -> bool {
    is_invisible_format(c) || ('\u{e0000}'..='\u{e007f}').contains(&c)
}

// Hidden and control characters as their codes, so what is shown is what is written.
fn shown(s: &str, line_ends_too: bool) -> String {
    s.chars()
        .map(|c| {
            if (c.is_control() && (line_ends_too || c != '\n')) || hidden(c) {
                format!("<U+{:04X}>", u32::from(c))
            } else {
                c.to_string()
            }
        })
        .collect()
}
