use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_cli::mcp::MASK;
use peroun_config::limits::{MAX_OTHER_FILES, SECRET_ONLY_FILES};
use peroun_config::others::{
    AGENT_FILES, Notation, OtherFound, OtherLevel, masked_lines, other_files,
};
use peroun_paths::{Env, Os};

const AGENTS: [&str; 7] = [
    "codex-acp",
    "gemini",
    "qwen",
    "opencode",
    "copilot",
    "vibe-acp",
    "kimi",
];
const SECRET_DIRS: [&str; 3] = ["credentials", "mcp-oauth-config", "mcp-secrets"];

fn others(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config/others")
        .join(rel)
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn env_with(home: &Path, vars: &[(&str, String)]) -> Env {
    Env {
        os: host_os(),
        home: home.to_path_buf(),
        vars: vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect::<HashMap<_, _>>(),
        path: Vec::new(),
    }
}

fn copy_into(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    let entries = fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    for entry in entries.flatten() {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_into(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

struct Tree {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    home: PathBuf,
    system: PathBuf,
}

impl Tree {
    fn new() -> Tree {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let home = base.join("home");
        let system = base.join("system");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&system).unwrap();
        Tree {
            _tmp: tmp,
            base,
            home,
            system,
        }
    }

    fn with_every_home() -> Tree {
        let t = Tree::new();
        for agent in AGENTS {
            copy_into(&others(&format!("{agent}/home")), &t.home);
            let system = others(&format!("{agent}/system"));
            if system.exists() {
                copy_into(&system, &t.system);
            }
        }
        t
    }

    fn project_of(&self, agent: &str) -> PathBuf {
        let project = self.base.join(format!("project-{agent}"));
        copy_into(&others(&format!("{agent}/project")), &project);
        project
    }

    fn env(&self) -> Env {
        env_with(&self.home, &[])
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum N {
    Json,
    Jsonc,
    Toml,
    Md,
}

fn n_of(n: &Notation) -> N {
    match n {
        Notation::Json => N::Json,
        Notation::Jsonc => N::Jsonc,
        Notation::Toml => N::Toml,
        Notation::Markdown => N::Md,
    }
}

fn level_of(l: &OtherLevel) -> char {
    match l {
        OtherLevel::System => 's',
        OtherLevel::User => 'u',
        OtherLevel::Project => 'p',
    }
}

const ANY_JSON: &[N] = &[N::Json, N::Jsonc];

struct Row {
    agent: &'static str,
    level: char,
    rel: String,
    notations: &'static [N],
}

fn row(agent: &'static str, level: char, rel: &str, given: &'static [N]) -> Row {
    let notations: &'static [N] = if !given.is_empty() {
        given
    } else if rel.ends_with(".md") {
        &[N::Md]
    } else if rel.ends_with(".toml") {
        &[N::Toml]
    } else if rel.ends_with(".jsonc") {
        &[N::Jsonc]
    } else {
        ANY_JSON
    };
    Row {
        agent,
        level,
        rel: rel.to_string(),
        notations,
    }
}

// The spec's table of other agents' files, in its order, with this system's folder names.
fn table() -> Vec<Row> {
    let (gem, qwen) = if cfg!(target_os = "macos") {
        ("GeminiCli", "QwenCode")
    } else {
        ("gemini-cli", "qwen-code")
    };
    let j: &'static [N] = &[N::Json];
    let jc: &'static [N] = &[N::Jsonc];
    vec![
        row("codex-acp", 'u', ".codex/config.toml", &[]),
        row("codex-acp", 'u', ".codex/AGENTS.md", &[]),
        row("codex-acp", 'p', ".codex/config.toml", &[]),
        row("codex-acp", 'p', "AGENTS.md", &[]),
        row("gemini", 'u', ".gemini/settings.json", j),
        row("gemini", 'u', ".gemini/GEMINI.md", &[]),
        row("gemini", 'u', ".gemini/commands/**/*.toml", &[]),
        row("gemini", 'p', ".gemini/settings.json", jc),
        row("gemini", 'p', "GEMINI.md", &[]),
        row("gemini", 'p', ".gemini/commands/**/*.toml", &[]),
        row("gemini", 's', &format!("{gem}/settings.json"), &[]),
        row("gemini", 's', &format!("{gem}/system-defaults.json"), &[]),
        row("qwen", 'u', ".qwen/settings.json", &[]),
        row("qwen", 'u', ".qwen/QWEN.md", &[]),
        row("qwen", 'p', ".qwen/settings.json", &[]),
        row("qwen", 'p', "QWEN.md", &[]),
        row("qwen", 's', &format!("{qwen}/settings.json"), &[]),
        row("qwen", 's', &format!("{qwen}/system-defaults.json"), &[]),
        row("opencode", 'u', ".config/opencode/opencode.json", jc),
        row("opencode", 'u', ".config/opencode/opencode.jsonc", &[]),
        row("opencode", 'u', ".config/opencode/AGENTS.md", &[]),
        row("opencode", 'p', "opencode.json", &[]),
        row("opencode", 'p', "opencode.jsonc", &[]),
        row("opencode", 'p', ".opencode/opencode.json", &[]),
        row("opencode", 'p', ".opencode/opencode.jsonc", &[]),
        row("opencode", 'p', "AGENTS.md", &[]),
        row("opencode", 'p', ".opencode/agent/*.md", &[]),
        row("opencode", 'p', ".opencode/command/*.md", &[]),
        row("opencode", 's', "opencode/opencode.json", &[]),
        row("opencode", 's', "opencode/opencode.jsonc", &[]),
        row("copilot", 'u', ".copilot/settings.json", j),
        row("copilot", 'u', ".copilot/mcp-config.json", j),
        row("copilot", 'u', ".copilot/lsp-config.json", j),
        row("copilot", 'u', ".copilot/copilot-instructions.md", &[]),
        row(
            "copilot",
            'u',
            ".copilot/instructions/*.instructions.md",
            &[],
        ),
        row("copilot", 'u', ".copilot/agents/*.agent.md", &[]),
        row("copilot", 'u', ".copilot/skills/*/SKILL.md", &[]),
        row("copilot", 'p', ".github/copilot-instructions.md", &[]),
        row("copilot", 'p', "AGENTS.md", &[]),
        row("copilot", 'p', ".github/copilot/settings.json", &[]),
        row("copilot", 'p', ".github/copilot/settings.local.json", &[]),
        row("copilot", 'p', ".github/mcp.json", &[]),
        row("vibe-acp", 'u', ".vibe/config.toml", &[]),
        row("vibe-acp", 'u', ".vibe/AGENTS.md", &[]),
        row("vibe-acp", 'p', ".vibe/config.toml", &[]),
        row("vibe-acp", 'p', "AGENTS.md", &[]),
        row("kimi", 'u', ".kimi-code/config.toml", &[]),
        row("kimi", 'u', ".kimi-code/mcp.json", &[]),
        row("kimi", 'u', ".kimi-code/AGENTS.md", &[]),
        row("kimi", 'u', ".agents/AGENTS.md", &[]),
        row("kimi", 'p', ".kimi-code/AGENTS.md", &[]),
        row("kimi", 'p', ".kimi-code/mcp.json", &[]),
        row("kimi", 'p', "AGENTS.md", &[]),
        row("kimi", 'p', "agents.md", &[]),
    ]
}

fn is_secret(name: &str) -> bool {
    SECRET_ONLY_FILES
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name))
}

fn wild(seg: &str, name: &str) -> bool {
    match seg.split_once('*') {
        Some((pre, post)) => {
            name.len() >= pre.len() + post.len() && name.starts_with(pre) && name.ends_with(post)
        }
        None => seg == name,
    }
}

// The files a pattern names below `dir`, never a secret-only name and never into such a folder.
fn glob(dir: &Path, segs: &[&str], out: &mut Vec<PathBuf>) {
    let Some((first, rest)) = segs.split_first() else {
        return;
    };
    if *first == "**" {
        glob(dir, rest, out);
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().unwrap();
        if is_secret(&name) || kind.is_symlink() {
            continue;
        }
        if *first == "**" {
            if kind.is_dir() {
                glob(&entry.path(), segs, out);
            }
        } else if wild(first, &name) {
            if rest.is_empty() && kind.is_file() {
                out.push(entry.path());
            } else if !rest.is_empty() && kind.is_dir() {
                glob(&entry.path(), rest, out);
            }
        }
    }
}

struct Want {
    agent: &'static str,
    level: char,
    path: PathBuf,
    rel: String,
    notations: &'static [N],
    exists: bool,
}

fn rel_text(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap();
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

fn wanted(home: &Path, system: &Path, project: Option<&Path>) -> Vec<Want> {
    let mut out = Vec::new();
    for r in table() {
        let root = match r.level {
            'u' => home,
            's' => system,
            _ => match project {
                Some(p) => p,
                None => continue,
            },
        };
        if r.rel.contains('*') {
            let segs: Vec<&str> = r.rel.split('/').collect();
            let mut found = Vec::new();
            glob(root, &segs, &mut found);
            for path in found {
                let rel = rel_text(&path, root);
                let (agent, level, notations) = (r.agent, r.level, r.notations);
                out.push(Want {
                    agent,
                    level,
                    path,
                    rel,
                    notations,
                    exists: true,
                });
            }
        } else {
            let path = root.join(&r.rel);
            let exists = path.is_file();
            let (agent, level, notations) = (r.agent, r.level, r.notations);
            out.push(Want {
                agent,
                level,
                path,
                rel: r.rel,
                notations,
                exists,
            });
        }
    }
    out
}

fn is_label_of(label: &str, rel: &str) -> bool {
    !label.is_empty()
        && !label.contains('\\')
        && (rel == label || rel.ends_with(&format!("/{label}")))
}

fn assert_listed(found: &[OtherFound], wants: &[Want]) {
    let shown: Vec<String> = found
        .iter()
        .map(|f| format!("{} {} {}", f.agent, level_of(&f.level), f.path.display()))
        .collect();
    assert_eq!(found.len(), wants.len(), "{shown:#?}");
    for w in wants {
        let hits: Vec<&OtherFound> = found
            .iter()
            .filter(|f| f.agent == w.agent && level_of(&f.level) == w.level && f.path == w.path)
            .collect();
        let what = format!("{} {} {}", w.agent, w.level, w.path.display());
        assert_eq!(hits.len(), 1, "{what} in {shown:#?}");
        let f = hits[0];
        assert!(
            w.notations.contains(&n_of(&f.notation)),
            "{what}: {:?}",
            n_of(&f.notation)
        );
        assert_eq!(f.exists, w.exists, "{what}");
        let bytes = w.exists.then(|| fs::metadata(&w.path).unwrap().len());
        assert_eq!(f.bytes, bytes, "{what}");
        assert!(is_label_of(&f.label, &w.rel), "{what}: label {:?}", f.label);
    }
}

fn last_segment(s: &str) -> &str {
    s.rsplit('/').next().unwrap_or(s)
}

#[test]
fn agent_files_from_a_synthetic_home() {
    let rows = table();
    assert_eq!(AGENT_FILES.len(), rows.len());
    for (spec, r) in AGENT_FILES.iter().zip(&rows) {
        let what = format!("{} {} {}", r.agent, r.level, r.rel);
        assert_eq!(spec.agent, r.agent, "{what}");
        assert_eq!(level_of(&spec.level), r.level, "{what}");
        assert!(r.notations.contains(&n_of(&spec.notation)), "{what}");
        if r.level != 's' && !spec.pattern.is_empty() {
            assert_eq!(last_segment(spec.pattern), last_segment(&r.rel), "{what}");
        }
    }

    let t = Tree::with_every_home();
    let env = t.env();
    let none = other_files(&env, &t.system, None);
    assert_listed(&none, &wanted(&t.home, &t.system, None));
    assert!(
        none.iter().any(|f| !f.exists),
        "a missing fixed name is listed"
    );
    for agent in AGENTS {
        let project = t.project_of(agent);
        let found = other_files(&env, &t.system, Some(&project));
        assert_listed(&found, &wanted(&t.home, &t.system, Some(&project)));
        let mine = |f: &&OtherFound| f.agent == agent && level_of(&f.level) == 'p';
        assert!(found.iter().filter(mine).any(|f| f.exists), "{agent}");
        assert!(found.iter().all(|f| f.exists || f.bytes.is_none()));
    }
}

fn user_files(env: &Env, system: &Path, agent: &str) -> Vec<OtherFound> {
    other_files(env, system, None)
        .into_iter()
        .filter(|f| f.agent == agent && level_of(&f.level) == 'u')
        .collect()
}

fn paths(found: &[OtherFound]) -> Vec<PathBuf> {
    found.iter().map(|f| f.path.clone()).collect()
}

#[test]
fn overrides_by_variable() {
    let folders = [
        ("CODEX_HOME", "codex-acp", ".codex"),
        ("COPILOT_HOME", "copilot", ".copilot"),
        ("VIBE_HOME", "vibe-acp", ".vibe"),
        ("GEMINI_CLI_HOME", "gemini", ""),
        ("QWEN_HOME", "qwen", ".qwen"),
        ("KIMI_CODE_HOME", "kimi", ".kimi-code"),
    ];
    for (var, agent, folder) in folders {
        let t = Tree::new();
        copy_into(&others(&format!("{agent}/home")), &t.home);
        let base = t.home.join(folder);
        let moved = t.base.join(format!("moved-{agent}"));
        copy_into(&others(&format!("{agent}/home/{folder}")), &moved);
        let before = user_files(&t.env(), &t.system, agent);
        assert!(before.iter().any(|f| f.path.starts_with(&base)), "{var}");

        let env = env_with(&t.home, &[(var, moved.to_string_lossy().into_owned())]);
        let after = user_files(&env, &t.system, agent);
        assert_eq!(after.len(), before.len(), "{var}: {:#?}", paths(&after));
        for d in &before {
            let want = match d.path.strip_prefix(&base) {
                Ok(rel) => moved.join(rel),
                Err(_) => d.path.clone(),
            };
            let hit = after.iter().find(|f| f.path == want);
            let hit =
                hit.unwrap_or_else(|| panic!("{var}: {} in {:#?}", want.display(), paths(&after)));
            assert_eq!(hit.exists, d.exists, "{var}: {}", want.display());
        }
        assert!(!after.iter().any(|f| f.path.starts_with(&base)), "{var}");

        let relative = env_with(&t.home, &[(var, "fake-relative/elsewhere".to_string())]);
        assert_eq!(
            paths(&user_files(&relative, &t.system, agent)),
            paths(&before),
            "{var}"
        );
    }

    let t = Tree::new();
    copy_into(&others("opencode/home"), &t.home);
    let file = t.base.join("moved-opencode").join("opencode.json");
    put(&file, "{}\n");
    let before = user_files(&t.env(), &t.system, "opencode");
    let env = env_with(
        &t.home,
        &[("OPENCODE_CONFIG", file.to_string_lossy().into_owned())],
    );
    let after = user_files(&env, &t.system, "opencode");
    assert!(
        after.iter().any(|f| f.path.starts_with(&file)),
        "{:#?}",
        paths(&after)
    );
    assert!(!before.iter().any(|f| f.path.starts_with(&file)));
    let relative = env_with(
        &t.home,
        &[("OPENCODE_CONFIG", "fake-relative/opencode.json".into())],
    );
    assert_eq!(
        paths(&user_files(&relative, &t.system, "opencode")),
        paths(&before)
    );
}

fn gemini_system(env: &Env, system: &Path) -> Vec<OtherFound> {
    other_files(env, system, None)
        .into_iter()
        .filter(|f| f.agent == "gemini" && level_of(&f.level) == 's')
        .collect()
}

fn all_inside(found: &[OtherFound], base: &Path) {
    for f in found {
        assert!(f.path.starts_with(base), "{}", f.path.display());
    }
}

#[test]
fn system_files_below_the_given_root() {
    let folder = if cfg!(target_os = "macos") {
        "GeminiCli"
    } else {
        "gemini-cli"
    };
    let t = Tree::new();
    let at_root = t.system.join(folder).join("settings.json");
    put(&at_root, "{\n  \"sample\": \"system\"\n}\n");

    let found = gemini_system(&t.env(), &t.system);
    all_inside(&found, &t.base);
    let hit = found
        .iter()
        .find(|f| f.path == at_root)
        .expect("the system row below the root");
    assert!(hit.exists);
    assert_eq!(hit.bytes, Some(fs::metadata(&at_root).unwrap().len()));
    assert!(n_of(&hit.notation) == N::Json || n_of(&hit.notation) == N::Jsonc);

    let named = t.base.join("elsewhere").join("system-settings.json");
    put(&named, "{}\n");
    let var = "GEMINI_CLI_SYSTEM_SETTINGS_PATH";
    let env = env_with(&t.home, &[(var, named.to_string_lossy().into_owned())]);
    let found = gemini_system(&env, &t.system);
    all_inside(&found, &t.base);
    let hit = found
        .iter()
        .find(|f| f.path == named)
        .expect("the variable's file");
    assert!(hit.exists);
    assert!(!found.iter().any(|f| f.path == at_root));

    let env = env_with(&t.home, &[(var, "fake-relative/settings.json".to_string())]);
    let found = gemini_system(&env, &t.system);
    all_inside(&found, &t.base);
    assert!(found.iter().any(|f| f.path == at_root && f.exists));

    let missing = t.base.join("no-system");
    let found = gemini_system(&t.env(), &missing);
    all_inside(&found, &t.base);
    let hit = found
        .iter()
        .find(|f| f.path == missing.join(folder).join("settings.json"))
        .expect("the row below a missing root");
    assert!(!hit.exists);
    assert_eq!(hit.bytes, None);
    assert!(!missing.exists());
}

fn dirs_under(dir: &Path, out: &mut Vec<PathBuf>) {
    out.push(dir.to_path_buf());
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            dirs_under(&entry.path(), out);
        }
    }
}

// Sign-in names a pattern would match: folders of those names holding matching files, and the
// files themselves in every folder.
fn plant_secrets(root: &Path) {
    for dir in [".gemini/commands", ".gemini/commands/nested"] {
        for name in [
            "credentials",
            "mcp-secrets",
            "MCP-OAUTH-CONFIG",
            "auth.json",
            ".ENV",
        ] {
            put(
                &root.join(dir).join(name).join("inner.toml"),
                "prompt = \"fake\"\n",
            );
        }
    }
    let mut all = Vec::new();
    dirs_under(root, &mut all);
    for dir in all {
        for name in [
            "auth.json",
            "oauth_creds.json",
            ".env",
            ".ENV",
            "Config.JSON",
        ] {
            let path = dir.join(name);
            if !path.exists() {
                put(&path, "{\"token\": \"FAKE_TOKEN_0000\"}\n");
            }
        }
    }
}

#[test]
fn secret_only_files_are_never_listed() {
    for name in [
        "auth.json",
        "oauth_creds.json",
        ".env",
        "config.json",
        "credentials",
        "mcp-oauth-config",
        "mcp-secrets",
    ] {
        assert!(is_secret(name), "{name} is on SECRET_ONLY_FILES");
    }
    let t = Tree::with_every_home();
    plant_secrets(&t.home);
    plant_secrets(&t.system);
    for agent in AGENTS {
        let project = t.project_of(agent);
        plant_secrets(&project);
        let found = other_files(&t.env(), &t.system, Some(&project));
        assert!(!found.is_empty());
        for f in &found {
            let rel = f.path.strip_prefix(&t.base).unwrap();
            for part in rel.components() {
                let part = part.as_os_str().to_string_lossy();
                assert!(!is_secret(&part), "{} is listed", f.path.display());
                assert!(!SECRET_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&part)));
            }
        }
        let commands = t.home.join(".gemini").join("commands");
        for name in ["sample.toml", "nested/deep.toml"] {
            let want = commands.join(name);
            assert!(found.iter().any(|f| f.path == want && f.exists), "{name}");
        }
    }
}

