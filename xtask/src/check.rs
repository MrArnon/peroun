use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::budget;
use crate::licenses;
use crate::references::{self, Finding};
use crate::tasks::{PROGRESS_END, PROGRESS_START, load_tasks, render_progress, splice_progress};

pub const COVERAGE_FLOOR: f64 = 80.0;
pub const JS_BUDGET_KB: u32 = 170;
pub const CSS_BUDGET_KB: u32 = 20;
pub const LAZY_BUDGETS_DIR: &str = "app/ui/lazy-chunks.d";

pub enum Outcome {
    Pass,
    Skipped(String),
    Fail(String),
}

struct Step {
    name: &'static str,
    fast: bool,
    run: fn(&Path) -> Outcome,
}

const STEPS: &[Step] = &[
    Step {
        name: "taplo",
        fast: true,
        run: taplo,
    },
    Step {
        name: "rustfmt",
        fast: true,
        run: rustfmt,
    },
    Step {
        name: "Biome",
        fast: true,
        run: biome,
    },
    Step {
        name: "markdownlint",
        fast: true,
        run: markdownlint,
    },
    Step {
        name: "typos",
        fast: true,
        run: typos,
    },
    Step {
        name: "actionlint",
        fast: false,
        run: actionlint,
    },
    Step {
        name: "tasks",
        fast: true,
        run: tasks_step,
    },
    Step {
        name: "clippy",
        fast: false,
        run: clippy,
    },
    Step {
        name: "cargo-machete",
        fast: false,
        run: machete,
    },
    Step {
        name: "nextest",
        fast: false,
        run: nextest,
    },
    Step {
        name: "Vitest",
        fast: false,
        run: vitest,
    },
    Step {
        name: "tsc",
        fast: false,
        run: tsc,
    },
    Step {
        name: "bundle budget",
        fast: false,
        run: bundle_budget,
    },
    Step {
        name: "cargo-deny",
        fast: false,
        run: cargo_deny,
    },
    Step {
        name: "license lists",
        fast: false,
        run: license_lists,
    },
    Step {
        name: "npm licenses",
        fast: false,
        run: npm_licenses,
    },
    Step {
        name: "notices",
        fast: false,
        run: notices_step,
    },
    Step {
        name: "references",
        fast: true,
        run: references_step,
    },
    Step {
        name: "agent tests",
        fast: true,
        run: |root| match crate::agent_tests::check(root) {
            Ok(()) => Outcome::Pass,
            Err(msg) => Outcome::Fail(msg),
        },
    },
    Step {
        name: "image pins",
        fast: true,
        run: |root| findings_step(crate::pins::scan(root)),
    },
    Step {
        name: "unsafe code",
        fast: true,
        run: |root| findings_step(crate::unsafe_code::scan(root)),
    },
    Step {
        name: "brand files",
        fast: true,
        run: |root| findings_step(crate::brand::scan(root)),
    },
    Step {
        name: "coverage",
        fast: false,
        run: coverage,
    },
];

/// The names of the steps a run with this flag runs, in order.
pub fn step_names(fast: bool) -> Vec<&'static str> {
    STEPS
        .iter()
        .filter(|s| s.fast || !fast)
        .map(|s| s.name)
        .collect()
}

/// Runs the gate; returns the name of the first failing step.
pub fn run_check(root: &Path, fast: bool) -> Result<(), &'static str> {
    let started = Instant::now();
    for step in STEPS.iter().filter(|s| s.fast || !fast) {
        println!("==> {}", step.name);
        let t = Instant::now();
        match (step.run)(root) {
            Outcome::Pass => println!("    {}: ok ({:.1}s)", step.name, t.elapsed().as_secs_f64()),
            Outcome::Skipped(why) => println!("    {}: skipped ({why})", step.name),
            Outcome::Fail(msg) => {
                eprintln!("\nFAIL: {}: {msg}", step.name);
                return Err(step.name);
            }
        }
    }
    let profile = if fast { "check --fast" } else { "check" };
    println!(
        "\n{profile}: all steps passed in {:.1}s",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

/// A program name that `Command` can start on every OS (npm is a `.cmd` shim on Windows).
pub fn program(name: &str) -> String {
    if cfg!(windows) && matches!(name, "npm" | "npx") {
        format!("{name}.cmd")
    } else {
        name.to_string()
    }
}

pub fn cmd(root: &Path, name: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program(name));
    c.args(args).current_dir(root);
    // `cargo run` exports the xtask package's own metadata; tools such as cargo-machete
    // misread it as their own invocation context.
    for (key, _) in std::env::vars_os() {
        let key_str = key.to_string_lossy();
        if key_str.starts_with("CARGO_PKG_")
            || key_str.starts_with("CARGO_MANIFEST_")
            || matches!(
                key_str.as_ref(),
                "CARGO_CRATE_NAME" | "CARGO_BIN_NAME" | "CARGO_PRIMARY_PACKAGE"
            )
        {
            c.env_remove(&key);
        }
    }
    c
}

