---
id: P8-T11
title: "Config files in the editor and restart"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T10]
test_commit: null
feat_commit: null
---

# P8-T11: Config files in the editor and restart

Lane F, after P8-T10. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 7 and 9. A
config file opened from the view saves only after the review dialog; the session menu restarts an
open session so it reads its configuration again.

## Files

- Modify: the editor mount in `app/ui/src/viewer/ViewerView.tsx` (passing `beforeSave` for tabs with
  `config`), `app/ui/src/workspace/session-menu/SessionMenu.tsx` (the "Restart session" item), the
  restart path in `app/ui/src/workspace/Workspace.tsx` (`onRestart` for an open session)
- Tests: new `app/ui/tests/config-editor/**`, against mocks of `api.ts`, `config/configApi.ts` and
  `editor/editorApi.ts`
- Changelog: `changelog.d/restart-session.added.md` ("Restart session in the session menu closes an
  open session and resumes it, so it reads the agent's configuration again.")

## Behaviour

- **The review before a save.** For a viewer tab whose options carry `config`, `ViewerView` passes
  the editor `beforeSave(text, lineEnds)`, which calls `configCheck(id, text, lineEnds)` and shows
  `ConfigDiffSlot` with the answer: with problems, Save disabled, and closing answers `false`; else
  "Save" answers `true` (the editor then saves through `editor_save`, which the core checks again,
  confirms and backs up) and "Cancel" answers `false`, leaving the text unsaved and the cursor where
  it was. A `configCheck` that fails (the file is gone, the core refuses) shows its line in the
  dialog and answers `false`. The dialog and `configApi` load only for such tabs.
- **Ordinary tabs.** A tab without `config` passes no `beforeSave` and saves exactly as in 0.9.0.
- **Read-only reasons.** A `Config` file the core opens read-only shows the core's line (managed,
  links out) as Plan 5's read-only line; nothing new is drawn.
- **Restart session.** The session menu shows "Restart session" for an open session of the default
  agent (`agentId` null); during a turn it is disabled with "Stop the agent first"; ACP sessions do
  not show it. It calls `onRestart(key)`. The workspace's handler closes the session through the
  core (as closing its tab does, but keeping the tab) and starts it again with `resume` set to its
  agent session id in the same folder, profile, model and mode (`restartMode`, so a restart never
  widens permissions), in the same tab, carrying the chat with the line "Session restarted", as the
  existing restart of a closed session does; queued, unsent text stays in the composer.

## Interfaces

As P8-T02 placed them: `EditorProps.beforeSave`, `OpenFileOptions.config`, `ConfigDiffSlot` and its
props, `configCheck`, the `SessionMenu` prop `onRestart`, the workspace's restart helpers.

## Tests

- `config_files_open_in_edit_mode`: opening a path with `config: true` gives an editor tab in edit
  mode whose editor has a `beforeSave`.
- `config_save_reviews_first`: ⌘S calls `configCheck`, shows the dialog, and `editor_save` runs only
  after "Save".
- `problems_stop_the_save`: Save is disabled and `editor_save` is never called.
- `cancel_in_the_review_keeps_the_text`: the text stays unsaved.
- `ordinary_files_save_as_before`: a tab without `config` calls `editor_save` directly.
- `read_only_reasons_show`: the core's managed line shows as the read-only line.
- `restart_session_in_the_menu`: shown for a default-agent session, absent for an ACP session.
- `restart_is_disabled_during_a_turn`.
- `restart_resumes_by_id_in_the_same_tab`: the close, then a start with `resume` and the same mode,
  model and profile; the tab and the chat stay.
- `editor_loads_no_config_chunk_for_ordinary_files`: editing an ordinary file loads neither
  `ConfigDiff` nor `configShared`.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check` (initial JS within the plan cap).
- [ ] Commits `test(P8-T11): …` and `feat(P8-T11): …`; review; set this task `done`.
