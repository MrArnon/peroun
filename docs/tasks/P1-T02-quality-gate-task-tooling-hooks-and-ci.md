---
id: P1-T02
title: "Quality gate, task tooling, hooks and CI"
plan: plan-1-foundation
status: done
depends_on: [P1-T01, P1-S1]
test_commit: 3337c0a
feat_commit: ad3cf05
---

# P1-T02: Quality gate, task tooling, hooks and CI

**Files:** workspace `Cargo.toml` (`[workspace.lints]`), `rust-toolchain.toml` (`stable`, components
`rustfmt clippy llvm-tools-preview`), `rustfmt.toml`, `clippy.toml`, `deny.toml`, `taplo.toml`,
`typos.toml`, `.config/nextest.toml`, root `package.json` (workspaces `["app/ui"]`, devDeps Biome,
markdownlint-cli2, typescript; the npm license check is xtask's own scan — ADR 0007), `biome.json`,
`.markdownlint-cli2.jsonc`, `schemas/task.schema.json`,
`xtask/src/{lib.rs,main.rs,check.rs,tasks.rs,hooks.rs,prereqs.rs,changelog.rs}`,
the Tauri app shell `app/src-tauri/` and `app/ui/` (see Skeleton),
`.github/workflows/ci.yml`, `.github/dependabot.yml`; Tests: `xtask/tests/{tasks.rs,commit_msg.rs,changelog.rs}`.

**Interfaces (Produces):**

```rust
pub enum Status { Planned, Todo, InProgress, Blocked, Done }
pub struct TaskFile { pub id: String, pub title: String, pub plan: String, pub status: Status,
    pub depends_on: Vec<String>, pub test_commit: Option<String>, pub feat_commit: Option<String>,
    pub path: PathBuf }
pub enum TaskError { Parse { path: PathBuf, msg: String }, DuplicateId(String),
    UnknownDependency { id: String, dep: String }, DependencyCycle(Vec<String>),
    DoneWithoutFeatCommit(String), BadIdFormat(String) }
pub fn load_tasks(dir: &Path) -> Result<Vec<TaskFile>, Vec<TaskError>>;
pub fn render_progress(tasks: &[TaskFile]) -> String;
pub fn check_commit_msg(msg: &str) -> Result<(), String>;
pub fn assemble_changelog(fragments_dir: &Path, version: &str, date: &str, changelog: &str) -> String;
```

**Skeleton (orchestrator, before the test author):** workspace `Cargo.toml` with members
`crates/*`, `app/src-tauri`, `xtask`; `xtask/Cargo.toml` with an empty `src/lib.rs` and a stub
`src/main.rs`; the Tauri 2 app from `create-tauri-app` (react-ts, identifier `dev.simargl.app`,
window title "Simargl") moved into `app/src-tauri` and `app/ui`, with Vitest and one smoke test
`app/ui/tests/smoke.test.tsx::renders_app_title`. xtask is a library plus a binary so its tests can
import it.

**Behaviour:**

- `load_tasks` reads `docs/tasks/*.md` except `README.md`; front matter between `---` lines; id
  regex `^P\d+-(T\d{2}|S\d)$`; errors collected, not first-only.
- `render_progress`: lines `| Id | Title | Plan | Status | Depends on |` and
  `| --- | --- | --- | --- | --- |`, then one row per task sorted by `plan` then `id` (string
  order): `| [<id>](<file name>) | <title> | <plan> | <status> | <deps joined ", " or "—"> |`;
  then a blank line and one line per plan number (numeric order, from the id's `P<n>`):
  `- Plan <n>: <done>/<total> done`; ends with a newline. Status is written as in the front
  matter (`in-progress`). `cargo xtask tasks` writes it between `<!-- progress:start -->` and
  `<!-- progress:end -->` in `docs/tasks/README.md`;
  `done` requires `feat_commit`; `test_commit` may stay null (non-TDD tasks);
  `cargo xtask check` fails when that block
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
  floors (≥ 80 % lines for each `crates/*` crate and for `app/ui`; xtask and `app/src-tauri` are
  reported, not gated). A step whose target does not exist yet (no `crates/*`) prints `skipped`
  and passes. `--fast` = formatters, Biome, typos, tasks.
- `cargo xtask prereqs` prints each missing tool with its install command for the current OS; exit
  1 if any missing. `cargo xtask hooks` writes `.git/hooks/pre-commit` (`cargo xtask check --fast`)
  and `commit-msg` (`cargo xtask commit-msg <file>`).
- CI: as in Part A.

**Tests:** `loads_valid_tasks`, `collects_all_errors`, `rejects_bad_id`, `unknown_dependency`,
`dependency_cycle`, `done_requires_feat_commit_only`, `ignores_readme`, `progress_table_sorted_and_counted`,
`progress_render_is_deterministic`; `commit_msg_accepts_conventional_with_signoff`,
`commit_msg_rejects_missing_signoff`, `commit_msg_rejects_unknown_type`,
`commit_msg_rejects_long_summary`, `commit_msg_accepts_git_merge_and_revert`;
`changelog_groups_fragments_in_order`, `changelog_inserts_below_unreleased`,
`changelog_ignores_unknown_kind`.

- [x] Blind-test protocol for the xtask library tests → green.
- [x] Negative checks, each on a throwaway branch, each → `cargo xtask check` FAIL naming the step:
  misformatted Rust, a Biome lint error, a misspelled word, broken task front matter, a stale
  progress table, a GPL crate added. Delete the branches.
- [x] `cargo xtask hooks`; a commit without sign-off is refused by the hook.
- [x] `actionlint` passes on `ci.yml`.
