---
id: P8-T12
title: "Verification and 0.11.0"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T03, P8-T04, P8-T05, P8-T06, P8-T07, P8-T08, P8-T09, P8-T10, P8-T11]
test_commit: 8dc070de6c226b6340f58bc4c8cd390a4dadffb3
feat_commit: cd4ef952d8403f00fd367ae8bee821c4a3d70648
---

# P8-T12: Verification and 0.11.0

Runs on `main` after every lane of Plan 8 has merged. The browser demo with the test browser driver,
headless, is used for the visual check, as for 0.9.0. Tag and push without asking, as the owner said
for each release.

## Files

- Create: `docs/verification/plan-8.md`, `app/src-tauri/tests/config_end_to_end.rs` (below)
- Modify: `app/ui/src/demo/**` (new scenes and a mocked core for the config commands),
  `app/ui/tests/demo/**` (their keys), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md`, `docs/architecture.md`, `README.md` (features, and the version in the Linux
  commands), `CHANGELOG.md`, `changelog.d/**` (fragments removed), `docs/tasks/*.md` front matter
- Version 0.11.0 (or the minor after the release Plan 8 started from, spec Decision 36) in the files
  the previous release changed, plus `crates/peroun-config/Cargo.toml`
- Screenshots stay outside the repository (for example `/tmp/peroun-8-shots/`).

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names (`alpha/`, `beta-project/`,
`reviewer.md`) served by the demo's mocked core, each reachable as `demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `config-settings` | The Settings tab for a project: five levels, a model overridden, permission rules at two levels, a hidden environment value |
| `config-hooks` | The Hooks tab with hooks at two levels, one off, a managed hook, the all-hooks line |
| `config-files` | The Files tab with every group, a shadowed agent and a front matter problem |
| `config-form` | The Permissions form open on the project level |
| `config-review` | The review dialog with a diff, a command to confirm and "Reaches 2 open sessions; 1 needs a restart" |
| `config-run` | A test-run result that blocks, with both outputs and a cut line |
| `config-editor` | A `CLAUDE.md` in an editor tab with the review dialog open before a save |
| `config-notice` | A chat with the restart notice and the session menu's "Restart session" |

### Browser checks

On the demo build with the test browser driver, headless: every new scene plus `chat`, `settings`
and
`editor`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll assertions of
P3-T18 at each size; in `config-form`, `config-review` and `config-run` no element sticks out of its
box; the network log of a fresh load shows none of `ConfigView`, `ConfigForms`, `HookEditor`,
`ConfigDiff` or `configShared`; with each new scene open the log shows no request outside the app's
origin, and neither does it while the check interacts: switching tabs and folders in the view,
"Review" in `config-form`, "Save" and "Cancel" in `config-review`, "Run" in `config-run`, ⌘S in
`config-editor`. Findings are fixed in one wave and shot again.

### Cross-lane tests

Before the release, `app/src-tauri/tests/config_end_to_end.rs` checks what no single lane could,
with a temporary config directory and project, a fake `Consent`, lane D's
`app/src-tauri/tests/fake-sidecar-config.mjs` (which answers `config/resolve` from
`fixtures/config/provenance/`) and an `AgentHost` on it with two open default-agent sessions, one
in the project and one elsewhere, built as `app/src-tauri/tests/agent_host_calls.rs`'s `host_with`
builds its host and starts its sessions (the signatures are in Interfaces below). Each test calls
the function the command itself calls, with a `ConfigDeps`
whose `announce` is `|w| notice::announce_with(&host, &live, w)` and an `OverviewDeps` whose
`provenance` is `|cwd| provenance::resolve_with(&host, cwd)`:

- `editor_save_of_a_config_file_is_backed_up_and_announced`: `editor_save_routed` of a `Config` id
  for a project settings file that adds a hook asks the fake once; on "Save" the file is written, a
  backup exists, and the session in the project gets the restart notice while the other does not.
- `file_tree_save_of_a_config_file_is_checked_end_to_end`: the same file granted as the file tree
  grants it, saved through `editor_save_routed`, asks, backs up and announces the same way.
- `hook_off_and_on_end_to_end`: `hook_set_on_with` false then `save_with`, then `overview_with`
  lists the hook as off from its record; on again, saved: the file's parsed value equals the one
  before, and the hook is in the group with its matcher (at its end).
- `overview_uses_the_agent_s_order`: `overview_with` with the real provenance call names the
  winners the fixture's tiers give.
- `overview_lists_hooks_and_off_records`: hooks from every level and the off records, with their
  ids, and each id works in `hook_set_on_with`.
- `hook_rows_name_their_file` (moved from P8-T04, which cannot see lane B's hooks): hook and record
  ids start with their level's settings item id; a record and an identical live hook have
  different ids; a command with an embedded token shows it masked with `commandHidden`.

#### Interfaces

Copied verbatim from P8-T02 (and Plan 6's host, unchanged):

```rust
pub struct ConfigDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub state: &'a ConfigState, pub viewer: &'a ViewerState, pub consent: &'a dyn Consent,
    pub live: &'a [LiveSession], pub announce: &'a dyn Fn(&Written), pub now_ms: u64 }
pub struct OverviewDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub ids: &'a ids::ConfigIds, pub off: &'a off::OffRecords, pub live: &'a [LiveSession],
    pub profiles: &'a [(String, String)], pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String> }
impl ConfigState { pub fn new(backups_dir: PathBuf, records: PathBuf) -> ConfigState; }
pub trait Consent: Send + Sync {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool;
    fn confirm_secret(&self, names: &[String]) -> bool;
    fn confirm_run(&self, command: &str) -> bool; }
pub fn editor_save_routed(deps: &ConfigDeps, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;
pub fn save_with(deps: &ConfigDeps, preview_id: &str) -> Result<ConfigSaved, String>;
pub fn hook_set_on_with(deps: &ConfigDeps, hook_id: &str, on: bool) -> Result<Preview, String>;
pub fn overview_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<ConfigOverview, String>;
pub fn resolve_with(host: &AgentHost, cwd: &Path) -> Result<ConfigProvenance, String>;
pub fn announce_with(host: &AgentHost, live: &[LiveSession], written: &Written);
impl ViewerState { pub fn admit_config(&self, path: &Path) -> Result<(String, Granted), String>;
    pub fn admit(&self, path: &str, links: &ResolvedPaths, known: &[PathBuf])
        -> Result<(String, Granted), String>; }       // a file-tree grant: origin Known
// the host (Plan 6)
pub struct SidecarSpec { pub node: Option<PathBuf>, pub searched: Vec<PathBuf>,
    pub script: PathBuf, pub env: Vec<(String, String)> }
impl AgentHost { pub fn new(spec: SidecarSpec, emit: impl Fn(&str, Value) + Send + Sync + 'static)
        -> AgentHost;
    pub fn with_request_timeout(self, timeout: Duration) -> AgentHost;
    pub fn start(&self, req: StartRequest, claude: &Path, settings: Option<Value>)
        -> Result<String, String>;
    pub fn list(&self) -> Vec<LiveSession>; }
pub struct StartRequest { pub cwd: String, pub resume_id: Option<String>,
    pub permission_mode: Option<String>, pub profile_id: Option<String>,
    pub agent_id: Option<String> }                                     // agent/host.rs (Plan 6)
pub struct LiveSession { pub key: String, pub cwd: String, pub resume_id: Option<String>,
    pub agent_session_id: Option<String>, pub profile_id: Option<String>,
    pub permission_mode: Option<String>, pub state: String, pub agent_id: Option<String>,
    pub model: Option<String> }                       // agent/host.rs; `model` from P8-T02
pub enum WriteEnds { Lf, Crlf }                                         // editor/mod.rs (Plan 5)
pub struct Written { pub level: Level, pub folder: Option<PathBuf>, pub kind: ItemKind,
    pub categories: Vec<Category> }                                     // config/types.rs
pub enum ConfigSaved { Saved { item_id: String }, Conflict, Cancelled,
    Invalid { problems: Vec<Problem> } }       // config/types.rs; JSON `{ kind: "saved", itemId }`
pub struct Preview { pub preview_id: Option<String>, pub label: String, pub path: String,
    pub diff: FileDiff, pub problems: Vec<Problem>, pub warnings: Vec<String>,
    pub commands: Vec<String>, pub reach: Reach }                       // config/types.rs
pub struct Reach { pub sessions: u32, pub restart: u32, pub categories: Vec<String> }
```

The shared types' fields are the spec's Shared types (TypeScript) in snake case, as
`config/types.rs` holds them with `serde(rename_all = "camelCase")`; `FileDiff` is the Changes
view's type.

### Manual checks added to P2-T16

An "Agent configuration (0.11.0)" list, on macOS, Windows and Linux: the view on a real project with
the owner's real configuration (read-only checks first: levels, winners, hidden values); one form
change reviewed and saved, then restored from its backup; a hook added (the native confirmation's
wording, focus and keyboard), turned off and on, test-run with its sample, and a run that hits the
time limit; a `CLAUDE.md` edited in the editor with the review; a restart notice in an open session
and "Restart session"; a settings file kept in a dotfiles folder by a link (read-only); P8-S1's E9
rows.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`,
  each with its result and duration; the hosted Windows runner's result for the Windows-only tests.
- Bundle table: initial JS and CSS, and every new chunk (gzip -9), with the change from the release
  Plan 8 started from; initial JS within the plan cap (P8-T02's moved build plus 768 B); the gate
  reports no lazy chunk without a budget.
- Binary table: the release app binary on macOS arm64 against the previous release (file size only;
  the binary is never run), with the share of `peroun-config`; the installer sizes from the release
  workflow.
- Product-name sweep, as in P3-T18: no product or brand name in the app's text, the demo or the new
  documents.
- `docs/verification/plan-8.md`, in the shape of `plan-6.md`: date, machine, commit range, plan
  link;
  features, tasks, probe facts, gates, bundle, binary, browser checks and findings; the manual
  checks
  added; known limits (at least: changes made outside Peroun are not announced and show in the view
  up to 5 s late while it is visible; a settings file holding a secret-looking value is edited only
  through the forms; a value wrongly taken for a secret can only be replaced; backups of a settings
  file hold its secret values in clear in Peroun's data folder; a file linked outside its level is
  read-only; a test-run runs without the owner's folder and secrets, so a hook that needs them
  behaves differently; a command a hook starts in a new process group of its own may outlive the
  time limit on Unix, and its output after the run ends is not read; a test-run is not a sandbox
  and runs with the owner's file access; on Windows test-runs follow P8-S1's ruling; a config file
  opened from the file tree saves with the native confirmations and a backup but without the diff
  dialog; a settings file holding a secret-looking value does not open as text in the viewer
  either, though its git history in the Changes view still shows it; backups of a deleted file are
  listed only while the app runs; a hook turned back on may sit at another place in its group;
  the mode that skips every permission prompt is never set through Peroun; the native
  confirmation shows a code change's secret-looking values in full; a change too long for one
  confirmation is refused and must be saved in parts; a Markdown file under a config folder that
  names no kind opens read-only; turning a plugin on from the Plugins view now asks the same
  native confirmation first (spec Decision 56); the managed level is
  read-only and
  its hooks are not test-run; macOS and Windows managed paths rest on the documentation; other
  agents' configuration, plugin items, a skill's other files and imports wait for Plan 8b; the
  window between the last hash check and the rename, as in Plan 5).
- `CONTEXT.md` gains Config level, Config write rule, Preview (config), Turned-off hook, Test-run
  and Config backup; `docs/architecture.md` the configuration view, the write rule and the
  provenance call; `README.md`'s features agent configuration.
- `cargo xtask changelog 0.11.0`; delete the fragments it lists; the version; `cargo xtask tasks`;
  P8-S1, P8-T02 to P8-T12 and the umbrella P8-T01 done.
- Commits: `test(P8-T12): cross-lane configuration tests`, `docs(P8-T12): Plan 8 verification and
  manual checks`, then `chore(P8-T12): release 0.11.0`.
- Push `main`, then `git tag v0.11.0 && git push origin v0.11.0`; watch the release workflow until
  it
  publishes "Peroun 0.11.0"; then the tap and bucket as `docs/publishing.md` says, and the README's
  download links in a `docs:` commit, pushed.

## Tests

The demo scene keys and the cross-lane tests above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the interactions; one wave of fixes; shots again.
- [ ] The cross-lane tests, green.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
