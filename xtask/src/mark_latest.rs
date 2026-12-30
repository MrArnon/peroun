//! Which published pre-release on `main` to mark as the latest release.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::Value;

type Version = (u64, u64, u64);

/// The `vX.Y.Z` tag's version; anything else (suffixes, other names) is `None`.
fn version(tag: &str) -> Option<Version> {
    let mut parts = tag.strip_prefix('v')?.split('.');
    let mut next = || {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse::<u64>().ok()
    };
    let v = (next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

fn plain_version(text: &str) -> Option<Version> {
    version(&format!("v{text}"))
}

/// The tag to mark (if any) and the warnings to show.
pub fn choose(
    releases: &str,
    latest: &str,
    ancestors: &str,
    changelog_version: &str,
) -> Result<(Option<String>, Vec<String>), String> {
    let list: Value =
        serde_json::from_str(releases).map_err(|e| format!("the releases list: {e}"))?;
    let list = list
        .as_array()
        .ok_or("the releases list is not a JSON array")?;
    let current = match latest.trim() {
        "none" | "" => None,
        tag => {
            Some(version(tag).ok_or_else(|| format!("the latest release {tag:?} is not vX.Y.Z"))?)
        }
    };
    let on_main: HashSet<&str> = ancestors.lines().map(str::trim).collect();
    let head = match changelog_version.trim() {
        "none" | "" => None,
        v => Some(
            plain_version(v).ok_or_else(|| format!("the changelog version {v:?} is not X.Y.Z"))?,
        ),
    };

    let mut best: Option<(Version, &str)> = None;
    let mut warnings = Vec::new();
    for release in list {
        let tag = release["tagName"].as_str().unwrap_or_default();
        let draft = release["isDraft"].as_bool().unwrap_or(true);
        let prerelease = release["isPrerelease"].as_bool().unwrap_or(false);
        let Some(v) = version(tag) else { continue };
        if draft || !prerelease {
            continue;
        }
        if !on_main.contains(tag) {
            if head == Some(v) {
                warnings.push(format!(
                    "{tag} is a pre-release at the version of main's changelog, but its tag is \
                     not on main (a squash or rebase merge?); it is not marked latest"
                ));
            }
            continue;
        }
        if best.is_none_or(|(b, _)| v > b) {
            best = Some((v, tag));
        }
    }
    let mark = best
        .filter(|(v, _)| current.is_none_or(|c| *v > c))
        .map(|(_, tag)| tag.to_string());
    Ok((mark, warnings))
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(Path::new(path)).map_err(|e| format!("{path}: {e}"))
}

/// `mark-latest --releases <file> --latest <tag|none> --ancestors <file> --changelog-version <v>`
pub fn run(args: &[&str]) -> Result<(), String> {
    let mut releases = None;
    let mut latest = None;
    let mut ancestors = None;
    let mut changelog = None;
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let slot = match *flag {
            "--releases" => &mut releases,
            "--latest" => &mut latest,
            "--ancestors" => &mut ancestors,
            "--changelog-version" => &mut changelog,
            other => return Err(format!("mark-latest: unknown argument {other:?}")),
        };
        *slot = Some(
            *rest
                .next()
                .ok_or_else(|| format!("mark-latest: {flag} needs a value"))?,
        );
    }
    let missing = |name: &str| format!("mark-latest: {name} is required");
    let releases = read(releases.ok_or_else(|| missing("--releases"))?)?;
    let ancestors = read(ancestors.ok_or_else(|| missing("--ancestors"))?)?;
    let (mark, warnings) = choose(
        &releases,
        latest.ok_or_else(|| missing("--latest"))?,
        &ancestors,
        changelog.ok_or_else(|| missing("--changelog-version"))?,
    )?;
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
    if let Some(tag) = mark {
        println!("{tag}");
    }
    Ok(())
}
