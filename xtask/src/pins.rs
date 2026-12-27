use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use crate::references::{Finding, tracked_files, tracked_text};

fn pinned_image_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[^@\s]+@sha256:[0-9a-f]{64}$").expect("image rule"))
}

fn download_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(curl|wget)\b").expect("download rule"))
}

fn uses_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*(?:-\s+)?uses:\s*(.*)$").expect("uses rule"))
}

fn flow_uses_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*(?:-\s+)?\{(?:[^}]*?,)?\s*uses:\s*(.*)$").expect("flow uses rule")
    })
}

fn heredoc_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?:^|[^<])<<-?\s*["']?([A-Za-z_][A-Za-z0-9_]*)["']?"#).expect("heredoc rule")
    })
}

fn pinned_action_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(/[^@\s]+)?@[0-9a-f]{40}$")
            .expect("action rule")
    })
}

fn finding(path: &str, line: usize, rule: &str) -> Finding {
    Finding {
        path: path.to_string(),
        line,
        rule: rule.to_string(),
    }
}

/// Instructions with their continuation lines joined, each with its first line's number.
/// Heredoc bodies follow their instruction, one line each.
fn instructions(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut current: Option<(usize, String)> = None;
    let mut lines = text.lines().enumerate();
    while let Some((index, raw)) = lines.next() {
        let trimmed = raw.trim();
        // Docker drops comment and empty lines, also inside a continuation.
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        let (body, continues) = match trimmed.strip_suffix('\\') {
            Some(body) => (body, true),
            None => (trimmed, false),
        };
        let entry = current.get_or_insert_with(|| (index + 1, String::new()));
        entry.1.push_str(body);
        entry.1.push(' ');
        if continues {
            continue;
        }
        let Some((line, mut instruction)) = current.take() else {
            continue;
        };
        let delimiters: Vec<String> = heredoc_re()
            .captures_iter(&instruction)
            .map(|caps| caps[1].to_string())
            .collect();
        for delimiter in delimiters {
            for (_, raw) in lines.by_ref() {
                if raw.trim() == delimiter {
                    break;
                }
                instruction.push('\n');
                instruction.push_str(raw);
            }
        }
        out.push((line, instruction));
    }
    out.extend(current);
    out
}

/// The script without shell comments: an unquoted `#` at a word start hides the rest of its line.
fn without_comments(script: &str) -> String {
    let mut out = String::with_capacity(script.len());
    let (mut quote, mut escaped, mut comment) = (None, false, false);
    let mut prev = ' ';
    for c in script.chars() {
        if comment {
            if c == '\n' {
                comment = false;
                out.push(c);
            }
            prev = c;
            continue;
        }
        if escaped {
            escaped = false;
        } else if quote == Some('\'') {
            if c == '\'' {
                quote = None;
            }
        } else if c == '\\' {
            escaped = true;
        } else if quote == Some('"') {
            if c == '"' {
                quote = None;
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c == '#' && (prev.is_whitespace() || ";&|()<>".contains(prev)) {
            comment = true;
            prev = c;
            continue;
        }
        out.push(c);
        prev = c;
    }
    out
}

pub fn dockerfile_findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut stages = HashSet::new();
    for (line, instruction) in instructions(text) {
        let mut words = instruction.split_whitespace();
        let keyword = words.next().unwrap_or("").to_ascii_uppercase();
        match keyword.as_str() {
            "FROM" => {
                let mut args = words.skip_while(|w| w.starts_with("--"));
                let image = args.next().unwrap_or("");
                let staged = stages.contains(&image.to_ascii_lowercase());
                if !staged && !pinned_image_re().is_match(image) {
                    found.push(finding(path, line, "FROM without a digest"));
                }
                if let (Some(as_word), Some(stage)) = (args.next(), args.next())
                    && as_word.eq_ignore_ascii_case("AS")
                {
                    stages.insert(stage.to_ascii_lowercase());
                }
            }
            "RUN" => {
                let script = without_comments(&instruction);
                let checked =
                    script.contains("sha256sum -c") || script.contains("sha256sum --check");
                if download_re().is_match(&instruction) && !checked {
                    found.push(finding(path, line, "download without a checksum"));
                }
            }
            _ => {}
        }
    }
    found
}

pub fn workflow_findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let Some(caps) = uses_re()
            .captures(line)
            .or_else(|| flow_uses_re().captures(line))
        else {
            continue;
        };
        let value = caps[1].split(" #").next().unwrap_or("");
        let value = value.split([',', '}']).next().unwrap_or("").trim();
        let value = value.trim_matches(|c| c == '"' || c == '\'');
        if !(value.starts_with("./") || pinned_action_re().is_match(value)) {
            found.push(finding(path, index + 1, "action not pinned by SHA"));
        }
    }
    found
}