pub fn run(c: &mut Command) -> Outcome {
    let shown = describe(c);
    match c.status() {
        Ok(s) if s.success() => Outcome::Pass,
        Ok(s) => Outcome::Fail(format!("`{shown}` exited with {s}")),
        Err(e) => Outcome::Fail(format!(
            "could not start `{shown}`: {e}; run `cargo xtask prereqs`"
        )),
    }
}

fn describe(c: &Command) -> String {
    let mut parts = vec![c.get_program().to_string_lossy().into_owned()];
    parts.extend(c.get_args().map(|a| a.to_string_lossy().into_owned()));
    parts.join(" ")
}

fn npm_ready(root: &Path) -> Result<(), Outcome> {
    if root.join("node_modules").is_dir() {
        Ok(())
    } else {
        Err(Outcome::Fail(
            "node_modules is missing; run `npm ci` in the repository root".into(),
        ))
    }
}

fn npm_script(root: &Path, script: &str, workspace: Option<&str>) -> Outcome {
    if let Err(o) = npm_ready(root) {
        return o;
    }
    let mut args = vec!["run", "--silent", script];
    if let Some(ws) = workspace {
        args.extend(["--workspace", ws]);
    }
    run(&mut cmd(root, "npm", &args))
}

fn ui_exists(root: &Path) -> bool {
    root.join("app/ui/package.json").is_file()
}

fn sidecar_exists(root: &Path) -> bool {
    root.join("sidecar/package.json").is_file()
}

pub fn crate_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root.join("crates"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("Cargo.toml").is_file())
        .collect();
    dirs.sort();
    dirs
}

fn taplo(root: &Path) -> Outcome {
    let taplo = |args: &[&str]| {
        let mut c = cmd(root, "taplo", args);
        c.env("RUST_LOG", "warn");
        run(&mut c)
    };
    match taplo(&["fmt", "--check"]) {
        Outcome::Pass => taplo(&["lint"]),
        other => other,
    }
}

fn rustfmt(root: &Path) -> Outcome {
    run(&mut cmd(root, "cargo", &["fmt", "--all", "--check"]))
}

fn biome(root: &Path) -> Outcome {
    npm_script(root, "biome", None)
}

fn markdownlint(root: &Path) -> Outcome {
    npm_script(root, "markdownlint", None)
}

fn typos(root: &Path) -> Outcome {
    run(&mut cmd(root, "typos", &[]))
}

fn actionlint(root: &Path) -> Outcome {
    if !root.join(".github/workflows").is_dir() {
        return Outcome::Skipped("no .github/workflows".into());
    }
    run(&mut cmd(root, "actionlint", &[]))
}

fn tasks_step(root: &Path) -> Outcome {
    let dir = root.join("docs/tasks");
    let tasks = match load_tasks(&dir) {
        Ok(t) => t,
        Err(errors) => {
            let list: Vec<String> = errors.iter().map(|e| format!("  - {e}")).collect();
            return Outcome::Fail(format!("invalid task files:\n{}", list.join("\n")));
        }
    };
    let readme = dir.join("README.md");
    let text = match fs::read_to_string(&readme) {
        Ok(t) => t.replace("\r\n", "\n"),
        Err(e) => return Outcome::Fail(format!("{}: {e}", readme.display())),
    };
    match splice_progress(&text, &render_progress(&tasks)) {
        None => Outcome::Fail(format!(
            "{} lacks the {PROGRESS_START} / {PROGRESS_END} markers",
            readme.display()
        )),
        Some(expected) if expected != text => Outcome::Fail(
            "the progress table in docs/tasks/README.md is stale; run `cargo xtask tasks`".into(),
        ),
        Some(_) => Outcome::Pass,
    }
}

fn clippy(root: &Path) -> Outcome {
    run(&mut cmd(
        root,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    ))
}

fn machete(root: &Path) -> Outcome {
    run(&mut cmd(root, "cargo", &["machete"]))
}

/// The variables a test suite gets so no test reads or writes the owner's home: each names
/// `<root>/target/test-home/<pid>`. The tool homes are left to the parent's environment.
pub fn test_home_env(root: &Path, pid: u32) -> Vec<(&'static str, PathBuf)> {
    let folder = root.join("target").join("test-home").join(pid.to_string());
    [
        "HOME",
        "USERPROFILE",
        "CLAUDE_CONFIG_DIR",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
        "XDG_STATE_HOME",
        "APPDATA",
        "LOCALAPPDATA",
    ]
    .into_iter()
    .map(|name| (name, folder.clone()))
    .chain(
        OTHER_AGENT_VARS
            .into_iter()
            .map(|name| (name, folder.join("other-agents").join(name))),
    )
    .collect()
}

