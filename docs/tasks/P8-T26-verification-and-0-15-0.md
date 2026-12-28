---
id: P8-T26
title: "Verification and 0.15.0"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T16, P8-T18, P8-T20, P8-T22, P8-T23, P8-T25]
test_commit: 9d63c99694665c2e0735b55461951099c702b20f
feat_commit: fbc5ec7ea11959e6f5e9f2d10fb6d812d6019798
---

# P8-T26: Verification and 0.15.0

Runs on `main` after every lane of Plan 8b has merged and after 0.14.0 is out. The browser demo with
the test browser driver, headless, is used for the visual check, as for 0.11.0. Tag and push
without asking, as the owner said for each release.

## Files

- Create: `docs/verification/plan-8b.md`, `app/src-tauri/tests/config_follow_up_end_to_end.rs`
  (below)
- Modify: `app/ui/src/demo/**` (new scenes and the mocked core's new commands),
  `app/ui/tests/demo/**` (their keys), `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`,
  `CONTEXT.md`, `docs/architecture.md`, `README.md` (features, and the version in the Linux
  commands), `CHANGELOG.md`, `changelog.d/**` (fragments removed), `docs/tasks/*.md` front matter
- Version 0.15.0 (or the minor after the release Plan 8b starts from, spec Decision 33) in the files
  the previous release changed
- Screenshots stay outside the repository (for example `/tmp/peroun-8b-shots/`).

## Behaviour

### Demo scenes

New states in `app/ui/src/demo/scenes.ts`, synthetic names (`alpha/`, `beta-project/`,
`demo-tools@demo-market`, `reviewer.md`) served by the demo's mocked core, each reachable as
`demo.html?state=<id>`:

| State | Shows |
| --- | --- |
| `config-plugin-items` | The Files tab with a plugin's agent and command beside the levels' rows, and the Hooks tab's plugin hook |
| `config-imports` | An instruction row expanded to three imports (one missing, one outside), and a skill expanded to its files |
| `config-other-agents` | The Other agents tab with two agents, one file's masked text open |
| `config-run-session` | The test-run panel with a session chosen as the sample, and a result naming `bash.exe` |
| `config-move-key` | The Environment form's key move with its name field, and the review dialog with the warning |
| `config-deleted` | The deleted files list with two files and their backups |

### Browser checks

On the demo build with the test browser driver, headless: every new scene plus `config-settings`,
`config-hooks` and `chat`, in light and dark, at 1280×800, 900×700 and 1280×1200; the page-scroll
assertions of P3-T18 at each size; in `config-other-agents` and `config-move-key` no element sticks
out of its box; the network log of a fresh load shows none of `ConfigView`, `OtherAgentsTab`,
`ConfigForms`, `HookEditor` or `ConfigDiff`; with each new scene open the log shows no request
outside the app's origin, and neither does it while the check interacts: expanding a row, opening
an other agent's file, choosing a session sample, "Review" in the key move, restoring a deleted
file. Findings are fixed in one wave and shot again.

### Cross-lane tests

`app/src-tauri/tests/config_follow_up_end_to_end.rs` checks what no single lane could, with a
temporary config directory and project, a fake `Consent`, `ProfileKeys` over
`peroun_secrets::MemoryStore`, Plan 8's `app/src-tauri/tests/fake-sidecar-config.mjs` and an
`AgentHost` on it with two open default-agent sessions (one in the project, one elsewhere), built
as Plan 8's `config_end_to_end.rs` builds them:

- `outside_change_reaches_the_right_session_once`: a project `CLAUDE.md` written by the test (not
  through Peroun), then `OUTSIDE_SETTLE_POLLS` polls of the real `Watch` with `host.post_notice`,
  gives the session in the project one restart notice in its history and the other none.
- `outside_keybindings_change_is_not_announced`: with lane C's walker and lane D's `stamps`
  merged, `stamps` lists the user `keybindings.json`, and a change the test writes to it gives no
  open session a notice, as `Category::Keybindings` applies now (P8-S2's E9).
- `own_save_is_announced_once_only`: an `editor_save_routed` of the same file gives Plan 8's notice
  once, and the polls after it give nothing.
- `moved_key_reaches_the_profile_then_leaves_the_file`: `move_key_with` then `save_with` leaves the
  profile with the key in the store, the user settings without it, no file under the backups
  folder holding the value (the backup the save took included), and one environment notice.
- `ruled_level_refuses_forms_hooks_and_editor`: with the fake sidecar's provenance naming a user
  settings file outside the config directory, `overview_with` with `rulings: Some(&state.rulings)`
  (as `config_overview` builds it) rules the user level, and a form
  preview, `hook_set_on_with` and `editor_save_routed` of a user file are refused with the line.
- `plugin_items_from_the_fake_listing`: `plugin_items_with` over P8-S2's listing fixture placed in
  the temporary config directory gives the plugin's rows and hooks, read-only, with `plg-` ids
  that `config_delete`'s `delete_with` and `hook_set_on_with` answer as unknown, and
  `overview_with`'s rows are unchanged.
- `windows_test_run_end_to_end` (`#[cfg(windows)]`, the hosted Windows runner): a project hook run
  through `hook_run_with` with the fake `Consent` names `bash.exe` or `pwsh.exe`, answers its exit
  code and leaves no scratch folder.

#### Interfaces

Copied verbatim from P8-T14 and Plan 8 (P8-T02, P8-T12):

```rust
pub struct ConfigDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub state: &'a ConfigState, pub viewer: &'a ViewerState, pub consent: &'a dyn Consent,
    pub live: &'a [LiveSession], pub announce: &'a dyn Fn(&Written), pub now_ms: u64,
    pub keys: &'a dyn KeyStore }
pub fn editor_save_routed(deps: &ConfigDeps, id: &str, text: &str, base_hash: &str,
    ends: WriteEnds) -> Result<SaveOutcome, String>;
pub fn save_with(deps: &ConfigDeps<'_>, preview_id: &str) -> Result<ConfigSaved, String>;
pub fn hook_set_on_with(deps: &ConfigDeps<'_>, hook_id: &str, on: bool) -> Result<Preview, String>;
pub fn hook_run_with(deps: &ConfigDeps<'_>, temp: &Path, hook_id: &str, sample: &str)
    -> Result<Option<HookRun>, String>;
pub fn overview_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<ConfigOverview, String>;
pub fn move_key_with(deps: &ConfigDeps<'_>, item_id: &str, name: &str, profile_name: &str)
    -> Result<Preview, String>;
pub fn plugin_items_with(deps: &OverviewDeps<'_>, files: &PluginFiles,
    list: &dyn Fn(&Path) -> Result<PluginList, String>, folder: Option<&str>)
    -> Result<PluginItems, String>;
#[derive(Default)]
pub struct PluginFiles { /* plg-<n> → canonical file and plugin id, for the app run */ }
pub struct OverviewDeps<'a> { pub env: &'a Env, pub known: &'a [PathBuf],
    pub ids: &'a ids::ConfigIds, pub off: &'a off::OffRecords, pub live: &'a [LiveSession],
    pub profiles: &'a [(String, String)], pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>,
    pub rulings: Option<&'a rulings::Rulings> }                       // P8-T14
impl Watch { pub fn new() -> Watch; pub fn wrote(&self, path: &Path);
    pub fn poll_with(&self, env: &Env, known: &[PathBuf], live: &[LiveSession],
        post: &dyn Fn(&str, &str)); }
pub fn resolve_with(host: &AgentHost, cwd: &Path) -> Result<ConfigProvenance, String>;
pub fn announce_with(host: &AgentHost, live: &[LiveSession], written: &Written);
impl AgentHost { pub fn list(&self) -> Vec<LiveSession>; pub fn post_notice(&self, key: &str,
    text: &str); pub fn history(&self, key: &str) -> Result<Vec<Value>, String>; }
```

### Manual checks added to P2-T16

An "Agent configuration follow-up (0.15.0)" list, on macOS, Windows and Linux: plugin rows with
the owner's real plugins (read-only checks first); a skill's files and an instruction file's
imports; the other agents tab on a machine with their files (nothing written, values hidden); a
hook test-run on Windows through bash and `pwsh`, the confirmation naming the shell; a session
sample from a real session; a key moved to a profile and a session started with that profile; an
outside edit of `CLAUDE.md` with a session open and its notice; a deleted file restored after a
restart; P8-S2's E10 rows.

### Release

- Gates on merged `main`: `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`,
  each with its result and duration; the hosted Windows runner's result for the Windows-only tests
  (P8-T17's and `windows_test_run_end_to_end`).
- Bundle table: initial JS and CSS, and every changed or new chunk (gzip -9), with the change from
  0.14.0; initial JS within the plan cap (0.14.0's first chunk plus 128 B); the gate reports no lazy
  chunk without a budget.
- Binary table: the release app binary on macOS arm64 against 0.14.0 (file size only; the binary is
  never run); the installer sizes from the release workflow.
- Product-name sweep, as in P3-T18: no product or brand name in the app's text, the demo or the new
  documents (agent ids, file names and variables in code style are identifiers).
- `docs/verification/plan-8b.md`, in the shape of `plan-8.md`: date, machine, commit range, plan
  link; features, tasks, probe facts, gates, bundle, binary, browser checks and findings, cross-lane
  tests, the manual checks added; known limits (at least: other agents' files are read-only text,
  for the agents whose makers document them; plugin items are read-only and their hooks are not
  test-run; a backup the key move cannot read or rewrite keeps the key, and the save says how many;
  only the agent's key moves to a profile; a session sample is not masked, as the chat already
  showed its values, takes its fields from Peroun's history, keeps the scratch folder as `cwd` and
  covers tool, prompt and stop events; outside changes are told 5 to 15 s after they settle, only
  while a default-agent session is open, and never for changes that apply at once or for memory; a
  read-only ruling can be one overview old; a Windows test-run follows the agent's shell search as
  P8-S2 read it, and a process that breaks away from the job may outlive the run; imports outside
  the agent's folders and the known folder are listed, neither read nor opened from the view; at
  most 5,000 files are watched for outside changes).
- `CONTEXT.md` gains Plugin item, Import (instructions), Other agent's file, Read-only ruling,
  Outside change, Session sample and Key move; `docs/architecture.md` the plugin listing, the
  rulings, the watch and the Windows run; `README.md`'s features the follow-up.
- `cargo xtask changelog 0.15.0`; delete the fragments it lists; the version; `cargo xtask tasks`;
  P8-S2 and P8-T14 to P8-T26 and the umbrella P8-T13 done.
- Commits: `test(P8-T26): cross-lane configuration follow-up tests`, `docs(P8-T26): Plan 8b
  verification and manual checks`, then `chore(P8-T26): release 0.15.0`.
- Push `main`, then `git tag v0.15.0 && git push origin v0.15.0`; watch the release workflow until
  it publishes "Peroun 0.15.0"; then the tap and bucket as `docs/publishing.md` says, and the
  README's download links in a `docs:` commit, pushed.

## Tests

The demo scene keys and the cross-lane tests above; the rest is the checklist.

## Steps

- [ ] Gates on merged `main`; bundle and binary tables.
- [ ] Demo scenes and keys; browser checks with the interactions; one wave of fixes; shots again.
- [ ] The cross-lane tests, green, the Windows one on the hosted runner.
- [ ] Verification document, P2-T16 list, `CONTEXT.md`, architecture, README.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Push, tag, release workflow, tap, bucket, README links.
