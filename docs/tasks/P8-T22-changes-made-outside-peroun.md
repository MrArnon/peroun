---
id: P8-T22
title: "Changes made outside Peroun"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T21]
test_commit: c49f01263b45ba1e369d29a5d9e6a3a398bb56ca
feat_commit: 43c4907af13d3b13f9b1bb574f9a85340243be24
---

# P8-T22: Changes made outside Peroun

Lane D, after P8-T21. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 10
and the Research table "Files the agent writes itself" as P8-S2's E7 ruled it. While a
default-agent session is open, a change another program makes to a file the session read at its
start gives it one notice when a restart or a new session is needed.

## Files

- Modify: `crates/peroun-config/src/stamps.rs`, `app/src-tauri/src/config/watch.rs`
- Tests: new `crates/peroun-config/tests/stamps.rs`, `app/src-tauri/tests/config_watch.rs`
- Changelog: `changelog.d/config-outside-changes.added.md` ("Open sessions say when the agent's
  configuration was changed outside Peroun and needs a restart.")

## Behaviour

- **`stamps(roots, folders)`.** Without opening any file, by filtering P8-T14's `scan::walk_paths`
  (Plan 8's walk, its rules and caps; lane D never walks a folder itself): every user-level entry of
  one `walk_paths(roots, true, MAX_WATCHED_FILES)` with no project (`settings.json`, `CLAUDE.md` and
  the files under `agents/`, `commands/`, `skills/`, `output-styles/` and `rules/`), the only walk
  of the managed and user levels per call; `keybindings.json` joins by itself once lane C's walker
  lists it (P8-T20), so lane D's tests never name it and P8-T26 covers it; for each folder in
  `folders` (canonical, known), the project and local entries of `walk_paths(roots_with_project,
  false, left)`, `left` being what remains of `MAX_WATCHED_FILES`, which walks that folder's levels
  only, and no walk at all once nothing remains (P8-S2's M3) (`.claude/settings.json`,
  `.claude/settings.local.json`, `CLAUDE.md`, `CLAUDE.local.md`, `.claude/CLAUDE.md` and the item
  folders under `.claude/`). Memory entries, `projects/`, plugin folders and every other path are
  dropped. Each kept entry is a `FileStamp` (its level and kind as the walk names them, its size and
  modification time in ms from the metadata); a missing file is not listed. Sorted by path, user
  level first, then the folders in the order given; at most `MAX_WATCHED_FILES` in all, the rest
  left out (the poll never says more, since nothing would read it).
- **`Watch`.** Behind a mutex: per path its baseline (stamp, and for a settings file its parsed
  value up to `MAX_SETTINGS_BYTES`, else `None`), the stamp seen at the last poll and how many polls
  in a row it has been the same, and the folders being watched.
- **`poll_with(env, known, live, post)`.** The sessions are `live` without `agent_id` (the default
  agent); none means: clear the watched folders and return. Their folders, canonical and known,
  oldest session first, at most `MAX_WATCHED_FOLDERS`: "oldest" is the order of `live`, which
  `AgentHost::list` answers in creation order (`LiveSession` holds no start time), so `poll_with`
  keeps the order it is given and tests pass `live` oldest first. A folder not watched before joins
  with its
  files' current stamps as baselines and announces nothing; the same for the user level on the
  first poll. For each path: a stamp different from the baseline that has been the same for
  `OUTSIDE_SETTLE_POLLS` polls (counting this one) is a change, and the baseline becomes it; a path
  that appears or disappears counts as a change the same way. A settings change's categories are
  `applies::changed(old', new')`, where `old'` and `new'` are the two values with every top-level
  key on `SERVER_KEYS` removed, so a change of those keys alone (what Plan 3's plugin and
  marketplace commands write, and which Plan 3's views and plugin reload already handle) is no
  change; `Other` when either does not parse; a Markdown change's are its
  kind's (`Instructions`, `Agents`, `Commands`, `Skills`, `OutputStyles`), `Keybindings` for the
  keyboard settings. Categories whose `applies` is `Now` are dropped. For each remaining change,
  the sessions `notice::reached` names for a `Written` of that level, folder and kind; per session
  the categories of every change this poll, merged in Plan 8's order, in one line:
  `TEXT_NOTICE_OUTSIDE` when any needs a restart, else `TEXT_NOTICE_OUTSIDE_NEW`, the categories in
  Plan 8's words; `post(session key, line)` once per session per poll.
- **`wrote(path)`.** Sets the path's baseline to its stamp and value now (read after the write), and
  its settle count to zero, so a write by Peroun is never announced by the poll.
- **`start(app)`.** Spawns one thread named `config-watch` that sleeps `OUTSIDE_POLL_MS` and calls
  `poll_with` with the agent host's environment, the known folders, `host.list()` and
  `host.post_notice`; it stops when the app quits. The poll never runs on the main thread.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub struct FileStamp { pub path: PathBuf, pub level: Level, pub kind: ItemKind, pub bytes: u64,
    pub modified_ms: u64 }                                                        // stamps.rs
pub fn stamps(roots: &Roots, folders: &[PathBuf]) -> Vec<FileStamp>;
pub fn walk_paths(roots: &Roots, shared: bool, limit: usize)
    -> Vec<(PathBuf, Level, ItemKind, std::fs::Metadata)>;                 // P8-T14
pub fn scan(roots: &Roots) -> Scan;                                               // Plan 8
pub struct Watch { /* baselines, settling counts */ }
impl Watch { pub fn new() -> Watch; pub fn wrote(&self, path: &Path);
    pub fn poll_with(&self, env: &Env, known: &[PathBuf], live: &[LiveSession],
        post: &dyn Fn(&str, &str)); }                            // post(session key, line)
pub fn start(app: &AppHandle);
pub fn changed(old: &Value, new: &Value) -> Vec<Category>;                         // Plan 8
pub fn applies(c: Category) -> Applies;                                            // Plan 8
pub fn reached(written: &Written, live: &[LiveSession]) -> Vec<String>;            // Plan 8
impl AgentHost { pub fn list(&self) -> Vec<LiveSession>;
    pub fn post_notice(&self, key: &str, text: &str); }                           // Plan 8
```

## Tests

`app/src-tauri/tests/config_watch.rs` drives `poll_with` by hand (no thread, no clock) over a
temporary config directory and known folders, with `LiveSession` values and a `post` closure
that records calls:

- `stamps_cover_what_the_scan_lists` (`crates/peroun-config/tests/stamps.rs`): over a synthetic
  tree with every kind at both levels, the stamped paths equal the scan's item paths plus the
  fixed-name files, and hold no memory, `projects/` or plugin path.
- `baselines_announce_nothing`: the first two polls with an open session post nothing.
- `a_settled_change_is_announced_once`: a project `CLAUDE.md` edited between polls posts one
  restart line naming "instructions" to the session in the folder after `OUTSIDE_SETTLE_POLLS`
  polls, and nothing on the polls after.
- `unsettled_changes_wait`: a file edited on every poll posts nothing until it stays the same.
- `own_writes_are_not_announced`: a file changed and then passed to `wrote` posts nothing.
- `plugin_manager_writes_are_not_outside`: a user `settings.json` whose `enabledPlugins` and
  `extraKnownMarketplaces` change between polls, as Plan 3's `plugin enable` and `marketplace add`
  write them, posts nothing; the same change with `statusLine` added posts one restart line naming
  only the status line.
- `apply_now_categories_are_dropped`: a settings change of `permissions.allow` (as "Always allow"
  writes) or `env.FOO` posts nothing; one of `statusLine` posts a restart line.
- `memory_is_not_watched`: a file written under `<config>/projects/<slug>/memory/` posts nothing.
- `notices_reach_by_folder`: a user-level change reaches every default-agent session; a project
  change reaches the session in the folder, not the one elsewhere, and never an ACP session.
- `one_notice_per_session_per_poll`: two files changed in one poll give one line with both
  categories.
- `new_session_categories_say_so`: a change of `model` alone gives `TEXT_NOTICE_OUTSIDE_NEW`.
- `deleted_and_new_files_count`: a command file removed, and one added, each give a "commands"
  restart line.
- `poll_stops_without_sessions`: with no session, a change posts nothing, and a session opened
  later takes the new state as its baseline.
- `watched_folders_are_capped`: `MAX_WATCHED_FOLDERS` + 1 sessions in different folders watch the
  oldest `MAX_WATCHED_FOLDERS`.
- `watched_files_are_capped` (`crates/peroun-config/tests/stamps.rs`): item files spread over the
  user level and several folders (each kind under Plan 8's per-kind cap) totalling
  `MAX_WATCHED_FILES` are all stamped; one more file stamps `MAX_WATCHED_FILES`, the last folder's
  last path left out.
- `the_walk_stops_at_the_cap` (`stamps.rs`): with a user level of `MAX_WATCHED_FILES` files and
  two folders, `stamps` answers the user files only, the same list `walk_paths(roots, true,
  MAX_WATCHED_FILES)` gives, and with one user file fewer it answers that list plus the first
  folder's first file only.
- `the_user_level_is_walked_once` (`stamps.rs`): `stamps` over `MAX_WATCHED_FOLDERS` folders lists
  each user-level path exactly once, before every folder's paths.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T22): …` and `feat(P8-T22): …`; review; set this task `done`.
