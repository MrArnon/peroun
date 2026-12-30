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

/// The job named `name` under `jobs:`.
fn job<'a>(lines: &[&'a str], name: &str) -> Vec<&'a str> {
    let at = lines
        .iter()
        .position(|l| l.trim_end() == format!("  {name}:"))
        .unwrap_or_else(|| panic!("the {name} job"));
    block(lines, at)
}

/// The step holding the first line that contains `needle`, and where it starts in `lines`.
fn step<'a>(lines: &[&'a str], needle: &str) -> (usize, Vec<&'a str>) {
    let at = lines
        .iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("a step with {needle}"));
    let start = (0..=at)
        .rev()
        .find(|&i| lines[i].trim_start().starts_with("- "))
        .unwrap();
    (start, item(lines, at))
}

#[test]
fn release_workflow_marks_off_main_tags_prerelease() {
    let text = workflow();
    let lines: Vec<&str> = text.lines().collect();
    let release = job(&lines, "release");

    let (_, checkout) = step(&release, "actions/checkout@");
    assert!(
        checkout
            .iter()
            .any(|l| key(l).trim_end() == "fetch-depth: 0"),
        "{checkout:?}"
    );

    let (create_at, create) = step(&release, "gh release create");
    let (fetch_at, fetch) = step(&release, "git fetch");
    let fetch = fetch.join("\n");
    assert!(fetch.contains("origin main"), "{fetch}");
    assert!(
        fetch_at < create_at,
        "main is fetched before the release is created"
    );

    let check = "if ! git merge-base --is-ancestor \"$GITHUB_SHA\" origin/main";
    let from = create
        .iter()
        .position(|l| l.trim() == format!("{check}; then"))
        .unwrap_or_else(|| panic!("{create:?}"));
    let branch: Vec<&str> = create[from + 1..]
        .iter()
        .take_while(|l| l.trim() != "fi")
        .copied()
        .collect();
    let branch = branch.join("\n");
    for flag in ["--prerelease", "--latest=false"] {
        assert!(
            branch.contains(flag),
            "{flag} on the off-main branch: {branch}"
        );
    }
    let create = create.join("\n");
    let after = &create[create.find("gh release create").unwrap()..];
    assert!(after.contains("\"${flags[@]}\""), "{after}");
}

#[test]
fn release_workflow_checks_the_windows_installer() {
    let text = workflow();
    let lines: Vec<&str> = text.lines().collect();
    let build = job(&lines, "build");

    let (built_at, _) = step(&build, "npx --no-install tauri build");
    let (check_at, check) = step(&build, "APP_ASSOCIATE");
    assert!(built_at < check_at, "the check runs after the build");
    assert!(
        check
            .iter()
            .any(|l| key(l).trim_end() == "if: runner.os == 'Windows'"),
        "{check:?}"
    );
    let check = check.join("\n");
    assert!(
        !check.contains("refs/tags"),
        "the dry run checks it too: {check}"
    );
    assert!(!check.contains("github.ref"), "{check}");
    for needle in [
        "installer.nsi",
        "release/nsis/",
        "app/src-tauri/windows/open-with.nsh",
        r"Software\Classes\.",
        "::error",
    ] {
        assert!(check.contains(needle), "{needle}: {check}");
    }
}

fn latest_workflow() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/latest.yml");
    fs::read_to_string(path).unwrap().replace('\r', "")
}

/// The keys one level under the line at `at`.
fn children<'a>(lines: &[&'a str], at: usize) -> Vec<&'a str> {
    let inner = block(lines, at);
    let Some(own) = inner[1..].iter().find(|l| is_content(l)).map(|l| indent(l)) else {
        return Vec::new();
    };
    inner[1..]
        .iter()
        .filter(|l| is_content(l) && indent(l) == own)
        .map(|l| key(l).split(':').next().unwrap_or_default().trim())
        .collect()
}

