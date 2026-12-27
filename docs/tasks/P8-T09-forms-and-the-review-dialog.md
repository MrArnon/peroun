---
id: P8-T09
title: "Forms and the review dialog"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T08]
test_commit: null
feat_commit: null
---

# P8-T09: Forms and the review dialog

Lane E, after P8-T08. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 2, 4, 7 and 8.
The lazy `ConfigForms` for the settings sections, new files, deletes and backups, and the lazy
`ConfigDiff` review dialog every save passes through. Lane F branches from this task's reviewed
commit.

## Files

- Modify: `app/ui/src/config/{ConfigForms,ConfigDiff}.tsx` (the placeholders' bodies)
- Create: `app/ui/src/config/forms/**`
- Tests: new `app/ui/tests/config-forms/**`, against a mock of `config/configApi.ts`
- Changelog: `changelog.d/agent-configuration-forms.added.md` ("Edit the agent's permissions,
  environment, model, status line and output style per level, and review every change as a diff
  before it is saved.")

## Behaviour

- **Every form** edits one writable level (a level select among the writable ones, the current one
  first), starts from that level's `SettingsView`, builds `SettingsEdit`s only for what the owner
  changed, checks each field by `config/limits.ts` before sending (the field's error inline,
  "Review" disabled), and "Review" calls `configPreview(target, edits, baseHash)` and opens
  `ConfigDiff` with the answer; a form with no change has "Review" disabled. A level whose settings
  view has a `problem` shows it and no form.
- **Permissions.** Three lists, Allow, Ask and Deny, each row a rule string with Edit, Remove, Move
  up and Move down (the keyboard: the row's buttons, no drag needed), and "Add rule"; the default
  mode as a radio group of "Not set", `default`, `acceptEdits` and `plan`, with `bypassPermissions`
  shown as the current value when set ("Set as text; Peroun does not offer it") and never offered;
  extra folders with "Choose folder…" (`configPickFolder`) or a typed absolute path, and Remove.
- **Environment.** Rows of name and value; a `hidden` value shows "Hidden" with "Replace value" (a
  password field whose text is sent once as `replaceHidden` and cleared) and Remove; a plain value
  is a text field; "Add variable". Names are checked by `ENV_NAME_PATTERN`, duplicates refused.
- **Model, status line, output style.** A text field or "Not set" for the model; for the status line
  the command (a multi-line code field) and padding, or "Not set"; for the output style a select of
  the built-in names P8-S1 listed (in `config/limits.ts`) and every output style item of the
  overview, or "Not set".
- **New, delete, backups.** "New…" asks the name (checked by `NAME_PATTERN`; commands allow
  `MAX_NEW_DEPTH` folders joined by `/`) and the level, then `configNew`; "Delete" asks "Delete
  `<name>` from <Level>? A backup is kept." with "Cancel" first, then `configDelete`; "Backups…"
  lists `configBackups(id)` newest first (time and size), each with "Review restore"
  (`configRestore`), and "Delete backups" (`configForgetBackups`, after the same kind of question).
  Each answer opens `ConfigDiff`.
- **The review dialog.** A modal dialog titled "Review changes to `<label>`" with the path in code
  style, the diff (the Changes view's diff component, loaded as it loads it), then: the `problems`
  as a list (each with its key path) and Save disabled when there is any; the `warnings`; the
  `commands` ("This change adds a command the agent will run; you will be asked to confirm it"); and
  the reach ("Reaches 2 open sessions; 1 needs a restart", or nothing for none). "Cancel" first and
  focused; "Save" calls the caller's `onSave`, shows `busy`, and the caller's `outcome` line when it
  is not saved (`conflict`: "The file changed since it was read; review it again", with "Review
  again" that makes the preview anew; `cancelled`: "Not saved"; `invalid`: the problems). On
  `saved` the dialog closes, the form closes, and the view reads again; for a new file the view
  then calls `configOpen(itemId)` and opens the answered path in an editor tab. Escape cancels; focus
  returns to the control that opened it.
- **Text.** Diffs, values, names and problems are text nodes with visible marks.

## Interfaces

As P8-T02 placed them: `ConfigForms` and `ConfigDiff` with their slot props, `FormRequest`, the
wrappers and types, the limits.

## Tests

- `permission_lists_edit_and_reorder`: adding, editing, moving and removing rules sends `insert`,
  `set` and `removeAt` edits on the right paths.
- `default_mode_never_offers_bypass`: the radios hold four choices; a file with `bypassPermissions`
  shows its line.
- `extra_folders_through_the_dialog`: `configPickFolder` fills the row; a relative path is refused
  inline.
- `env_rows_hide_secret_values`: a hidden row shows "Hidden", no value in the DOM.
- `replace_value_is_write_only`: the field's text goes out once as `replaceHidden` and is cleared.
- `model_and_status_line_forms`: set and "Not set" send `set` and `remove`.
- `output_style_offers_found_and_built_in`.
- `forms_check_limits_before_sending`: a rule of `MAX_RULE_CHARS` + 1 and a bad variable name keep
  "Review" disabled and send nothing.
- `review_dialog_shows_diff_problems_and_reach`.
- `problems_disable_save`.
- `save_reports_conflict_and_cancel`: each outcome's line; "Review again" asks for a new preview.
- `new_and_delete_go_through_review`: `configNew` and `configDelete` after the questions; a name
  outside `NAME_PATTERN` is refused inline.
- `backups_list_and_restore`.
- `new_files_open_after_creation`: a saved new item is opened through `configOpen` and the view's
  `openEditor`.
- `forms_and_review_are_lazy`: neither chunk loads with the view alone.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec.
- [ ] Implement until green; `cargo xtask check` (`ConfigForms` within 10 KiB, `ConfigDiff` 4 KiB).
- [ ] Commits `test(P8-T09): …` and `feat(P8-T09): …`; review; set this task `done`.