// Other agents read their homes, system files and config file from these; a test never sees the
// real ones.
const OTHER_AGENT_VARS: [&str; 11] = [
    "CODEX_HOME",
    "COPILOT_HOME",
    "VIBE_HOME",
    "OPENCODE_CONFIG",
    "GEMINI_CLI_HOME",
    "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
    "GEMINI_CLI_SYSTEM_DEFAULTS_PATH",
    "QWEN_HOME",
    "QWEN_CODE_SYSTEM_SETTINGS_PATH",
    "QWEN_CODE_SYSTEM_DEFAULTS_PATH",
    "KIMI_CODE_HOME",
];

/// Runs `c` with the test home: the folder made empty first and removed after.
fn with_test_home(root: &Path, c: &mut Command) -> Outcome {
    let vars = test_home_env(root, std::process::id());
    let Some((_, folder)) = vars.first() else {
        return run(c);
    };
    let _ = fs::remove_dir_all(folder);
    if let Err(e) = fs::create_dir_all(folder) {
        return Outcome::Fail(format!("cannot make {}: {e}", folder.display()));
    }
    keep_tool_homes(c);
    c.envs(vars.iter().map(|(name, value)| (*name, value)));
    let outcome = run(c);
    let _ = fs::remove_dir_all(folder);
    outcome
}

// Tools that find their homes from HOME would look in the test home; they keep the real ones.
fn keep_tool_homes(c: &mut Command) {
    // cargo and rustup take their default home from USERPROFILE on Windows.
    let real =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    for (name, under) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
        if std::env::var_os(name).is_none()
            && let Some(home) = &real
        {
            c.env(name, home.join(under));
        }
    }
}

/// The gate's two test runs: the workspace without the reader, so the app's tests build
/// `peroun-tables` without Parquet, then the reader and the tables crate with it.
pub fn nextest_invocations() -> [Vec<&'static str>; 2] {
    [
        vec![
            "nextest",
            "run",
            "--workspace",
            "--exclude",
            "peroun-reader",
            "--locked",
            "--no-tests=pass",
        ],
        vec![
            "nextest",
            "run",
            "-p",
            "peroun-reader",
            "-p",
            "peroun-tables",
            "--locked",
            "--no-tests=pass",
        ],
    ]
}

fn nextest(root: &Path) -> Outcome {
    let programs = match test_programs(root) {
        Ok(p) => p,
        Err(o) => return o,
    };
    let runs = match checked_invocations(root, nextest_invocations()) {
        Ok(r) => r,
        Err(o) => return o,
    };
    for args in &runs {
        let mut c = cmd(root, "cargo", args);
        c.envs(programs.iter().map(|(k, v)| (*k, v)));
        if let Outcome::Fail(msg) = with_test_home(root, &mut c) {
            return Outcome::Fail(msg);
        }
    }
    page_policy_run(root)
}

// Only a page the framework embeds and marks is served with a policy, so the app builds in
// production form, with the page alone and no UI build.
fn page_policy_run(root: &Path) -> Outcome {
    // nextest refuses a filter that matches no test target, so the run waits for its file.
    if !root.join("app/src-tauri/tests/page_policy.rs").is_file() {
        println!("    page policy: no test yet");
        return Outcome::Pass;
    }
    let page = root
        .join("app/ui/index.html")
        .to_string_lossy()
        .into_owned();
    let config = serde_json::json!({ "build": { "frontendDist": [page] } }).to_string();
    let mut c = cmd(
        root,
        "cargo",
        &[
            "nextest",
            "run",
            "-p",
            "peroun",
            "--features",
            "tauri/custom-protocol",
            // The filter picks tests at run time only; this builds just the one binary.
            "--test",
            "page_policy",
            "-E",
            "binary(page_policy)",
            "--locked",
            "--no-tests=pass",
        ],
    );
    c.env("TAURI_CONFIG", config);
    with_test_home(root, &mut c)
}

