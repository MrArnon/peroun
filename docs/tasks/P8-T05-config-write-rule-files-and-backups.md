---
id: P8-T05
title: "Config write rule, files and backups"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T03]
test_commit: null
feat_commit: null
---

# P8-T05: Config write rule, files and backups

Lane B, branched from lane A's reviewed P8-T03 commit. Plan:
`docs/plans/plan-8-agent-configuration.md`; spec Sections 4, 7 and 8. Every config write goes
through this task's code: previews of the exact bytes, the roots, the checks again at the write,
the native confirmations, backups, new files and deletes, and the editor's saves of `Config` ids.

## Files

- Modify: `app/src-tauri/src/config/{write,previews,backups,consent,files}.rs` (the stubs' bodies
  and the commands `config_preview`, `config_save`, `config_open`, `config_check`, `config_new`,
  `config_delete`, `config_backups`, `config_restore`, `config_forget_backups`,
  `config_pick_folder`), the `create` function in `crates/peroun-edit/src/save.rs`, the `writable`
  and `editor_save_with` functions in `app/src-tauri/src/editor/save.rs` (the `Config` branch only),
  `docs/adr/<n>-agent-configuration-writes.md` (written; status "Accepted")
- Tests: new `app/src-tauri/tests/{config_write,config_backups}.rs`, `crates/peroun-edit/tests/create.rs`;
  every test makes its config directory, projects and backup folder under a temporary folder and
  passes a fake `Consent` that records what it was asked
- Changelog: `changelog.d/agent-configuration-backups.added.md` ("Peroun keeps the last ten
  versions of every agent configuration file it saves, and can restore them.")

## Behaviour

### The roots

- `check_target(path, roots, known)` answers where a write may land, by spec Section 8: the path's
  canonical form (for a file that does not exist yet, the canonical form of its nearest existing
  folder joined with the remaining plain names) must lie inside the canonical config directory
  (`WriteRoot::Config`), inside `<k>/.claude/` of a canonical known folder `k` (`ProjectConfig(k)`),
  or be exactly `<k>/CLAUDE.md` or `<k>/CLAUDE.local.md` (`ProjectInstructions(k)`). It refuses,
  with the matching fixed line: a path under a managed folder (`TEXT_MANAGED`, even when it is also
  under a root); a path with a `.git` component (`TEXT_OUTSIDE`); a path whose own form lies under a
  root while its canonical form does not (`TEXT_LINKS_OUT`); anything else (`TEXT_OUTSIDE`). It
  runs at every preview and again at every write, with the known folders of that moment.
- Folders Peroun creates (`agents/`, `commands/<ns>/`, `skills/<name>/`, `output-styles/`,
  `<k>/.claude/`) are made one level at a time, each checked with `symlink_metadata` to be a plain
  folder before the next, below an existing root folder; the config directory itself is never
  created.

### Previews

- `config_preview(target, edits, baseHash)`: the level's settings file (local
  `<k>/.claude/settings.local.json`, project `<k>/.claude/settings.json`, user
  `<config>/settings.json`; managed and command line answer `TEXT_MANAGED`) is checked, read up to
  `MAX_SETTINGS_BYTES` (a missing file is `{}` and a final line end, base `None`), and compared with
  `baseHash` (a mismatch answers a preview with the problem `TEXT_CONFLICT` and no id). The
  `SettingsEdit`s map to `peroun_config::Edit`s; `replaceHidden` sets a string at a path whose value
  is masked now, and any other edit at or under such a path is refused ("Hidden values can only be
  replaced"), so a masked value is kept by the core's own copy. `apply`, `parse`, `settings` and the
  duplicate check run on the result; `commands` of the old and new value give the added or changed
  commands; the `env` values added or changed whose name or value looks secret give the names to
  confirm; the diff is `peroun_git`'s no-index diff of `masked_text` old and new (the editor's
  compare path, its limits and time-out), labelled with the file's name and level.
- The answer holds `problems`, `commands` (as the confirmation will show them), `reach` from
  `notice::reached` (empty until lane D), and a `previewId` only when there are no problems: the core
  holds `Held { path, level, folder, kind, base_hash, bytes }` under `prv-<16 hex digits>`, at most
  `MAX_PREVIEWS` (the oldest dropped), each for `PREVIEW_TTL`.
- `config_check(viewerId, text, lineEnds)` does the same for an editor tab of a `Config` id: the text
  is encoded as `editor_save` would, checked (`settings` for a settings file, `check_markdown` for a
  Markdown file, whose warnings go to `warnings` and do not stop the save), and diffed masked; it
  holds nothing (`previewId: null`), since the editor saves its own text.

### The save

