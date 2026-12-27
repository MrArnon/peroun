use std::fs;
use std::path::Path;

const IF_TAG: &str = "if: startsWith(github.ref, 'refs/tags/v')";

fn workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    fs::read_to_string(path).unwrap().replace('\r', "")
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_content(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && !t.starts_with('#')
}

fn key(line: &str) -> &str {
    let t = line.trim_start();
    t.strip_prefix("- ").unwrap_or(t).trim_start()
}

/// The line at `at` and the lines after it that are indented more than it.
fn block<'a>(lines: &[&'a str], at: usize) -> Vec<&'a str> {
    let own = indent(lines[at]);
    let mut out = vec![lines[at]];
    for line in &lines[at + 1..] {
        if is_content(line) && indent(line) <= own {
            break;
        }
        out.push(line);
    }
    out
}

/// The value of `name:` in `lines`: what follows it on its line and its more-indented lines.
fn value(lines: &[&str], name: &str) -> Option<String> {
    let prefix = format!("{name}:");
    let at = lines.iter().position(|l| key(l).starts_with(&prefix))?;
    let mut text = block(lines, at).join("\n");
    let start = text.find(&prefix).unwrap() + prefix.len();
    text.replace_range(..start, "");
    Some(text)
}

/// The matrix item (from its `- ` line) holding the line at `at`.
fn item<'a>(lines: &[&'a str], at: usize) -> Vec<&'a str> {
    let start = (0..=at)
        .rev()
        .find(|&i| lines[i].trim_start().starts_with("- "))
        .unwrap();
    let own = indent(lines[start]);
    let mut out = vec![lines[start]];
    for line in &lines[start + 1..] {
        if is_content(line) && indent(line) <= own {
            break;
        }
        out.push(line);
    }
    out
}

fn is_hex40(s: &str) -> bool {
    s.len() >= 40
        && s.as_bytes()[..40]
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
        && !s.as_bytes().get(40).is_some_and(u8::is_ascii_hexdigit)
}

fn is_if_tag(line: &str) -> bool {
    key(line).trim_end() == IF_TAG
}

fn secret_names(line: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = line;
    while let Some(i) = rest.find("secrets.") {
        rest = &rest[i + "secrets.".len()..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            names.push(name);
        }
    }
    names
}

#[test]
fn release_workflow_shape() {
    let text = workflow();
    let lines: Vec<&str> = text.lines().collect();

    assert!(!text.contains("workflow_dispatch"));

    let on = lines
        .iter()
        .position(|l| l.trim_end() == "on:")
        .expect("on:");
    let on_block = block(&lines, on);
    let push = on_block
        .iter()
        .position(|l| key(l).trim_end() == "push:")
        .expect("push: under on:");
    let push_block = block(&on_block, push);
    let tags = value(&push_block, "tags").expect("tags under push");
    assert!(tags.contains("v*"), "tags: {tags}");
    let branches = value(&push_block, "branches").expect("branches under push");
    assert!(branches.contains("release-dry/**"), "branches: {branches}");

    let arm = lines
        .iter()
        .position(|l| key(l).trim_end() == "os: ubuntu-22.04-arm")
        .expect("a row on ubuntu-22.04-arm");
    let row = item(&lines, arm);
    assert!(
        row.iter().any(|l| l.contains("aarch64-unknown-linux-gnu")),
        "{row:?}"
    );
    let files = value(&row, "files").expect("the arm64 row's files");
    assert!(files.contains("Peroun_{v}_arm64.deb"), "files: {files}");

    assert!(text.contains("Check the release files"));

    let attest = "actions/attest-build-provenance@";
    let at = text.find(attest).expect(attest);
    assert!(
        is_hex40(&text[at + attest.len()..]),
        "{attest} needs a full SHA"
    );

    let release = lines
        .iter()
        .position(|l| l.trim_end() == "  release:")
        .expect("the release job");
    let release_offset: usize = lines[..release].iter().map(|l| l.len() + 1).sum();
    assert!(
        lines.iter().any(|l| l.trim_end() == "permissions: {}"),
        "no top-level permissions: {{}}"
    );
    for permission in ["id-token: write", "attestations: write", "contents: write"] {
        assert_eq!(text.matches(permission).count(), 1, "{permission}");
        assert!(
            text.find(permission).unwrap() > release_offset,
            "{permission}"
        );
    }

    assert_eq!(
        lines[release + 1..].iter().filter(|l| is_if_tag(l)).count(),
        1
    );
    let job = block(&lines, release);
    let runs_on = job
        .iter()
        .find(|l| key(l).starts_with("runs-on:"))
        .expect("the release job's runs-on");
    assert!(
        job.iter()
            .any(|l| is_if_tag(l) && indent(l) == indent(runs_on)),
        "the release job's tag condition is not at job level"
    );
    assert_eq!(text.matches("actions/upload-artifact@").count(), 1);
    let upload = lines
        .iter()
        .position(|l| l.contains("actions/upload-artifact@"))
        .unwrap();
    let near = &lines[upload.saturating_sub(4)..(upload + 5).min(lines.len())];
    assert_eq!(near.iter().filter(|l| is_if_tag(l)).count(), 1, "{near:?}");

    assert!(text.contains("No signing secrets: the Windows build stays unsigned."));

    for line in &lines {
        for name in secret_names(line) {
            assert_eq!(
                line.trim(),
                format!("{name}: ${{{{ secrets.{name} }}}}"),
                "a secret outside an env: line"
            );
        }
    }
}