/// `text` without its terminal colour codes (`ESC [ … final`), which CI asks tools for.
pub fn without_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.clone().next() == Some('[') {
                chars.next();
                for code in chars.by_ref() {
                    if ('@'..='~').contains(&code) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

// The `peroun-tables` test binaries a `cargo nextest list` names, by the part after the crate.
fn listed_binaries(list: &str) -> impl Iterator<Item = String> {
    list.lines().filter_map(|line| {
        let line = without_ansi(line);
        let id = line.split_whitespace().next()?.trim_end_matches(':');
        id.strip_prefix("peroun-tables::").map(str::to_string)
    })
}

fn is_parquet_binary(binary: &str) -> bool {
    binary.starts_with("parquet") && binary != "parquet_off"
}

/// Neither run's tests are compiled out: the first lists a `parquet_off` test and no Parquet
/// one, the second a Parquet test and no `parquet_off` one.
pub fn check_markers(first_list: &str, second_list: &str) -> Result<(), String> {
    if !listed_binaries(first_list).any(|b| b == "parquet_off") {
        return Err("the first test run lists no parquet_off test".into());
    }
    if listed_binaries(first_list).any(|b| is_parquet_binary(&b)) {
        return Err("the first test run builds peroun-tables with parquet".into());
    }
    if !listed_binaries(second_list).any(|b| is_parquet_binary(&b)) {
        return Err("the second test run lists no parquet test".into());
    }
    if listed_binaries(second_list).any(|b| b == "parquet_off") {
        return Err("the second test run builds peroun-tables without parquet".into());
    }
    Ok(())
}

/// Cargo's build folder: `CARGO_TARGET_DIR` when set, else `<root>/target`.
pub fn target_dir(root: &Path) -> PathBuf {
    target_dir_from(root, std::env::var_os("CARGO_TARGET_DIR"))
}

/// A relative `CARGO_TARGET_DIR` is under the root, where the gate starts cargo.
pub fn target_dir_from(root: &Path, set: Option<std::ffi::OsString>) -> PathBuf {
    match set {
        Some(dir) if !dir.is_empty() => root.join(dir),
        _ => root.join("target"),
    }
}

fn debug_program(root: &Path, name: &str) -> PathBuf {
    target_dir(root)
        .join("debug")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// The reader and the fakes the tests start, built before the test runs; never copied into
/// the app's folders.
fn test_programs(root: &Path) -> Result<Vec<(&'static str, PathBuf)>, Outcome> {
    let mut c = cmd(
        root,
        "cargo",
        &[
            "build",
            "--locked",
            "-p",
            "peroun-reader",
            "-p",
            "peroun-test-tools",
        ],
    );
    if let Outcome::Fail(msg) = run(&mut c) {
        return Err(Outcome::Fail(msg));
    }
    Ok(vec![
        ("PEROUN_READER", debug_program(root, "peroun-reader")),
        (
            "PEROUN_FAKE_QUERY_TOOL",
            debug_program(root, "fake-query-tool"),
        ),
    ])
}

/// A run's arguments as the `cargo nextest list` of the same tests; `list` takes no
/// `--no-tests`.
pub fn list_invocation<'a>(args: &[&'a str]) -> Vec<&'a str> {
    args.iter()
        .filter(|a| !a.starts_with("--no-tests"))
        .map(|a| if *a == "run" { "list" } else { *a })
        .collect()
}