const JWT: &str = "eyJGQUtFIjoiMCJ9.eyJGQUtFIjoiMCJ9.RkFLRV9TSUdOQVRVUkU";

fn quoted_mask() -> String {
    serde_json::to_string(MASK).unwrap()
}

#[test]
fn masked_json_values() {
    let text = format!(
        "{{\n  \"model\": {{\n    \"name\": \"sample-model\"\n  }},\n  \"apiKey\": \"FAKE_TOKEN_0000000000000000\",\n  \"sampleNote\": \"{JWT}\",\n  \"headers\": {{\n    \"X-Sample\": \"Bearer FAKE_TOKEN_1111111111111111\"\n  }},\n  \"plain\": \"sample-plain\",\n  \"n\": 2\n}}\n"
    );
    let (shown, count) = masked_lines(&text, Notation::Json);
    let mut want = text.clone();
    for value in [
        "\"FAKE_TOKEN_0000000000000000\"".to_string(),
        format!("\"{JWT}\""),
        "\"Bearer FAKE_TOKEN_1111111111111111\"".to_string(),
    ] {
        assert_eq!(want.matches(&value).count(), 1, "{value}");
        want = want.replace(&value, &quoted_mask());
    }
    let bare = want.replacen(
        &format!("\"apiKey\": {}", quoted_mask()),
        &format!("\"apiKey\": {MASK}"),
        1,
    );
    assert!(shown == want || shown == bare, "{shown}");
    assert_eq!(count, 3);
    for kept in ["sample-model", "sample-plain", "\"n\": 2"] {
        assert!(shown.contains(kept), "{kept}");
    }
    assert_eq!(shown.lines().count(), text.lines().count());
}