/// `owner/repo` and the pinned ref of every `uses:` line.
fn pins(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| key(l).strip_prefix("uses:"))
        .map(|u| {
            let u = u.trim();
            let (name, rest) = u.split_once('@').unwrap_or((u, ""));
            (name.to_string(), rest.to_string())
        })
        .collect()
}

/// Every `gh <command> <subcommand>` in the run scripts.
fn gh_calls(text: &str) -> Vec<(String, String)> {
    let re = regex::Regex::new(r"(?m)(?:^|[\s;|&(`$])gh\s+([a-z-]+)\s+([a-z-]+)").unwrap();
    re.captures_iter(text)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect()
}

#[test]
fn latest_job_shape() {
    let text = latest_workflow();
    let lines: Vec<&str> = text.lines().collect();

    let on = lines
        .iter()
        .position(|l| l.trim_end() == "on:")
        .expect("on:");
    let mut triggers = children(&lines, on);
    triggers.sort_unstable();
    assert_eq!(triggers, ["push", "workflow_dispatch"]);
    let on_block = block(&lines, on);
    let push = on_block
        .iter()
        .position(|l| key(l).trim_end() == "push:")
        .unwrap();
    let push_block = block(&on_block, push);
    assert_eq!(children(&on_block, push), ["branches"]);
    let branches = value(&push_block, "branches").unwrap();
    let branches: Vec<&str> = branches
        .trim()
        .trim_matches(['[', ']'])
        .split(',')
        .map(|b| b.trim().trim_matches('"'))
        .collect();
    assert_eq!(branches, ["main", "release/**"]);

    assert!(
        lines.contains(&"permissions: {}"),
        "no top-level permissions: {{}}"
    );
    let concurrency = lines
        .iter()
        .position(|l| *l == "concurrency:")
        .expect("a concurrency group");
    assert!(value(&block(&lines, concurrency), "group").is_some_and(|g| !g.trim().is_empty()));

    let jobs = lines.iter().position(|l| *l == "jobs:").expect("jobs:");
    assert_eq!(children(&lines, jobs), ["mark-latest"]);
    let mark = job(&lines, "mark-latest");
    let perms = mark
        .iter()
        .position(|l| key(l).trim_end() == "permissions:")
        .expect("the job's permissions");
    let perms_block = block(&mark, perms);
    let granted: Vec<&str> = perms_block[1..]
        .iter()
        .filter(|l| is_content(l))
        .map(|l| l.trim())
        .collect();
    assert_eq!(granted, ["contents: write"]);
    assert_eq!(text.matches(": write").count(), 1);

    let released = workflow();
    let release_pins = pins(&released);
    let latest_pins = pins(&text);
    assert!(!latest_pins.is_empty());
    for (name, pin) in &latest_pins {
        assert!(is_hex40(pin), "{name}@{pin} needs a full SHA");
        for (other, other_pin) in &release_pins {
            if other == name {
                assert_eq!(
                    &pin[..40],
                    &other_pin[..40],
                    "{name}: pinned as release.yml pins it"
                );
            }
        }
    }

    let (_, checkout) = step(&mark, "actions/checkout@");
    for setting in ["fetch-depth: 0", "persist-credentials: false"] {
        assert!(
            checkout.iter().any(|l| key(l).trim_end() == setting),
            "{setting}: {checkout:?}"
        );
    }
    let (main_at, _) = step(&mark, "git fetch --no-tags origin main");
    let (tags_at, _) = step(&mark, "--tags origin");
    let (choose_at, choose) = step(&mark, "xtask mark-latest");
    let (edit_at, edit) = step(&mark, "gh release edit");
    assert!(
        main_at < choose_at && tags_at < choose_at,
        "fetch before the choice"
    );
    assert!(choose_at < edit_at, "the choice before the edit");
    let choose = choose.join("\n");
    for flag in [
        "--releases",
        "--latest",
        "--ancestors",
        "--changelog-version",
    ] {
        assert!(choose.contains(flag), "{flag}: {choose}");
    }
    assert!(!choose.contains("GH_TOKEN"), "{choose}");
    let edit = edit.join("\n");
    assert_eq!(text.matches("gh release edit").count(), 1);
    assert!(
        edit.contains("if: steps."),
        "the edit runs only on a choice: {edit}"
    );
    assert!(edit.contains("^v[0-9]+\\.[0-9]+\\.[0-9]+$"), "{edit}");
    let call = edit
        .lines()
        .find(|l| l.contains("gh release edit"))
        .unwrap();
    assert!(
        call.contains("gh release edit \"$"),
        "the tag is quoted: {call}"
    );
    assert!(call.contains("--prerelease=false --latest"), "{call}");

    for (command, sub) in gh_calls(&text) {
        assert!(
            command == "release" && (sub == "list" || sub == "edit"),
            "gh {command} {sub}"
        );
    }
    assert!(!text.contains("secrets."));
    let mut edit_has_token = false;
    for (at, line) in mark.iter().enumerate() {
        if !line.contains("github.token") {
            continue;
        }
        assert_eq!(line.trim(), "GH_TOKEN: ${{ github.token }}");
        let holder = item(&mark, at).join("\n");
        assert!(
            holder.contains("gh release "),
            "a token on a step without gh: {holder}"
        );
        edit_has_token |= holder.contains("gh release edit");
    }
    assert!(edit_has_token, "the edit step carries the token");
    assert!(
        !lines[..jobs].join("\n").contains("github.token"),
        "a token outside the steps"
    );

    let release_lines: Vec<&str> = released.lines().collect();
    assert_eq!(released.matches("actions: write").count(), 1);
    let release_job = job(&release_lines, "release");
    let release_perms = release_job
        .iter()
        .position(|l| key(l).trim_end() == "permissions:")
        .unwrap();
    assert!(
        block(&release_job, release_perms)
            .iter()
            .any(|l| l.trim() == "actions: write"),
        "actions: write on the publish job"
    );
    assert!(!job(&release_lines, "build").join("\n").contains("actions:"));
    let (dispatch_at, dispatch) = step(&release_job, "gh workflow run latest.yml");
    let (create_at, _) = step(&release_job, "gh release create");
    assert!(create_at < dispatch_at, "the dispatch after the release");
    let dispatch = dispatch.join("\n");
    assert!(dispatch.contains("--ref main"), "{dispatch}");
    assert!(
        dispatch.contains("GH_TOKEN: ${{ github.token }}"),
        "{dispatch}"
    );
    let later_steps = release_job[dispatch_at + 1..]
        .iter()
        .filter(|l| {
            l.trim_start().starts_with("- ") && indent(l) == indent(release_job[dispatch_at])
        })
        .count();
    assert_eq!(later_steps, 0, "the dispatch ends the publish job");
}

#[test]
fn portable_archive_holds_every_bundled_helper() {
    let conf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/src-tauri/tauri.release.conf.json");
    let conf: serde_json::Value = serde_json::from_str(&fs::read_to_string(conf).unwrap()).unwrap();
    let bins: Vec<&str> = conf["bundle"]["externalBin"]
        .as_array()
        .expect("externalBin")
        .iter()
        .map(|v| v.as_str().unwrap().rsplit('/').next().unwrap())
        .collect();
    assert!(!bins.is_empty());

    let text = workflow();
    let lines: Vec<&str> = text.lines().collect();
    let build = job(&lines, "build");
    let (_, portable) = step(&build, "Make the portable Windows archive");
    let portable = portable.join("\n");
    for bin in bins {
        let copy =
            format!("Copy-Item \"target/bundle-prep/{bin}-$env:TARGETS.exe\" \"$stage/{bin}.exe\"");
        assert!(
            portable.contains(&copy),
            "{bin} in the portable archive: {portable}"
        );
    }
}