fn listed(root: &Path, args: &[&str]) -> Result<String, String> {
    let list = list_invocation(args);
    let out = cmd(root, "cargo", &list)
        .env("CARGO_TERM_COLOR", "never")
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("could not list the tests: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`cargo {}` exited with {}",
            list.join(" "),
            out.status
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Lists both runs' tests and checks their markers.
fn checked_invocations(
    root: &Path,
    runs: [Vec<&'static str>; 2],
) -> Result<[Vec<&'static str>; 2], Outcome> {
    let first = listed(root, &runs[0]).map_err(Outcome::Fail)?;
    let second = listed(root, &runs[1]).map_err(Outcome::Fail)?;
    check_markers(&first, &second).map_err(Outcome::Fail)?;
    Ok(runs)
}

fn vitest(root: &Path) -> Outcome {
    if !ui_exists(root) && !sidecar_exists(root) {
        return Outcome::Skipped("no app/ui or sidecar".into());
    }
    for (dir, present) in [
        ("app/ui", ui_exists(root)),
        ("sidecar", sidecar_exists(root)),
    ] {
        if present && let Outcome::Fail(msg) = npm_test_run(root, dir) {
            return Outcome::Fail(format!("{dir}: {msg}"));
        }
    }
    Outcome::Pass
}

// `npm run test:run` in one workspace, with the test home.
fn npm_test_run(root: &Path, dir: &str) -> Outcome {
    if let Err(o) = npm_ready(root) {
        return o;
    }
    let mut c = cmd(
        root,
        "npm",
        &["run", "--silent", "test:run", "--workspace", dir],
    );
    with_test_home(root, &mut c)
}

fn tsc(root: &Path) -> Outcome {
    if !ui_exists(root) && !sidecar_exists(root) {
        return Outcome::Skipped("no app/ui or sidecar".into());
    }
    for (dir, present) in [
        ("app/ui", ui_exists(root)),
        ("sidecar", sidecar_exists(root)),
    ] {
        if present && let Outcome::Fail(msg) = npm_script(root, "typecheck", Some(dir)) {
            return Outcome::Fail(format!("{dir}: {msg}"));
        }
    }
    Outcome::Pass
}

fn bundle_budget(root: &Path) -> Outcome {
    if !ui_exists(root) {
        return Outcome::Skipped("no app/ui".into());
    }
    if let Err(o) = npm_ready(root) {
        return o;
    }
    let lazy = match budget::required_lazy_budgets(&root.join(LAZY_BUDGETS_DIR)) {
        Ok(lazy) => lazy,
        Err(msg) => return Outcome::Fail(msg),
    };
    let out = root.join("target/ui-dist");
    let out_arg = out.to_string_lossy().into_owned();
    let build = run(&mut cmd(
        root,
        "npx",
        &[
            "--no-install",
            "vite",
            "build",
            "app/ui",
            "--outDir",
            &out_arg,
            "--emptyOutDir",
        ],
    ));
    if !matches!(build, Outcome::Pass) {
        return build;
    }
    match budget::measure(&out).and_then(|chunks| {
        for c in chunks.iter().filter(|c| c.initial) {
            println!(
                "    {}: {:.1} KB gzip",
                c.path,
                c.gzip_bytes as f64 / 1024.0
            );
        }
        budget::check(&chunks, JS_BUDGET_KB, CSS_BUDGET_KB)?;
        let lazy: Vec<(&str, u32)> = lazy.iter().map(|(n, kb)| (n.as_str(), *kb)).collect();
        budget::check_lazy(&chunks, &lazy)
    }) {
        Ok(report) => {
            for line in report {
                println!("    {line}");
            }
            Outcome::Pass
        }
        Err(msg) => Outcome::Fail(msg),
    }
}

fn cargo_deny(root: &Path) -> Outcome {
    run(&mut cmd(root, "cargo", &["deny", "check"]))
}

fn license_lists(root: &Path) -> Outcome {
    match licenses::check_allowlists(root) {
        Ok(report) => {
            println!("{report}");
            Outcome::Pass
        }
        Err(msg) => Outcome::Fail(msg),
    }
}

fn npm_licenses(root: &Path) -> Outcome {
    if let Err(o) = npm_ready(root) {
        return o;
    }
    match licenses::check_npm(root) {
        Ok(report) => {
            println!("{report}");
            Outcome::Pass
        }
        Err(msg) => Outcome::Fail(msg),
    }
}

fn notices_step(root: &Path) -> Outcome {
    if let Err(o) = npm_ready(root) {
        return o;
    }
    match crate::notices::expected(root) {
        Ok((current, updated)) if current == updated => Outcome::Pass,
        Ok(_) => Outcome::Fail(format!(
            "{} is stale; run `cargo xtask notices`",
            crate::notices::NOTICES
        )),
        Err(msg) => Outcome::Fail(msg),
    }
}

fn references_step(root: &Path) -> Outcome {
    let words = std::env::var_os(references::PRIVATE_WORDS_VAR).filter(|v| !v.is_empty());
    match references::step(root, words.as_deref().map(Path::new)) {
        Ok(lines) => {
            for line in &lines {
                println!("    {line}");
            }
            if lines.len() > 1 {
                Outcome::Fail(format!("{} finding(s)", lines.len() - 1))
            } else {
                Outcome::Pass
            }
        }
        Err(msg) => Outcome::Fail(msg),
    }
}

fn findings_step(found: Result<Vec<Finding>, String>) -> Outcome {
    match found {
        Ok(found) if found.is_empty() => Outcome::Pass,
        Ok(found) => {
            for f in &found {
                println!("    {}:{}: {}", f.path, f.line, f.rule);
            }
            Outcome::Fail(format!("{} finding(s)", found.len()))
        }
        Err(msg) => Outcome::Fail(msg),
    }
}

fn coverage(root: &Path) -> Outcome {
    let crates = crate_dirs(root);
    if let Outcome::Fail(msg) = rust_coverage(root, &crates) {
        return Outcome::Fail(msg);
    }
    if ui_exists(root) {
        println!("    app/ui (floor {COVERAGE_FLOOR}% lines):");
        if let Outcome::Fail(msg) = npm_script(root, "coverage", Some("app/ui")) {
            return Outcome::Fail(format!("app/ui: {msg}"));
        }
    }
    if sidecar_exists(root) {
        println!("    sidecar (floor {COVERAGE_FLOOR}% lines):");
        if let Outcome::Fail(msg) = npm_script(root, "coverage", Some("sidecar")) {
            return Outcome::Fail(format!("sidecar: {msg}"));
        }
    }
    Outcome::Pass
}

/// The gate's test runs under coverage, the second without the reader: a reader that has sealed
/// itself cannot write its profile, and its tests ran in the nextest step.
pub fn coverage_runs() -> [Vec<&'static str>; 2] {
    let [first, _] = nextest_invocations();
    [
        first,
        vec![
            "nextest",
            "run",
            "-p",
            "peroun-tables",
            "--features",
            "peroun-tables/reader",
            "--locked",
            "--no-tests=pass",
        ],
    ]
}

/// The coverage runs before the report: `--no-report` keeps old profiles, so they are cleaned
/// first.
pub fn coverage_invocations<'a>(runs: &[Vec<&'a str>]) -> Vec<Vec<&'a str>> {
    let mut out = vec![vec!["llvm-cov", "clean", "--workspace"]];
    for run_args in runs {
        let mut args = vec!["llvm-cov", "nextest", "--no-report"];
        args.extend(
            run_args
                .iter()
                .filter(|a| !matches!(**a, "nextest" | "run")),
        );
        out.push(args);
    }
    out
}

