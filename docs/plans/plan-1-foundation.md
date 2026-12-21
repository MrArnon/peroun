# Plan 1: Spikes and foundation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task-by-task, with the blind-test protocol below. Steps use checkbox (`- [ ]`)
> syntax for tracking. Each task's status lives in `docs/tasks/<id>-<slug>.md`.

**Goal:** An open-source-ready repo with a full quality gate, and a cross-platform Tauri app that
indexes every Claude Code session, shows and searches them, renders transcripts, and resumes a
session in a real terminal — plus spikes that decide how Plan 2 talks to Claude.

**Architecture:** Rust workspace (`simargl-paths`, `simargl-index`, `simargl-pty`, `xtask`) behind a
Tauri 2 shell;
React + TS UI calls Tauri commands through one `api.ts` module. SQLite (WAL) with a writer thread
for indexing and a separate reader connection for UI queries.

**Tech stack:** Rust stable (rustup via Homebrew), Tauri 2, rusqlite (bundled, FTS5), serde_json,
an allowlisted YAML crate for task front matter (builder's pick), time, anyhow, notify,
portable-pty, React 18, TypeScript, Vite, Vitest +
Testing Library, react-markdown + remark-gfm, react-virtuoso, @xterm/xterm + @xterm/addon-fit,
Biome, markdownlint-cli2. Node 26 + npm (installed).

**Spec:** `docs/specs/2026-12-21-design.md` (Part A).

## Global Constraints

- Targets: macOS 14+, Windows 10+, Linux (Ubuntu 22.04+); x64 and arm64. OS-specific code only in
  `#[cfg]` modules; paths via `Path`/`PathBuf`; CRLF and `\r` tolerated everywhere.
- Project license Apache-2.0. Dependency and copied-code allowlist: MIT, Apache-2.0 (incl.
  LLVM-exception), BSD-2-Clause, BSD-3-Clause, ISC, 0BSD, Zlib, Unicode-3.0, Unicode-DFS-2016,
  CC0-1.0, Unlicense, BlueOak-1.0.0, MPL-2.0 (unmodified dependency only). All else denied. Plan 2
  adds one named exception: `@anthropic-ai/claude-agent-sdk` (Anthropic terms, as Claude Code).
- Copy code only from allowlisted projects, with attribution in `THIRD_PARTY_NOTICES.md`.
  Nobody opens opcode (AGPL) or Zed (GPL) source.
- Test fixtures are synthetic. Never copy lines from real session files (may contain PHI/PII).
- No network calls by the app; no telemetry.
- Repo `~/Projects/simargl`, local-only git, branch `main`. Conventional Commits with task-id
  scope, DCO `Signed-off-by:`, ending with the Co-Authored-By line. Two commits per TDD task.
- No comments restating code; no task ids in code or comments.
- Every task ends with `cargo xtask check` green (from P1-T02 on) and its task file updated.

## Blind-test protocol (per TDD task)

1. **Test author** (fresh subagent) gets only Global Constraints + the task file's Behaviour,
   Interfaces and Tests. It works in a sparse worktree without implementation code:
   `git worktree add ../simargl-tests-<id> main` then
   the `sparse-checkout set` command in CONTRIBUTING.md (excludes every implementation `src/`).
   It writes the listed tests (+ synthetic fixtures) under `crates/<c>/tests/`,
   `app/src-tauri/tests/`, `app/ui/tests/` or `xtask/tests/`, commits `test(<id>)`, and stops.
2. **Orchestrator** merges into `main`, confirms red, removes the sparse worktree, sets the task
   `in-progress` and `test_commit`.
3. **Implementer** (fresh subagent) gets the task file and the tests; may not edit test or fixture
   files; implements until green; runs `cargo xtask check`; commits `feat(<id>)`. A test it believes
   wrong is reported, never changed.
4. **Reviewer** (fresh subagent) checks spec compliance and quality, that
   `git diff <test_commit> HEAD -- <test paths>` is empty, and the gate. Issues → step 3. On
   approval the orchestrator sets `done` and `feat_commit`, runs `cargo xtask tasks`, commits
   `chore(<id>): mark done`.

## Review Focus

1. A session file appended mid-line while read → partial line not consumed (P1-T07).
2. Invalid UTF-8 or broken JSON line → counted malformed, rest indexed (P1-T04, P1-T09).
3. A multi-MB single line → read without error (P1-T07).
4. `CLAUDE_CONFIG_DIR` set; home paths with spaces or non-ASCII → correct paths (P1-T03).
5. Search text with FTS syntax characters (`"`, `-`, `*`, `:`, `(`) → results or empty, never an
   error (P1-T08).

---

### P1-S1: Toolchain spike (throwaway, no TDD)

- [ ] `brew install rustup && rustup default stable && rustup target add x86_64-pc-windows-gnu`
- [ ] `cargo install --locked tauri-cli@^2 cargo-deny cargo-nextest cargo-llvm-cov` and
  `cargo install --locked cargo-machete taplo-cli typos-cli`;
  `brew install actionlint`
- [ ] In `spike/hello`, scaffold Tauri 2 + React-TS; `cargo tauri dev` opens a window on macOS.
- [ ] `colima start`; build it in Docker (`rust:1` + `libwebkit2gtk-4.1-dev libgtk-3-dev
  librsvg2-dev libssl-dev`) → `cargo build` succeeds.
- [ ] Docker with `mingw-w64`: `cargo check --target x86_64-pc-windows-gnu` → success.
- [ ] Results to `docs/spikes/s1-toolchain.md` (committed after P1-T01 creates the repo).

### P1-T01: Repository foundation (docs and community files; no code)

**Files:** everything in Part A "Repository organisation" except code, tooling configs and CI:
`README.md`, `LICENSE` (Apache-2.0 text), `NOTICE`, `THIRD_PARTY_NOTICES.md` (placeholder header),
`CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `GOVERNANCE.md`, `AGENTS.md`, `CLAUDE.md`,
`CONTEXT.md`, `CHANGELOG.md`, `changelog.d/README.md`, `docs/{README.md,architecture.md,values.md}`,
`docs/specs/2026-12-21-design.md`, `docs/plans/plan-1-foundation.md`, `docs/tasks/*.md` (all tasks
of this plan + one `planned` stub per later plan), `docs/adr/0001…0006`,
`.github/{ISSUE_TEMPLATE/*,PULL_REQUEST_TEMPLATE.md,CODEOWNERS}`, `.editorconfig`,
`.gitattributes`, `.gitignore`, `brand/README.md`.

**Content rules:**

- `README.md`: one-paragraph pitch, status "pre-alpha, local only", platforms, prerequisites
  (`cargo xtask prereqs`), build/run, docs map, license.
- `CONTRIBUTING.md`: dev setup per OS, `cargo xtask` commands, the blind-test TDD protocol for
  humans and agents, Conventional Commits + DCO, PR checklist, changelog fragments, "never paste
  session transcripts, PHI/PII or secrets into issues, tests or fixtures", license allowlist.
- `SECURITY.md`: private reporting via GitHub Security Advisories once published (until then, the
  maintainer), supported versions (latest 0.x), scope (keychain, agent sidecar, file viewers).
- `GOVERNANCE.md`: single maintainer for now; decisions recorded as ADRs.
- `AGENTS.md`: commands, rules from Global Constraints, blind-test protocol, task-file update rules,
  where things live.
- `CONTEXT.md`: session, subagent transcript, provider, agent backend, connection profile, worktree,
  viewer, task file.
- `docs/values.md`: fast, local-first, never surprising about where data goes, license-clean,
  tests before code.
- ADRs (MADR format): 0001 record decisions; 0002 Tauri 2 + Rust; 0003 Claude via Agent SDK, ACP
  later; 0004 Apache-2.0 and the dependency allowlist; 0005 blind-test TDD; 0006 cargo xtask as
  the single entry point.
- Issue templates warn about sensitive data; PR template has the checklist.
- `.gitattributes`: `* text=auto eol=lf`, binaries marked.

- [ ] `git init -b main ~/Projects/simargl`; write the files; `git commit -s`.
- [ ] Confirm no user hook blocks commits in this repository.
- [ ] Commit `docs/spikes/s1-toolchain.md`.

### P1-T02: Quality gate, task tooling, hooks and CI (TDD for xtask)

**Files:** workspace `Cargo.toml` (`[workspace.lints]`), `rust-toolchain.toml` (`stable`, components
`rustfmt clippy llvm-tools-preview`), `rustfmt.toml`, `clippy.toml`, `deny.toml`, `taplo.toml`,
`typos.toml`, `.config/nextest.toml`, root `package.json` (workspaces `["app/ui"]`, devDeps Biome,
markdownlint-cli2, license-checker-rseidelsohn, typescript), `biome.json`,
`.markdownlint-cli2.jsonc`, `schemas/task.schema.json`, `xtask/src/{main.rs,check.rs,tasks.rs,hooks.rs,prereqs.rs,changelog.rs}`,
`.github/workflows/ci.yml`, `.github/dependabot.yml`; Tests: `xtask/tests/{tasks.rs,commit_msg.rs,changelog.rs}`.

**Interfaces (Produces):**

```rust
pub enum Status { Planned, Todo, InProgress, Blocked, Done }
pub struct TaskFile { pub id: String, pub title: String, pub plan: String, pub status: Status,
    pub depends_on: Vec<String>, pub test_commit: Option<String>, pub feat_commit: Option<String>,
    pub path: PathBuf }
pub enum TaskError { Parse { path: PathBuf, msg: String }, DuplicateId(String),
    UnknownDependency { id: String, dep: String }, DependencyCycle(Vec<String>),
    DoneWithoutCommits(String), BadIdFormat(String) }
pub fn load_tasks(dir: &Path) -> Result<Vec<TaskFile>, Vec<TaskError>>;
pub fn render_progress(tasks: &[TaskFile]) -> String;
pub fn check_commit_msg(msg: &str) -> Result<(), String>;
pub fn assemble_changelog(fragments_dir: &Path, version: &str, date: &str, changelog: &str) -> String;
```

**Behaviour:**

- `load_tasks` reads `docs/tasks/*.md` except `README.md`; front matter between `---` lines; id
  regex `^P\d+-(T\d{2}|S\d)$`; errors collected, not first-only.
- `render_progress`: lines `| Id | Title | Plan | Status | Depends on |` and
  `| --- | --- | --- | --- | --- |`, then one row per task sorted by `plan` then `id` (string
  order): `| [<id>](<file name>) | <title> | <plan> | <status> | <deps joined ", " or "—"> |`;
  then a blank line and one line per plan number (numeric order, from the id's `P<n>`):
  `- Plan <n>: <done>/<total> done`; ends with a newline. Status is written as in the front
  matter (`in-progress`). `cargo xtask tasks` writes it between `<!-- progress:start -->` and
  `<!-- progress:end -->` in `docs/tasks/README.md`; `cargo xtask check` fails when that block
  differs from `render_progress`.
- `check_commit_msg`: first line `type(scope)?: summary`, type ∈ `feat fix docs test refactor
  perf build ci chore revert`, summary ≤ 72 chars; requires a `Signed-off-by:` trailer; merge and
  revert messages from git accepted.
- `assemble_changelog`: fragments `changelog.d/<anything>.<added|changed|fixed|removed|security>.md`
  grouped under Keep a Changelog headings in that order, inserted below `## [Unreleased]` as
  `## [<version>] - <date>`; fragments listed for deletion.
- `cargo xtask check [--fast]` runs, in order, and stops at the first failure naming it: taplo,
  rustfmt, Biome, markdownlint, typos, actionlint, tasks (validate + progress table up to date),
  clippy, cargo-machete, nextest, Vitest, `tsc --noEmit`, cargo-deny, npm license check, coverage
  floors. `--fast` = formatters, Biome, typos, tasks.
- `cargo xtask prereqs` prints each missing tool with its install command for the current OS; exit
  1 if any missing. `cargo xtask hooks` writes `.git/hooks/pre-commit` (`cargo xtask check --fast`)
  and `commit-msg` (`cargo xtask commit-msg <file>`).
- CI: as in Part A.

**Tests:** `loads_valid_tasks`, `collects_all_errors`, `rejects_bad_id`, `unknown_dependency`,
`dependency_cycle`, `done_requires_commits`, `ignores_readme`, `progress_table_sorted_and_counted`,
`progress_render_is_deterministic`; `commit_msg_accepts_conventional_with_signoff`,
`commit_msg_rejects_missing_signoff`, `commit_msg_rejects_unknown_type`,
`commit_msg_rejects_long_summary`, `commit_msg_accepts_git_merge_and_revert`;
`changelog_groups_fragments_in_order`, `changelog_inserts_below_unreleased`,
`changelog_ignores_unknown_kind`.

- [ ] Blind-test protocol for the xtask library tests → green.
- [ ] Negative checks, each on a throwaway branch, each → `cargo xtask check` FAIL naming the step:
  misformatted Rust, a Biome lint error, a misspelled word, broken task front matter, a stale
  progress table, a GPL crate added. Delete the branches.
- [ ] `cargo xtask hooks`; a commit without sign-off is refused by the hook.
- [ ] `actionlint` passes on `ci.yml`.

### P1-S2: Claude Agent SDK probe (throwaway; the probe script is the test)

`spike/sdk-probe/probe.mjs` runs each check against the managed `claude`
(`pathToClaudeCodeExecutable` = `which claude`, `settingSources: ['user','project','local']`) in
scratch directories, prints `PASS|FAIL <check> <detail>`, never prints secrets.

- [ ] Routing: a session runs `echo "$ANTHROPIC_BASE_URL"`; equals the value in
  `~/.claude/settings.json` `env` (compared in-script; print only the host).
- [ ] UserPromptSubmit block: scratch project hook blocks prompts containing `BLOCKME`; prompt is
  blocked; record how it appears in the stream.
- [ ] PreToolUse deny: scratch repo in a folder covered by a user hook that denies commits (`git init`, remote
  `git@example.invalid:none/none.git`, one staged file); Claude runs
  `git commit -m probe`; PASS if denied. Delete the scratch repo afterwards.
- [ ] Permission: default mode, Claude writes `probe.txt`; `canUseTool` receives `Write`.
- [ ] AskUserQuestion via `canUseTool`, answered programmatically; Claude echoes the answer.
- [ ] Plan mode: record how ExitPlanMode reaches the caller; approve it.
- [ ] `interrupt()` stops `sleep 30` within 3 s.
- [ ] Init message lists MCP servers with status and the user's own git-workflow skill.
- [ ] `listSessions` includes a known CLI session; `getSessionMessages`; subagent transcripts
  included or not; `resume` continues the probe session.
- [ ] Profile precedence: `--settings '{"env":{"ANTHROPIC_BASE_URL":"http://127.0.0.1:9"}}'` makes
  `claude -p hi` fail against port 9; an `apiKeyHelper` in the same JSON is invoked (marker file,
  dummy key).
- [ ] CLI shapes: save outputs of `claude plugin list --json --available`,
  `claude plugin marketplace list`, `claude mcp list`, `claude mcp get <one>` (env values redacted);
  time `claude mcp list`.
- [ ] Decision in `docs/spikes/s2-sdk-probe.md`. **Hard gates:** routing, UserPromptSubmit block,
  PreToolUse deny, permission. Any hard-gate FAIL → Plan 2 uses terminal panes instead of the chat
  view. Other FAILs → that feature hands the session to its terminal fallback.

### P1-T03: `simargl-paths` — cross-platform locations

**Files:** `crates/simargl-paths/src/lib.rs`; Test: `crates/simargl-paths/tests/paths.rs`

**Interfaces (Produces):**

```rust
pub enum Os { Macos, Windows, Linux }
pub struct Env { pub os: Os, pub home: PathBuf, pub vars: HashMap<String, String>, pub path: Vec<PathBuf> }
impl Env { pub fn current() -> Env }
pub fn claude_home(env: &Env) -> PathBuf
pub fn projects_dir(env: &Env) -> PathBuf
pub fn find_claude(env: &Env) -> Option<PathBuf>
```

**Behaviour:** `claude_home` = `CLAUDE_CONFIG_DIR` if set and non-empty, else `home/.claude`.
`projects_dir` = `claude_home/projects`. `find_claude` searches `path` in order for `claude`
(Windows: `claude.exe`, then `claude.cmd`), then `home/.local/bin/<same names>`; a candidate must be
a regular file, and on Unix executable.

**Tests:** `claude_home_defaults_to_home_dot_claude`, `claude_home_honours_claude_config_dir`,
`empty_claude_config_dir_is_ignored`, `projects_dir_is_under_claude_home`,
`find_claude_first_path_entry_wins`, `find_claude_windows_prefers_exe_over_cmd`,
`find_claude_falls_back_to_local_bin`, `find_claude_skips_non_executable_on_unix` (`#[cfg(unix)]`),
`find_claude_returns_none_when_absent`, `home_with_spaces_and_non_ascii_works`.

- [ ] Blind-test protocol → green → `cargo xtask check` → task file done.

### P1-T04: `simargl-index` line parser

**Files:** `crates/simargl-index/src/{lib.rs,parse.rs}`; Test: `crates/simargl-index/tests/parse.rs`

**Interfaces (Produces):**

```rust
pub enum ParsedLine { Entry(Entry), Ignored, Malformed }
pub enum EntryKind { User, Assistant, AiTitle, Other }
pub struct Entry {
    pub kind: EntryKind, pub session_id: Option<String>, pub timestamp_ms: Option<i64>,
    pub cwd: Option<String>, pub git_branch: Option<String>, pub user_text: Option<String>,
    pub ai_title: Option<String>, pub model: Option<String>,
    pub input_tokens: u64, pub output_tokens: u64, pub tool_files: Vec<String>,
}
pub fn parse_line(line: &[u8]) -> ParsedLine
```

**Behaviour:** strip trailing `\r`; empty/whitespace → `Ignored`; invalid UTF-8 or JSON, or a
non-object → `Malformed`. Fields: `type`, `sessionId`, `timestamp` (RFC 3339 → epoch ms), `cwd`,
`gitBranch`. `type:"user"`: `user_text` = `message.content` when a string, else `text` blocks
joined with `\n`; `None` when only `tool_result` blocks, when `isMeta` is true, or when the text
starts with `<command-` or `<local-command`. `type:"assistant"`: `model` = `message.model`; tokens
from `message.usage.input_tokens` / `output_tokens` (missing → 0); `tool_files` = string
`input.file_path`, `input.notebook_path` or `input.path` of each `tool_use` block.
`type:"ai-title"`: `ai_title` = `aiTitle`. Other types → `Other` with the common fields.

**Tests:** `user_string_content`, `user_text_blocks_joined`, `tool_result_only_user_has_no_text`,
`meta_and_command_prompts_have_no_text`, `assistant_model_tokens_and_files`,
`missing_usage_is_zero`, `ai_title_line`, `unknown_type_is_other_with_common_fields`,
`timestamp_rfc3339_to_ms` (`"2026-12-21T10:00:00.000Z"` → `1797847200000`), `crlf_is_tolerated`,
`blank_is_ignored`, `broken_json_is_malformed`, `invalid_utf8_is_malformed`,
`json_array_is_malformed`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T05: Session accumulator

**Files:** `crates/simargl-index/src/session.rs`; Test: `crates/simargl-index/tests/session.rs`

**Interfaces:** Consumes `ParsedLine`, `Entry`. Produces:

```rust
pub struct SessionMeta {
    pub id: String, pub parent_id: Option<String>, pub provider: String, pub file: PathBuf,
    pub cwd: Option<String>, pub git_branch: Option<String>, pub title: String,
    pub first_prompt: Option<String>, pub started_ms: Option<i64>, pub updated_ms: Option<i64>,
    pub model: Option<String>, pub input_tokens: u64, pub output_tokens: u64,
    pub files: BTreeSet<String>, pub user_messages: u32, pub malformed_lines: u32,
}
pub struct Accumulator;
impl Accumulator {
    pub fn new(id: String, parent_id: Option<String>, file: PathBuf) -> Self;
    pub fn from_meta(meta: SessionMeta) -> Self;
    pub fn apply(&mut self, line: &ParsedLine);
    pub fn take_new_prompts(&mut self) -> Vec<String>;
    pub fn meta(&self) -> SessionMeta;
}
```

**Behaviour:** `provider` = `"claude-code"`. Title: latest `ai_title`; else `first_prompt` cut to
120 chars on a char boundary with `…` appended when cut; else `"(untitled)"`. `started_ms` = min,
`updated_ms` = max timestamp. `cwd`, `git_branch`, `model` = latest non-empty. Tokens summed.
`files` = union of `tool_files`. `user_messages` counts entries with `user_text`. `Malformed`
increments `malformed_lines`. `take_new_prompts` returns user texts applied since the last call.
`from_meta` + further `apply` equals one pass.

**Tests:** `title_prefers_latest_ai_title`, `title_falls_back_to_first_prompt_truncated_120`,
`truncation_respects_multibyte_chars`, `untitled_when_no_prompt`, `start_end_times_min_max`,
`latest_cwd_branch_model_win`, `tokens_sum_and_files_union`, `malformed_counted`,
`take_new_prompts_drains`, `resume_from_meta_matches_single_pass`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T06: File discovery

**Files:** `crates/simargl-index/src/scan.rs`; Test: `crates/simargl-index/tests/scan.rs`

**Interfaces (Produces):**

```rust
pub enum FileRole { Session, Subagent { parent_session_id: String } }
pub struct SessionFile { pub path: PathBuf, pub id: String, pub role: FileRole }
pub fn discover(projects_dir: &Path) -> std::io::Result<Vec<SessionFile>>
```

**Behaviour:** `<projects>/<dir>/<id>.jsonl` → `Session`, id = stem. Any `.jsonl` at any depth under
`<projects>/<dir>/<sid>/subagents/` → `Subagent`, parent = `<sid>`, id = `<sid>/<path relative to
<sid>, '/'-separated, without .jsonl>`. Other files ignored; symlinks not followed; missing dir →
empty. Sorted by path.

**Tests:** `top_level_session`, `subagent_direct`, `subagent_nested_workflow_dir`,
`ids_use_forward_slashes_on_every_os`, `ignores_non_jsonl_and_stray_jsonl`, `missing_dir_is_empty`,
`sorted_by_path`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T07: Incremental line reader

**Files:** `crates/simargl-index/src/read.rs`; Test: `crates/simargl-index/tests/read.rs`

**Interfaces (Produces):**

```rust
pub struct ReadResult { pub lines: Vec<Vec<u8>>, pub new_offset: u64, pub reset: bool }
pub fn read_new_lines(path: &Path, offset: u64) -> std::io::Result<ReadResult>
```

**Behaviour:** file length < `offset` → `reset = true`, read from 0. Returns only lines ending in
`\n` (without it); `new_offset` = byte after the last `\n`; a trailing partial line waits. Buffered
streaming.

**Tests:** `reads_complete_lines`, `partial_last_line_not_consumed`,
`second_read_returns_only_appended`, `truncated_file_resets`, `twenty_mb_single_line`, `empty_file`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T08: SQLite store with FTS5

**Files:** `crates/simargl-index/src/store.rs`; Test: `crates/simargl-index/tests/store.rs`

**Interfaces:** Consumes `SessionMeta`. Produces:

```rust
pub struct FileState { pub offset: u64, pub size: u64 }
pub struct ListQuery { pub repo: Option<String>, pub limit: u32, pub offset: u32 }
pub struct SessionRow { pub id: String, pub parent_id: Option<String>, pub title: String,
    pub cwd: Option<String>, pub git_branch: Option<String>, pub updated_ms: Option<i64>,
    pub user_messages: u32, pub child_count: u32 }
pub enum MatchField { Title, Prompt, File }
pub struct SearchHit { pub session: SessionRow, pub matched_in: MatchField, pub via_child: Option<String> }
pub struct Store;
impl Store {
    pub const SCHEMA_VERSION: u32 = 1;
    pub fn open(path: &Path) -> anyhow::Result<Store>;
    pub fn open_in_memory() -> anyhow::Result<Store>;
    pub fn parser_version(&self) -> anyhow::Result<Option<u32>>;
    pub fn set_parser_version(&self, v: u32) -> anyhow::Result<()>;
    pub fn file_state(&self, path: &Path) -> anyhow::Result<Option<FileState>>;
    pub fn put_session(&mut self, meta: &SessionMeta, new_prompts: &[String], state: FileState) -> anyhow::Result<()>;
    pub fn remove_file(&mut self, path: &Path) -> anyhow::Result<()>;
    pub fn get(&self, id: &str) -> anyhow::Result<Option<SessionMeta>>;
    pub fn list(&self, q: &ListQuery) -> anyhow::Result<Vec<SessionRow>>;
    pub fn children(&self, parent_id: &str) -> anyhow::Result<Vec<SessionRow>>;
    pub fn search(&self, text: &str, limit: u32) -> anyhow::Result<Vec<SearchHit>>;
    pub fn clear(&mut self) -> anyhow::Result<()>;
}
```

**Behaviour:** WAL. `put_session` is one transaction: upsert meta, append prompts and new files to
the FTS table, save `FileState`. `list`: top-level only, `updated_ms` desc, `repo` = exact `cwd`;
`child_count` = subagents. `search` quotes each whitespace-separated term as an FTS5 phrase (prefix
on the last), ranks by bm25, maps subagent hits to the parent with `via_child`, one hit per parent.
`remove_file` deletes the session and, for a parent, its children.

**Tests:** `put_then_get_roundtrip`, `list_top_level_newest_first`, `list_filters_by_repo`,
`child_count_and_children`, `search_title_prompt_file`, `search_prefix_last_term`,
`subagent_hit_maps_to_parent`, `fts_special_chars_never_error` (`"`, `-x`, `a*`, `col:`, `(`),
`file_state_roundtrip`, `remove_file_cascades_children`, `reopen_file_db_keeps_data`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T09: Indexer sync

**Files:** `crates/simargl-index/src/indexer.rs`; Test: `crates/simargl-index/tests/indexer.rs`

**Interfaces:** Consumes P1-T04…T08. Produces:

```rust
pub const PARSER_VERSION: u32 = 1;
pub struct SyncReport { pub files_seen: u32, pub files_changed: u32, pub files_removed: u32,
    pub bytes_read: u64, pub malformed_lines: u32 }
pub struct Indexer;
impl Indexer {
    pub fn new(store: Store, projects_dir: PathBuf) -> Self;
    pub fn sync_all(&mut self) -> anyhow::Result<SyncReport>;
    pub fn sync_paths(&mut self, paths: &[PathBuf]) -> anyhow::Result<SyncReport>;
    pub fn store(&self) -> &Store;
}
```

**Behaviour:** parser version mismatch → `clear` + full rebuild. Per file: read from stored offset,
apply to `Accumulator::from_meta` (or new), `put_session`. `reset` → rebuild that session from 0.
Files gone → `remove_file`. A second `sync_all` with no changes reads 0 bytes.

**Tests:** `indexes_sessions_and_subagents`, `second_sync_reads_nothing`,
`append_updates_only_that_file`, `deleted_file_removed`, `truncated_file_rebuilt`,
`parser_version_bump_rebuilds`, `malformed_lines_dont_stop_file`, `sync_paths_ignores_unknown`.
Perf (`#[ignore]`): synthetic 300 MB / 150 files → release `sync_all` < 20 s; re-sync < 300 ms.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T10: File watcher

**Files:** `crates/simargl-index/src/watch.rs`; Test: `crates/simargl-index/tests/watch.rs`

**Interfaces (Produces):**

```rust
pub struct WatcherHandle; // drop stops watching
pub fn spawn_watcher(projects_dir: PathBuf, debounce: Duration,
    on_change: impl Fn(Vec<PathBuf>) + Send + 'static) -> anyhow::Result<WatcherHandle>
```

**Behaviour:** recursive; only `.jsonl` paths, deduplicated per debounce window.

**Tests:** `append_reported_within_2s`, `new_nested_subagent_file_reported`,
`non_jsonl_not_reported`, `drop_stops_callbacks`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T11: App state and session commands

**Files:** `app/src-tauri/src/{lib.rs,state.rs,commands.rs}`; Test: `app/src-tauri/tests/commands.rs`

**Interfaces:** Consumes `Indexer`, `Store`, `spawn_watcher`. Produces:

```rust
pub struct IndexStatus { pub indexing: bool, pub files_done: u32, pub files_total: u32, pub last_error: Option<String> }
pub struct AppState;
impl AppState {
    pub fn new(db_path: &Path, projects_dir: &Path) -> anyhow::Result<AppState>;
    pub fn start_background(&self, on_update: impl Fn(SyncReport) + Send + 'static);
}
pub fn list_sessions(s: &AppState, q: ListQuery) -> Result<Vec<SessionRow>, String>;
pub fn search_sessions(s: &AppState, text: String, limit: u32) -> Result<Vec<SearchHit>, String>;
pub fn session_children(s: &AppState, id: String) -> Result<Vec<SessionRow>, String>;
pub fn index_status(s: &AppState) -> IndexStatus;
```

Tauri commands of the same names wrap these; event `index-updated` carries `SyncReport`; UI types
serialize camelCase.

**Behaviour:** commands use their own read connection, never waiting on indexing.
`start_background` runs `sync_all`, then the watcher → `sync_paths`. DB at Tauri `app_data_dir`
`/index.db`.

**Tests:** `lists_after_background_sync`, `search_through_command`,
`list_during_long_sync_returns_within_50ms`, `status_reports_progress_then_idle`,
`update_callback_fires_on_append`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T12: Sessions sidebar UI

**Files:** `app/ui/src/{api.ts,SessionSidebar.tsx,StatusBar.tsx}`; Test:
`app/ui/tests/SessionSidebar.test.tsx`

**Interfaces:** `api.ts` exports `listSessions(q)`, `searchSessions(text, limit)`,
`sessionChildren(id)`, `indexStatus()`, `onIndexUpdated(cb): () => void` (types mirror P1-T11,
camelCase). `<SessionSidebar onSelect={(id: string) => void} />`, `<StatusBar />`.

**Behaviour:** groups by repo label (last segment of `cwd`; `"(no folder)"` when null), groups by
newest session, sessions newest first. Subagents collapsed with a count; expanding calls
`sessionChildren`. Search debounced 150 ms → `searchSessions(text, 50)`; subagent hits show "in
subagent". Clearing search restores the list. Re-fetch on `onIndexUpdated`. Arrow keys move, Enter
selects. Status bar: "Indexing n/N" while indexing, else "N sessions".

**Tests** (mock `../src/api`, fake timers): `groups_by_repo_newest_first`, `no_folder_label`,
`expand_subagents_calls_children`, `search_debounced_150ms`, `subagent_hit_badge`,
`clear_search_restores_list`, `refetch_on_index_updated`, `keyboard_select`,
`status_bar_indexing_and_idle`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T13: Transcript view

**Files:** `crates/simargl-index/src/transcript.rs`, `app/src-tauri/src/commands.rs` (add
`get_transcript`), `app/ui/src/TranscriptView.tsx`; Tests: `crates/simargl-index/tests/transcript.rs`,
`app/ui/tests/TranscriptView.test.tsx`

**Interfaces (Produces):**

```rust
pub enum TranscriptItem {
    User { text: String, ts: Option<i64> }, Assistant { text: String, ts: Option<i64> },
    ToolCall { name: String, summary: String, ts: Option<i64> },
    ToolResult { text: String, is_error: bool }, Malformed,
}
pub fn read_transcript(path: &Path) -> std::io::Result<Vec<TranscriptItem>>
pub fn get_transcript(s: &AppState, id: String) -> Result<Vec<TranscriptItem>, String>
```

UI: `api.getTranscript(id)`; `<TranscriptView sessionId={string} />`.

**Behaviour:** user text as in P1-T04; assistant `text` blocks; `tool_use` → `ToolCall`, summary =
`file_path` for Read/Edit/Write, first line of `command` (≤ 200 chars) for Bash, else the first
string input value; `tool_result` → `ToolResult` (≤ 4,000 chars, `is_error` from the block). Other
line types skipped. UI renders Markdown (react-markdown + remark-gfm), tool calls collapsed,
virtualized (react-virtuoso).

**Tests:** Rust `maps_user_assistant_tool_items`, `tool_summaries_by_tool`,
`tool_result_truncated_4000`, `other_types_skipped`, `malformed_line_item`; UI
`renders_markdown_text`, `tool_call_collapsed_then_expands`,
`ten_thousand_items_keep_dom_under_200_rows`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T14: Terminal tab and resume

**Files:** `crates/simargl-pty/src/{lib.rs,bin/pty_echo.rs}`, `app/src-tauri/src/pty.rs`,
`app/ui/src/TerminalTab.tsx`; Tests: `crates/simargl-pty/tests/pty.rs`, `app/src-tauri/tests/resume.rs`,
`app/ui/tests/TerminalTab.test.tsx`

**Interfaces (Produces):**

```rust
pub struct PtySpec { pub program: PathBuf, pub args: Vec<String>, pub cwd: PathBuf,
    pub env: Vec<(String, String)>, pub cols: u16, pub rows: u16 }
pub struct Pty;
impl Pty {
    pub fn spawn(spec: PtySpec, on_output: impl Fn(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<i32>) + Send + 'static) -> std::io::Result<Pty>;
    pub fn write(&self, data: &[u8]) -> std::io::Result<()>;
    pub fn resize(&self, cols: u16, rows: u16) -> std::io::Result<()>;
    pub fn kill(&self) -> std::io::Result<()>;
}
pub enum ResumeError { Subagent, ClaudeNotFound }
pub fn resume_spec(claude: &Path, session: &SessionMeta, home: &Path, cols: u16, rows: u16) -> Result<PtySpec, ResumeError>
```

Tauri: `pty_open_resume(session_id: String, cols: u16, rows: u16) -> Result<String, String>` (pty
id), `pty_write(id, data_base64)`, `pty_resize(id, cols, rows)`, `pty_close(id)`; events `pty-data`
`{ id, dataBase64 }`, `pty-exit` `{ id, code }`. UI `<TerminalTab ptyId={string} />` (xterm + fit
addon); transcript header button "Open in terminal".

**Behaviour:** `pty_echo` helper (via `CARGO_BIN_EXE_pty_echo`) prints `ready`, echoes each input
line upper-cased, prints its terminal size on `size`, exits 0 on `exit`. `resume_spec`: args
`["--resume", id]`; cwd = session `cwd` if it exists, else `home`; subagent → `Subagent` (button
disabled: "resume the parent"); missing claude → `ClaudeNotFound` (UI shows where it looked).

**Tests:** `echoes_uppercased`, `resize_reported`, `exit_code_reported`, `kill_stops_process`;
`args_and_cwd`, `missing_cwd_falls_back_to_home`, `subagent_rejected`; UI
`writes_keystrokes_via_api`, `renders_incoming_data`, `open_in_terminal_disabled_for_subagent`.

- [ ] Blind-test protocol → green → check → task file done.

### P1-T15: Cross-platform and real-data verification

- [ ] `cargo xtask check` on macOS; `cargo xtask linux`; `cargo xtask windows-check` → PASS.
- [ ] Windows/macOS/Linux runtime: CI matrix once the repo is published (user's choice); until then
  this item stays open in the task file.
- [ ] Perf: `cargo nextest run -p simargl-index --release --run-ignored only` → PASS; cold launch to
  interactive sidebar < 1 s (10 runs, release build) on macOS.
- [ ] Real data: sidebar shows the current count of `*.jsonl` outside `*/subagents/` (156 today)
  with subagents nested; searching a known file name finds its session; appending in a live CLI
  session updates the list < 1 s.
- [ ] Resume in a repository with user hooks: `claude --resume` starts, the user's SessionStart message appears,
  the user's prompt hook runs on the first prompt.
- [ ] `docs/verification/plan-1.md`; final whole-branch review (superpowers:requesting-code-review);
  changelog fragment; `cargo xtask changelog` for `0.1.0`.