- `config_save(previewId)` takes the held preview (gone or expired: "The review expired; review it
  again"), then, under the one config writer lock: `check_target` again; reads the file again and
  answers `{ kind: "conflict" }` when its SHA-256 is not the held base (or the file appeared or went
  since); runs the checks again on the held bytes (`{ kind: "invalid", problems }` on any problem);
  recomputes the added or changed commands from the bytes and asks `consent.confirm_commands`, and
  the secret-looking new values and asks `consent.confirm_secret` (either `false`:
  `{ kind: "cancelled" }`, nothing written); calls `backups.before(path)`; writes (a replace through
  `peroun_edit::save::save` with the held base, a new file through `create`, a delete through
  `remove_file` after the backup); computes the categories with `peroun_config::applies::changed`
  (or the item's kind for Markdown) and calls `announce`; answers `{ kind: "saved", itemId }` with
  the item's id from `ids.issue`. Any failure after the backup leaves the file as it was and answers
  the fixed line of the failure (Plan 5's: "The file is read-only", "The file is in use by another
  program", "The file could not be saved").
- `NativeConsent` shows the spec's dialogs with the system's message dialog: "Cancel" first and the
  default, the action button second; every hidden or control character of a command shown as
  `<U+XXXX>`; one dialog per save that lists every command or every name. Its answer is the dialog's
  return value in the core.

### The editor's saves

- `config_open(itemId)`: the id's path must pass `check_target` (or be managed, which opens
  read-only); a settings file that holds a masked value answers `TEXT_SECRET_FILE`; else
  `admit_config(path, root)` grants it with the `Config` origin, the id is pinned, and the canonical
  path is answered, which the workspace then opens as any granted file. The
  editor's read-only line for such an id is `TEXT_MANAGED` or `TEXT_LINKS_OUT` when they apply.
- `writable` answers, for a `Config` id, the result of `check_target` at that moment; `editor_save_with`
  for a `Config` id runs, after Plan 5's own checks and before its write, the checks on the encoded
  bytes (`SaveOutcome::Invalid`), the confirmations (`SaveOutcome::Cancelled`) and the backup, and
  after the write `announce`. Every other id saves exactly as before.

### New files and deletes

- `config_new(level, folder, kind, name)`: `name` must match `NAME_PATTERN`; for a command it may be
  up to `MAX_NEW_DEPTH` names joined by `/` (folders) before the file's name. The path comes from the
  kind and level (agent `agents/<name>.md`, command `commands/<ns>/<name>.md`, skill
  `skills/<name>/SKILL.md`, output style `output-styles/<name>.md`, memory `<name>.md` in the
  project's memory folder; instructions ignore `name`: user `<config>/CLAUDE.md`, project
  `<k>/CLAUDE.md`, local `<k>/CLAUDE.local.md`), under `<config>` for user and memory and
  `<k>/.claude/` for project and local. An existing file answers a preview with the problem
  `TEXT_EXISTS`. The bytes are the spec's Section 7 templates with LF line ends; the preview's diff
  runs from empty; the save creates the folders and the file.
- `config_delete(itemId)`: a preview whose diff runs to empty and whose save backs the file up and
  removes it; a skill's `SKILL.md` is deleted with its folder only when the folder holds nothing
  else (`TEXT_SKILL_FILES` otherwise); a settings or instruction file may be deleted; a memory
  folder never is.
- `create(path, bytes, private)` opens the path with create-new semantics (never following a link;
  `O_NOFOLLOW` on Unix), mode `0600` when `private` (settings files) and the default otherwise,
  writes, flushes and, on Unix, flushes the folder; an existing path answers `EditError::Exists`;
  any failure after the open removes the partial file.

### Backups

- `Backups::before(path, now_ms)` copies the file's current bytes (nothing for a file that does not
  exist) to `<dir>/<id>/<ms>[-<n>].bak`, `<id>` the first 16 hex digits of the SHA-256 of the
  canonical path, with `<dir>/<id>/path` holding that path (UTF-8, written once); folders `0700`,
  files `0600` on Unix; skips the copy when the newest backup's bytes are equal; then keeps the
  newest `BACKUPS_PER_FILE` of that file and removes the oldest backups of any file until all fit in
  `MAX_BACKUP_BYTES`. `<dir>` is `<app data>/config-backups`; a save whose `backups.dir()` lies
  inside the config directory or a known folder answers "The file could not be saved" and writes
  nothing.
- `config_backups(itemId)` lists them newest first (`id` the file's stem, `ms`, `bytes`);
  `config_restore(itemId, backupId)` answers a preview whose bytes are the backup's and whose base is
  the file's current hash (a missing file: base `None`, the save creates it); `config_forget_backups`
  removes that file's folder.
- `config_pick_folder()` opens the core's folder dialog and answers the canonical absolute path, or
  `null`; nothing is granted by it.

### The ADR

`docs/adr/<n>-agent-configuration-writes.md`: context (Plan 3's rejection of direct writes, why the
agent's files have no command), the options (the agent's tool, a hidden session, direct writes),
the decision (spec Decisions 1, 9, 10, 11, 22, 27 and 28: the roots, previews of exact bytes,
confirmations in the core, backups outside the config directory, ids instead of paths), and the
consequences; ADR 0014 gains a "See also" line through `docs/adr/README.md` only.

## Interfaces

As P8-T02 placed them: `check_target`, `WriteRoot`, `WriteDeps`, `save_with`, `Held`, `Previews`,
`Backups`, `Consent`, `NativeConsent`, `CommandChange`, `Written`, the shared types `Preview`,
`ConfigSaved`, `Backup`, `SettingsEdit`, `ConfigTarget`; `peroun_edit::save::create`,
`EditError::Exists`; `ViewerState::admit_config`; `SaveOutcome::{Invalid, Cancelled}`; the `TEXT_*`
lines and the host limits.

## Tests

- `every_root_is_writable`: a file in the config directory, in `<k>/.claude/`, and `<k>/CLAUDE.md`
  and `<k>/CLAUDE.local.md` of a known folder.
- `paths_outside_the_roots_are_refused`: `<k>/notes.md`, a sibling of the config directory, `..`
  components, a folder that is not known.
- `links_out_of_a_root_are_refused` (Unix; Windows when links can be made): a file and a folder
  under a root that link out.
- `git_folders_are_refused`: `<k>/.claude/.git/config` and a config directory holding `.git`.
- `managed_folders_are_refused`: a managed folder placed under the config directory by the test's
  roots.
- `a_folder_no_longer_known_is_refused`: known at the preview, not at the save.
- `previews_hold_the_exact_bytes`: the bytes written equal the held bytes, and a different file's
  preview id is refused.
- `previews_expire_and_are_capped`: `PREVIEW_TTL` with an injected clock; `MAX_PREVIEWS` + 1 drops
  the oldest.
- `save_checks_the_hash_again`: a file changed, created or removed after the preview answers a
  conflict and is not written.
- `checks_run_again_at_the_save`: a held preview whose bytes fail the checks (made through the
  editor path with a bad text) answers `invalid` and writes nothing.
- `new_commands_need_confirmation`: a new hook, a changed status line and an E7 key each ask once,
  listing every command; "Save" writes.
- `removed_commands_ask_nothing`.
- `cancelled_dialogs_change_nothing`: commands and secret values, each cancelled: no write, no
  backup, no notice.
- `secret_values_need_confirmation`: a new `env` value under `API_TOKEN` and a JWT-shaped value
  under `FOO` ask, naming the variables, never the values.
- `create_never_replaces` (`crates/peroun-edit/tests/create.rs`): an existing file, a link at the
  path, and a partial write removed after a failure.
- `settings_files_are_created_private` (Unix): `0600` for a new settings file, the default for an
  agent file.
- `folders_are_created_one_level_at_a_time`: `commands/a/b/` made under the config directory; a
  link in the way stops it.
- `new_items_use_their_templates`: each kind's bytes, path and level; instructions take fixed names.
- `names_are_checked`: `NAME_PATTERN` and `MAX_NEW_DEPTH` at N and N + 1; `../x`, `A`, `-x`.
- `deletes_keep_a_backup`.
- `skills_with_other_files_are_not_deleted`.
- `backups_are_made_before_each_write`: replace, delete and restore.
- `equal_backups_are_not_repeated`.
- `backups_are_pruned_by_count_and_bytes`: `BACKUPS_PER_FILE` + 1 and `MAX_BACKUP_BYTES` + 1.
- `restore_goes_through_the_write_rule`: a restore is a preview, backs up the current file, and is
  refused outside the roots.
- `backups_stay_out_of_the_config_dir`: a backup folder inside the config directory or a known
  folder makes the save answer "The file could not be saved" and write nothing.
- `one_config_write_at_a_time`: two saves from two threads never interleave (the second sees the
  first's hash and answers a conflict).
- `config_open_grants_config_origin`: the viewer id's origin is `Config`; a managed file opens
  read-only with `TEXT_MANAGED`.
- `settings_with_secrets_do_not_open_as_text`.
- `editor_saves_of_config_ids_are_checked`: a bad JSON text answers `invalid`, a new hook asks, a
  good save backs up and calls `announce`; an ordinary id saves as before.
- `form_edits_keep_line_ends`: a CRLF settings file keeps CRLF through a form save.
- `hidden_values_are_kept_or_replaced`: a save that touches another key keeps the hidden value byte
  for byte; `replaceHidden` replaces it; a `set` under it is refused.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; write the ADR; `cargo xtask check`.
- [ ] Commits `test(P8-T05): …` and `feat(P8-T05): …`; review; set this task `done`.