fn rust_coverage(root: &Path, crates: &[PathBuf]) -> Outcome {
    let out = root.join("target/llvm-cov/summary.json");
    if let Some(dir) = out.parent()
        && let Err(e) = fs::create_dir_all(dir)
    {
        return Outcome::Fail(format!("{}: {e}", dir.display()));
    }
    let programs = match test_programs(root) {
        Ok(p) => p,
        Err(o) => return o,
    };
    let runs = match checked_invocations(root, coverage_runs()) {
        Ok(r) => r,
        Err(o) => return o,
    };
    for args in coverage_invocations(&runs) {
        let mut c = cmd(root, "cargo", &args);
        c.envs(programs.iter().map(|(k, v)| (*k, v)));
        c.stdout(Stdio::null());
        let outcome = if args.contains(&"--no-report") {
            with_test_home(root, &mut c)
        } else {
            run(&mut c)
        };
        if let Outcome::Fail(msg) = outcome {
            return Outcome::Fail(msg);
        }
    }
    // Not `cargo llvm-cov report --json --summary-only`: it names every object on one command
    // line, too long on Windows; llvm_cov exports the same summary through a response file.
    let per_dir = match crate::llvm_cov::export_summary(root)
        .and_then(|json| {
            fs::write(&out, &json).map_err(|e| format!("{}: {e}", out.display()))?;
            Ok(json)
        })
        .and_then(|json| lines_by_dir(&json, root))
    {
        Ok(m) => m,
        Err(e) => return Outcome::Fail(e),
    };

    let mut failures = Vec::new();
    let mut report = |label: &str, dir: &Path, gated: bool| {
        let Some(&(covered, count)) = per_dir.get(dir).filter(|(_, count)| *count > 0) else {
            println!("    {label}: no coverage data");
            if gated {
                failures.push(format!("{label} has no coverage data"));
            }
            return;
        };
        let pct = covered as f64 * 100.0 / count as f64;
        let verdict = match (gated, pct >= COVERAGE_FLOOR) {
            (false, _) => "reported, not gated",
            (true, true) => "ok",
            (true, false) => "BELOW FLOOR",
        };
        println!("    {label}: {pct:.1}% lines ({covered}/{count}) {verdict}");
        if gated && pct < COVERAGE_FLOOR {
            failures.push(format!("{label} {pct:.1}% < {COVERAGE_FLOOR}%"));
        }
    };
    if crates.is_empty() {
        println!("    crates/*: skipped (no crates yet)");
    }
    for dir in crates {
        let rel = dir.strip_prefix(root).unwrap_or(dir);
        let gated = !UNGATED_CRATES.iter().any(|c| rel == Path::new(c));
        report(&rel.to_string_lossy(), rel, gated);
    }
    report("xtask", Path::new("xtask"), false);
    report("app/src-tauri", Path::new("app/src-tauri"), true);
    if failures.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Fail(format!(
            "line coverage below floor: {}",
            failures.join(", ")
        ))
    }
}

/// Test fakes, never shipped; and the reader, whose sealed child writes no profile.
const UNGATED_CRATES: [&str; 2] = ["crates/peroun-test-tools", "crates/peroun-reader"];

/// Entry points that only wire Tauri together and cannot run without a window.
const UNGATED_FILES: [&str; 2] = ["app/src-tauri/src/ipc.rs", "app/src-tauri/src/lib.rs"];

