---
id: P8-T09
title: "Forms and the review dialog"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T08]
test_commit: d6a024bee4f9a12f807d1ddd784ff5dc15f9121f
feat_commit: 8ad4e2857ac172ee046f2de84808031a5946b9c9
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
  up and Move down (the keyboard: the row's buttons, no drag needed), and "Add rule"; Move sends
  `move`, Remove `removeAt`, so a `hidden` or `partly` rule can be moved and removed (never edited:
  its Edit is "Replace rule", sent as `replaceHidden`); the default mode as a radio group of "Not
  set", `default`, `acceptEdits` and `plan`, with `bypassPermissions` shown read-only as the current
  value when set, with `NO_BYPASS_LINE`, the radios unset, and never offered;
  extra folders with "Choose folder…" (`configPickFolder`) or a typed absolute path, and Remove.
- **Environment.** Rows of name and value; a `hidden` value shows "Hidden" with "Replace value" (a
  password field whose text is sent once as `replaceHidden` and cleared) and Remove; a plain value
  is a text field; "Add variable". Names are checked by `ENV_NAME_PATTERN`, duplicates refused.
- **Model, status line, output style.** A text field or "Not set" for the model; for the status line
  the command (a multi-line code field) and padding, or "Not set" (a `partly` command shows its
  masked text read-only with "Replace command", a field sent as `replaceHidden`); for the output
  style a select of
  the built-in names P8-S1 listed (in `config/limits.ts`) and every output style item of the
  overview, or "Not set".
- **No mask sent.** No form ever sends a value holding `MASK`: a field whose text holds it keeps
  "Review" disabled with "Type the value in full".
- **New, delete, backups.** "New…" asks the name (at the local level only for instructions; the
  other kinds are not offered there) (checked by `NAME_PATTERN`; commands allow
  `MAX_NEW_DEPTH` folders joined by `/`) and the level, then `configNew`; "Delete" asks "Delete
  `<name>` from <Level>? A backup is kept." with "Cancel" first, then `configDelete`; "Backups…"
  lists `configBackups(id)` newest first (time and size), each with "Review restore"
  (`configRestore`), and "Delete backups" (`configForgetBackups`, after the same kind of question).
  Each answer opens `ConfigDiff`.
- **The review dialog.** A modal dialog titled "Review changes to `<label>`" with the path in code
  style, the diff (the Changes view's diff component, loaded as it loads it), then: the `problems`
  as a list (each with its key path) and Save disabled when there is any; the `warnings`; the
  `commands`, each a line in code style ("This change makes the agent run code or skip prompts;
  you will be asked to confirm it in a system dialog", then the masked lines); and
  the reach ("Reaches 2 open sessions; 1 needs a restart", or nothing for none). "Cancel" first and
  focused; "Save" calls the caller's `onSave`, shows `busy`, and the caller's `outcome` line when it
  is not saved (`conflict`: "The file changed since it was read; review it again", with "Review
  again" that makes the preview anew; `cancelled`: "Not saved"; `invalid`: the problems). On
  `saved` the dialog closes, the form closes, and the view reads again; for a new file the view
  then calls `configOpen(itemId)` and opens the answered path in an editor tab. Escape cancels;
  focus
  returns to the control that opened it.
- **Text.** Diffs, values, names and problems are text nodes with visible marks.

## Interfaces

From P8-T02, copied verbatim:

```ts
// ConfigFormsSlot's and ConfigDiffSlot's props
type ConfigFormsProps = { form: FormRequest; overview: ConfigOverview; onDone(saved: boolean): void };
type ConfigDiffProps = { preview: Preview; busy: boolean; outcome: string | null;
  onSave(): void; onCancel(): void };
// config/configApi.ts (used here)
function configPreview(target: ConfigTarget, edits: SettingsEdit[], baseHash: string | null): Promise<Preview>;
function configSave(previewId: string): Promise<ConfigSaved>;
function configOpen(itemId: string): Promise<string>;
function configNew(level: Level, folder: string | null, kind: ItemKind, name: string): Promise<Preview>;
function configDelete(itemId: string): Promise<Preview>;
function configBackups(itemId: string): Promise<Backup[]>;
function configRestore(itemId: string, backupId: string): Promise<Preview>;
function configForgetBackups(itemId: string): Promise<void>;
function configPickFolder(): Promise<string | null>;
// config/types.ts (P8-T02, frozen), copied verbatim
type FormKind = "permissions" | "environment" | "model" | "statusLine" | "outputStyle";
type FormRequest =
  | { kind: FormKind; target: ConfigTarget }
  | { kind: "new"; target: ConfigTarget; itemKind: ItemKind }
  | { kind: "delete" | "backups"; itemId: string };
type HookRequest =
  | { kind: "add"; target: ConfigTarget; event: string | null }
  | { kind: "edit" | "run" | "remove"; hookId: string }
  | { kind: "switch"; hookId: string; on: boolean }
  | { kind: "allHooks"; target: ConfigTarget; off: boolean };
  // allHooks off: set disableAllHooks at target; on: remove it at target (one level per request)
```

The types of `config/types.ts` (`SettingsEdit` with `move` and `replaceHidden`, `Masked` with
`partly`, `Preview`, `ConfigSaved`, `Backup`, `FormRequest`), and from `config/limits.ts` the form
limits, `BUILT_IN_STYLES`, `MASK` and `NO_BYPASS_LINE`.

## Tests

- `permission_lists_edit_and_reorder`: adding, editing, moving and removing rules sends `insert`,
  `set`, `move` and `removeAt` edits on the right paths.
- `masked_rules_move_and_go`: a `hidden` rule moves with `move`, goes with `removeAt` and is
  replaced only with `replaceHidden`; its Edit is "Replace rule".
- `default_mode_never_offers_bypass`: the radios hold four choices; a file with `bypassPermissions`
  shows `NO_BYPASS_LINE` read-only with no radio checked, and no edit sends the value.
- `extra_folders_through_the_dialog`: `configPickFolder` fills the row; a relative path is refused
  inline.
- `env_rows_hide_secret_values`: a hidden row shows "Hidden", no value in the DOM.
- `replace_value_is_write_only`: the field's text goes out once as `replaceHidden` and is cleared.
- `model_and_status_line_forms`: set and "Not set" send `set` and `remove`; a `partly` command is
  read-only with "Replace command".
- `forms_never_send_a_mask`: a field holding `•••` keeps "Review" disabled and sends nothing.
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