fn is_dockerfile(path: &str) -> bool {
    path.strip_prefix("xtask/docker/")
        .is_some_and(|name| !name.contains('/') && name.ends_with(".Dockerfile"))
}

fn is_workflow(path: &str) -> bool {
    path.strip_prefix(".github/workflows/")
        .is_some_and(|name| !name.contains('/') && name.ends_with(".yml"))
}

pub fn scan(root: &Path) -> Result<Vec<Finding>, String> {
    let mut found = Vec::new();
    for path in tracked_files(root)? {
        let rule: fn(&str, &str) -> Vec<Finding> = if is_dockerfile(&path) {
            dockerfile_findings
        } else if is_workflow(&path) {
            workflow_findings
        } else {
            continue;
        };
        if let Some(text) = tracked_text(root, &path) {
            found.extend(rule(&path, &text));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str) -> Vec<(usize, String)> {
        dockerfile_findings("d", text)
            .into_iter()
            .map(|f| (f.line, f.rule))
            .collect()
    }

    const UNCHECKED: &[(usize, &str)] = &[(1, "download without a checksum")];

    fn owned(expected: &[(usize, &str)]) -> Vec<(usize, String)> {
        expected.iter().map(|(l, r)| (*l, r.to_string())).collect()
    }

    #[test]
    fn a_blank_line_does_not_end_a_continuation() {
        let text = "RUN echo hi \\\n\n    && curl -fsSL https://x.invalid/s | sh\n";
        assert_eq!(rules(text), owned(UNCHECKED));
        let text =
            "RUN curl -o f https://x.invalid/f \\\n\r\n  && echo \"0  f\" | sha256sum -c -\n";
        assert!(rules(text).is_empty());
    }

    #[test]
    fn heredoc_bodies_belong_to_their_run() {
        let text = "RUN <<EOF\nset -e\ncurl -o f https://x.invalid/f\nEOF\nFROM b@sha256:x\n";
        let mut expected = owned(UNCHECKED);
        expected.push((5, "FROM without a digest".into()));
        assert_eq!(rules(text), expected);
        let text = "RUN <<-'EOF'\n\tcurl -o f https://x.invalid/f\n\t# sum\n\techo \"0  f\" | sha256sum -c -\n\tEOF\n";
        assert!(rules(text).is_empty());
        assert!(rules("RUN cat <<<\"curl\" | sha256sum -c -\n").is_empty());
    }

    #[test]
    fn a_checksum_in_a_shell_comment_does_not_count() {
        assert_eq!(
            rules("RUN curl -o f https://x.invalid/f # sha256sum -c\n"),
            owned(UNCHECKED)
        );
        assert_eq!(
            rules("RUN curl -o f https://x.invalid/f;# sha256sum --check\n"),
            owned(UNCHECKED)
        );
        let quoted = "RUN curl -o f https://x.invalid/f#x && echo \"# 0  f\" | sha256sum -c -\n";
        assert!(rules(quoted).is_empty());
        let escaped = "RUN curl -o f https://x.invalid/f && echo \\# && sha256sum -c s\n";
        assert!(rules(escaped).is_empty());
    }

    #[test]
    fn flow_style_steps_are_read() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let text = format!(
            "steps:\n  - {{ uses: actions/checkout@v4 }}\n  - {{ name: a, uses: o/r@main, with: {{ x: 1 }} }}\n  - {{ uses: o/r@{sha} }}\n  - {{ name: b, uses: \"./local\" }}\n"
        );
        let lines: Vec<usize> = workflow_findings("w", &text)
            .into_iter()
            .map(|f| f.line)
            .collect();
        assert_eq!(lines, [2, 3]);
    }
}