/// Test code that cargo-llvm-cov leaves out of its reports by default: anything under a
/// `tests`, `examples` or `benches` directory, and `tests.rs` or `*_tests.rs` files.
fn is_test_source(rel: &Path) -> bool {
    let parts: Vec<_> = rel.components().map(|c| c.as_os_str()).collect();
    let Some((file, dirs)) = parts.split_last() else {
        return false;
    };
    if dirs
        .iter()
        .any(|d| *d == "tests" || *d == "examples" || *d == "benches")
    {
        return true;
    }
    let file = file.to_string_lossy();
    file.strip_suffix("tests.rs").is_some_and(|head| {
        head.is_empty()
            || (head.len() > 1
                && (head.ends_with('_') || head.ends_with('-'))
                && head
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    })
}

/// Sums llvm-cov line counts per member directory (`crates/<name>`, `xtask`, `app/src-tauri`).
fn lines_by_dir(json: &str, root: &Path) -> Result<BTreeMap<PathBuf, (u64, u64)>, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("llvm-cov JSON: {e}"))?;
    let files = v["data"][0]["files"]
        .as_array()
        .ok_or("llvm-cov JSON has no data[0].files")?;
    // llvm-cov may report either spelling (symlinks, `\\?\` prefixes on Windows).
    let mut roots = vec![root.to_path_buf()];
    if let Ok(canonical) = fs::canonicalize(root) {
        roots.push(canonical);
    }
    let mut out: BTreeMap<PathBuf, (u64, u64)> = BTreeMap::new();
    for f in files {
        let Some(name) = f["filename"].as_str() else {
            continue;
        };
        let Some(rel) = roots
            .iter()
            .find_map(|r| Path::new(name).strip_prefix(r).ok())
        else {
            continue;
        };
        if UNGATED_FILES.iter().any(|f| rel == Path::new(f)) || is_test_source(rel) {
            continue;
        }
        let parts: Vec<_> = rel.components().collect();
        let depth = match parts.first().map(|c| c.as_os_str().to_string_lossy()) {
            Some(first) if first == "crates" || first == "app" => 2,
            Some(_) => 1,
            None => continue,
        };
        if parts.len() <= depth {
            continue;
        }
        let dir: PathBuf = parts[..depth].iter().collect();
        let lines = &f["summary"]["lines"];
        let entry = out.entry(dir).or_default();
        entry.0 += lines["covered"].as_u64().unwrap_or(0);
        entry.1 += lines["count"].as_u64().unwrap_or(0);
    }
    Ok(out)
}

#[cfg(test)]
mod step_tests {
    use super::*;

    #[test]
    fn the_build_folder_follows_cargo_target_dir() {
        let root = Path::new("/work/peroun");
        assert_eq!(target_dir_from(root, None), root.join("target"));
        assert_eq!(target_dir_from(root, Some("".into())), root.join("target"));
        assert_eq!(
            target_dir_from(root, Some("build/out".into())),
            root.join("build/out")
        );
        let elsewhere = std::env::temp_dir().join("peroun-target");
        assert_eq!(
            target_dir_from(root, Some(elsewhere.clone().into_os_string())),
            elsewhere
        );
    }

    #[test]
    fn the_test_lists_take_no_no_tests_flag() {
        for args in nextest_invocations() {
            let list = list_invocation(&args);
            assert_eq!(&list[..2], ["nextest", "list"], "{list:?}");
            assert!(
                !list.iter().any(|a| a.starts_with("--no-tests")),
                "{list:?}"
            );
            assert_eq!(list.len(), args.len() - 1, "{list:?}");
        }
    }