// A secret replaced by the mask, with or without its quotes kept.
fn assert_masked_line(shown: &str, before: &str, after: &str) {
    let quoted = format!("{before}{}{after}", quoted_mask());
    let bare = format!("{before}{MASK}{after}");
    assert!(shown == quoted || shown == bare, "{shown:?}");
}

fn one_line(text: &str, notation: Notation) -> (String, usize) {
    let (shown, count) = masked_lines(&format!("{text}\n"), notation);
    (
        shown.strip_suffix('\n').unwrap_or(&shown).to_string(),
        count,
    )
}

#[test]
fn masked_toml_and_env_lines() {
    let (shown, count) = one_line("api_key = \"FAKE_VALUE_0001\"", Notation::Toml);
    assert_masked_line(&shown, "api_key = ", "");
    assert_eq!(count, 1);

    let (shown, count) = one_line("token=FAKE_VALUE_0002  # note", Notation::Toml);
    assert!(shown.starts_with(&format!("token={MASK}")), "{shown:?}");
    assert!(
        shown.ends_with("# note") && !shown.contains("FAKE_VALUE_0002"),
        "{shown:?}"
    );
    assert_eq!(count, 1);

    for notation in [Notation::Markdown, Notation::Toml] {
        let (shown, count) = one_line("OPENAI_API_KEY=FAKE_VALUE_0003", notation);
        assert_eq!(shown, format!("OPENAI_API_KEY={MASK}"));
        assert_eq!(count, 1);
    }

    let jsonc = "{\n  // sample comment\n  \"apiKey\": \"FAKE_VALUE_0004\",\n  \"model\": \"sample-model\"\n}\n";
    let (shown, count) = masked_lines(jsonc, Notation::Jsonc);
    assert!(
        !shown.contains("FAKE_VALUE_0004") && shown.contains(MASK),
        "{shown}"
    );
    assert!(shown.contains("sample-model"), "{shown}");
    assert_eq!(count, 1);

    let toml = "model = \"sample-model\"\napi_key = \"\"\"\nFAKE_LINE_ONE\nFAKE_LINE_TWO\"\"\"\nname = \"sample\"\n";
    let (shown, count) = masked_lines(toml, Notation::Toml);
    let lines: Vec<&str> = shown.lines().collect();
    assert_eq!(lines.len(), 5, "{shown}");
    assert_eq!(lines[0], "model = \"sample-model\"");
    assert_eq!(lines[4], "name = \"sample\"");
    assert!(
        lines[1].starts_with("api_key = ") && lines[1].contains(MASK),
        "{shown}"
    );
    for secret in ["FAKE_LINE_ONE", "FAKE_LINE_TWO"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(count >= 1);

    let broken = "{\n  \"token\":\n    \"FAKE_VALUE_0005\",\n  \"model\": \"sample-model\"\n";
    let (shown, count) = masked_lines(broken, Notation::Jsonc);
    assert!(!shown.contains("FAKE_VALUE_0005"), "{shown}");
    assert!(
        shown.contains("sample-model") && shown.contains(MASK),
        "{shown}"
    );
    assert_eq!(shown.lines().count(), broken.lines().count());
    assert!(count >= 1);

    let (shown, count) = one_line(
        "args = [\"--api-key\", \"FAKE_VALUE_0006\"]",
        Notation::Toml,
    );
    assert!(
        shown.contains("\"--api-key\"") && shown.contains(MASK),
        "{shown}"
    );
    assert!(
        !shown.contains("FAKE_VALUE_0006") && shown.starts_with("args = ["),
        "{shown}"
    );
    assert_eq!(count, 1);

    let json = "{\n  \"args\": [\"--token\", \"FAKE_VALUE_0007\"]\n}\n";
    let (shown, count) = masked_lines(json, Notation::Json);
    assert!(
        shown.contains("\"--token\"") && shown.contains(MASK),
        "{shown}"
    );
    assert!(
        !shown.contains("FAKE_VALUE_0007") && shown.contains("\"args\""),
        "{shown}"
    );
    assert_eq!(count, 1);
}

#[test]
fn masks_follow_the_word_rule() {
    let line = "command = \"sample-tool --token FAKE_VALUE_0008 -v\"";
    let (shown, count) = one_line(line, Notation::Toml);
    // The word rule runs on the quoted text only, so the closing quote stays.
    assert_eq!(
        shown,
        format!("command = \"sample-tool --token {MASK} -v\"")
    );
    assert_eq!(count, 1);
    let plain = "command = \"sample-tool --verbose -v\"";
    assert_eq!(one_line(plain, Notation::Toml), (plain.to_string(), 0));
}

// Limits may be any integer type; this reads one without a cast.
fn count<T: TryInto<usize>>(v: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}

fn gemini_count(commands: usize) -> (usize, usize) {
    let t = Tree::new();
    let dir = t.home.join(".gemini").join("commands");
    fs::create_dir_all(&dir).unwrap();
    for i in 0..commands {
        put(
            &dir.join(format!("sample-{i:03}.toml")),
            "prompt = \"fake\"\n",
        );
    }
    let found = other_files(&t.env(), &t.system, None);
    let gemini: Vec<&OtherFound> = found.iter().filter(|f| f.agent == "gemini").collect();
    let listed = gemini.iter().filter(|f| f.path.starts_with(&dir)).count();
    (gemini.len(), listed)
}

#[test]
fn other_files_are_capped() {
    let cap = count(MAX_OTHER_FILES);
    let (fixed, none) = gemini_count(0);
    assert_eq!(none, 0);
    assert!(fixed > 0 && fixed < cap, "{fixed}");
    assert_eq!(gemini_count(cap - fixed), (cap, cap - fixed));
    assert_eq!(gemini_count(cap - fixed + 1).0, cap);
    assert_eq!(gemini_count(cap).0, cap);
    assert_eq!(gemini_count(cap + 1).0, cap);
}