    #[test]
    fn coverage_cleans_before_its_runs() {
        let runs = nextest_invocations();
        let all = coverage_invocations(&runs);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0], ["llvm-cov", "clean", "--workspace"]);
        for args in &all[1..] {
            assert_eq!(&args[..3], ["llvm-cov", "nextest", "--no-report"]);
            assert!(!args.contains(&"run"), "{args:?}");
        }
    }

    #[test]
    fn markers_read_the_binaries_of_a_real_list() {
        let off = "peroun-tables csv_table::tests::fake\n\
            peroun-tables::find_order find_over_sorted_parquet_and_csv\n\
            peroun-tables::parquet_off parquet_is_refused_by_its_magic_or_its_name\n";
        let on = "peroun-tables::find_order find_over_sorted_parquet_and_csv\n\
            peroun-tables::parquet parquet_schema_and_rows\n\
            peroun-reader::bin/peroun-reader serve::tests::fake\n";
        assert_eq!(check_markers(off, on), Ok(()));
        assert!(
            check_markers(off, off).is_err(),
            "a second run without parquet"
        );
        assert!(check_markers(on, on).is_err(), "a first run with parquet");
        let both = format!("{off}{on}");
        assert!(check_markers(off, &both).is_err());
        assert!(check_markers(&both, on).is_err());
    }

    #[test]
    fn markers_read_a_coloured_list() {
        let off = "\x1b[35;1mperoun-tables::parquet_off\x1b[0m \x1b[36mfake_off\x1b[0m\n";
        let on = "\x1b[35;1mperoun-tables::parquet\x1b[0m \x1b[36mfake_schema\x1b[0m\n";
        assert_eq!(check_markers(off, on), Ok(()));
        assert!(
            check_markers(on, on).is_err(),
            "a coloured first run with parquet"
        );
    }

    #[test]
    fn colour_codes_are_stripped() {
        assert_eq!(
            without_ansi("\x1b[2m│   └── \x1b[0mparquet v1"),
            "│   └── parquet v1"
        );
        assert_eq!(without_ansi("plain \x1b[1;31mred\x1b[m"), "plain red");
        assert_eq!(without_ansi("cut \x1b["), "cut ");
    }

    #[test]
    fn coverage_leaves_the_sealed_reader_out() {
        let runs = coverage_runs();
        assert_eq!(runs[0], nextest_invocations()[0]);
        let second = &runs[1];
        assert!(!second.contains(&"peroun-reader"), "{second:?}");
        assert!(
            second
                .windows(2)
                .any(|w| w == ["--features", "peroun-tables/reader"]),
            "{second:?}"
        );
        assert!(second.windows(2).any(|w| w == ["-p", "peroun-tables"]));
        assert!(UNGATED_CRATES.contains(&"crates/peroun-reader"));
    }

    #[test]
    fn markers_read_only_the_tables_crate() {
        let off = "peroun-tables::parquet_off parquet_is_refused_by_its_magic_or_its_name\n\
            peroun::parquet_note fake_note_is_shown\n";
        let on = "peroun-tables::parquet parquet_schema_and_rows\n\
            peroun-reader::parquet_off fake_reader_test\n";
        assert_eq!(check_markers(off, on), Ok(()));
        let elsewhere = "peroun-tables::csv fake_csv\nperoun-reader::parquet fake_reader\n";
        assert!(check_markers(off, elsewhere).is_err());
        let off_elsewhere = "peroun-docs::parquet_off fake\nperoun-tables::csv fake_csv\n";
        assert!(check_markers(off_elsewhere, on).is_err());
    }

    #[test]
    fn markdownlint_runs_in_fast_mode() {
        let step = STEPS.iter().find(|s| s.name == "markdownlint").unwrap();
        assert!(step.fast);
    }
}

#[cfg(test)]
mod coverage_tests {
    use super::*;

    #[test]
    fn ungated_files_are_left_out_of_the_counts() {
        let file = |name: &str, covered: u64, count: u64| {
            serde_json::json!({
                "filename": format!("/repo/{name}"),
                "summary": {"lines": {"covered": covered, "count": count}}
            })
        };
        let json = serde_json::json!({"data": [{"files": [
            file("app/src-tauri/src/ipc.rs", 0, 100),
            file("app/src-tauri/src/lib.rs", 0, 50),
            file("app/src-tauri/src/state.rs", 9, 10),
            file("app/src-tauri/src/agent/lib.rs", 1, 1),
        ]}]})
        .to_string();
        let out = lines_by_dir(&json, Path::new("/repo")).unwrap();
        assert_eq!(out[Path::new("app/src-tauri")], (10, 11));
    }

    #[test]
    fn test_sources_are_left_out_as_cargo_llvm_cov_leaves_them_out() {
        for rel in [
            "crates/a/tests/run.rs",
            "crates/a/tests/support/mod.rs",
            "crates/a/examples/demo.rs",
            "crates/a/benches/b.rs",
            "crates/a/src/tests.rs",
            "crates/a/src/git_tests.rs",
            "crates/a/src/git-tests.rs",
        ] {
            assert!(is_test_source(Path::new(rel)), "{rel}");
        }
        for rel in [
            "crates/a/src/lib.rs",
            "crates/a/src/contests.rs",
            "crates/a/src/_tests.rs",
            "crates/tests",
        ] {
            assert!(!is_test_source(Path::new(rel)), "{rel}");
        }
        let json = serde_json::json!({"data": [{"files": [
            {"filename": "/repo/crates/a/src/lib.rs", "summary": {"lines": {"covered": 8, "count": 10}}},
            {"filename": "/repo/crates/a/tests/run.rs", "summary": {"lines": {"covered": 5, "count": 5}}},
            {"filename": "/elsewhere/src/lib.rs", "summary": {"lines": {"covered": 0, "count": 9}}},
        ]}]})
        .to_string();
        let out = lines_by_dir(&json, Path::new("/repo")).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[Path::new("crates/a")], (8, 10));
    }
}
