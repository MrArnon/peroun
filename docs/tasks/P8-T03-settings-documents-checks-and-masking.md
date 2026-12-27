---
id: P8-T03
title: "Settings documents, checks and masking"
plan: plan-8-agent-configuration
status: planned
depends_on: [P8-T02]
test_commit: null
feat_commit: null
---

# P8-T03: Settings documents, checks and masking

Lane A. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 4 and 7
(`docs/specs/2026-12-30-agent-configuration.md`). The pure core of every save: a JSON parser that
records where each value sits, edits that change only those bytes, the checks of the keys the forms
edit, the commands a settings file makes the agent run, masking of secret values, and front matter.
Lanes B and C branch from this task's reviewed commit.

## Files

- Modify: `crates/peroun-config/src/{document,check,mask,front}.rs` (the stubs' bodies)
- Tests: new `crates/peroun-config/tests/{document,check,mask,front}.rs`, reading
  `fixtures/config/settings/` and `fixtures/config/front-matter/`
- Changelog: none (no change a user sees yet)

## Behaviour

- **Parse.** `parse(text)` takes UTF-8 with or without a BOM and LF or CRLF line ends, and answers a
  `Doc` holding the text, the value (`serde_json::Value`, built by Peroun's parser, not by
  `serde_json::from_str`, so spans and duplicates are seen) and, for every object member and list
  item, the byte spans of its key, its value and the separators around it. It refuses with a
  `ParseError { line, column, message }` (1-based, columns in characters): text past
  `MAX_SETTINGS_BYTES`, nesting past `MAX_JSON_DEPTH`, a top level that is not an object, and
  anything JSON does not allow (comments, trailing commas, single quotes, `NaN`). Numbers keep their
  text, so `1.0` stays `1.0` through an edit elsewhere. `Doc::duplicate_key()` names the first key
  path set twice in one object.
- **Apply.** `apply(text, edits)` parses `text`, applies `Edit`s in order (at most `MAX_EDITS`) and
  answers the new text:
  - `Set(path, value)` replaces the value's span; for a missing key it creates the member, and the
    objects on the way, as the last member of its object;
  - `Remove(path)` removes the member with its comma (the one after it, or before it when it is the
    last) and the whitespace that belonged to its line;
  - `Insert(path, index, value)` puts a list item at `index` (0 to the list's length);
  - `RemoveAt(path, index)` removes one list item the same way.
  A new member or item is written on its own line in the indentation of its siblings, or, in an
  empty object or list, the parent's indentation plus the file's unit (two spaces, four spaces or a
  tab, from the first indented line; two spaces when there is none); a value is serialised with
  that indentation. The file's line ends (CRLF when the file has any CRLF and no bare LF, else LF),
  its BOM and its final line end are kept; a new file (`{}` with a final line end) gets LF. The
  result is parsed again, and `apply` fails with a `Problem` unless its value equals the old value
  with exactly the edits applied (spec Decision 3); a document with a duplicate key is refused
  first, naming the key. A path through a missing list, a non-object, or
  an index out of range is a `Problem` naming the path.
- **Checks.** `settings(value)` answers the problems and the key paths it did not check. It checks,
  by the spec's Research table and Limits: `permissions.allow`, `ask`, `deny` (lists of at most
  `MAX_RULES` strings of 1 to `MAX_RULE_CHARS` characters without control characters),
  `permissions.defaultMode` (`default`, `acceptEdits`, `plan`, `bypassPermissions`, and any mode
  P8-S1 adds), `permissions.additionalDirectories` (at most `MAX_EXTRA_DIRS` absolute paths of at
  most `MAX_PATH_CHARS`), `env` (an object of at most `MAX_ENV_VARS` members, names by
  `ENV_NAME_PATTERN`, string values of at most `MAX_ENV_VALUE_CHARS` without NUL), `model`
  (`MODEL_PATTERN`), `statusLine` (`type` `"command"`, `command` of 1 to `MAX_COMMAND_CHARS`
  without NUL, `padding` an integer 0 to `MAX_PADDING`), `outputStyle` (1 to
  `MAX_STYLE_NAME_CHARS`, no control character), `disableAllHooks` (a boolean), and `hooks` (an
  object of events, each a list of at most `MAX_HOOK_GROUPS` groups, each with an optional
  `matcher` string of at most `MAX_MATCHER_CHARS` and a `hooks` list of at most
  `MAX_HOOKS_PER_GROUP`, each with a `type` string; for `command`, `command` 1 to
  `MAX_COMMAND_CHARS` without NUL and an optional integer `timeout` 1 to `MAX_HOOK_TIMEOUT_S`).
  An event outside `HOOK_EVENTS` or a hook type other than `command` is "not checked", never a
  problem. Each problem names the key path (`permissions.allow[3]`, `hooks.Stop[0].hooks[1].timeout`)
  and says what is wrong in one line.
- **Commands.** `commands(value)` lists every command the file makes the agent run, as `(place,
  command)` with place like "A `PreToolUse` hook (`Bash`) at this level" or "The status line": each
  hook command, `statusLine.command`, and each key P8-S1's E7 listed (`apiKeyHelper` and the rest),
  in file order.
- **Masking.** `mask(value)` answers a copy with each masked value replaced by `MASK`: an `env`
  member whose name passes `is_secret_name` or whose value passes `is_secret_value`, and any other
  string value that passes `is_secret_value`. `masked_text(doc)` answers the document's text with
  the same values' spans replaced by `"•••"` (quotes kept), so a diff of two masked texts shows
  which lines changed and never a value. `Doc`'s and every type's `Debug` print key paths and
  lengths only, never a value.
- **Front matter.** `front_matter(text)` answers `None` when the text does not start with a `---`
  line (after an optional BOM), else the fields up to the closing `---` line, each `key: value`
  (the value trimmed, one pair of surrounding quotes removed) or a list item (`- value`) under the
  last key, with `body_start` the byte after the closing line; it reads at most
  `MAX_FRONT_MATTER_BYTES` and `MAX_FRONT_MATTER_FIELDS` fields, and answers an error for an
  unclosed block, a field line of another shape, or too many fields. `check_markdown(kind, name,
  text)` answers problems and warnings: for an agent a missing or empty `name` or `description` is
  a problem; for every kind an unclosed block is a problem and any other front matter error a
  warning; a `name` that differs from the file's name is a warning.

## Interfaces

As P8-T02 placed them (spec, Rust): `parse`, `Doc::{value, duplicate_key}`, `Edit`, `apply`,
`Problem`, `ParseError`, `settings`, `commands`, `mask`, `masked_text`, `FrontMatter`,
`front_matter`, `check_markdown`; the limits of `peroun_config::limits`; `MASK`, `is_secret_name`
and `is_secret_value` from `peroun_cli::mcp`.

## Tests

- `spans_cover_every_value`: for each fixture, every member's and item's value span, cut from the
  text, parses to that value.
- `set_replaces_only_the_value`: changing `model` in each fixture changes only that value's bytes;
  a missing nested key creates its objects as last members.
- `new_members_use_the_file_indent`: two, four, tab and none; an empty object and an empty list.
- `remove_takes_its_comma`: first, middle, last and only member, and list items the same.
- `insert_and_remove_at_in_lists`: at 0, the middle and the end; an index past the end is a problem.
- `line_ends_and_final_newline_are_kept`: CRLF, LF, mixed (written LF), with and without a final
  line end.
- `bom_is_kept`.
- `unknown_keys_survive_byte_for_byte`: every byte outside the edited spans is unchanged, numbers
  like `1.0` and `1e3` and escapes like `\u00e9` included.
- `apply_refuses_an_edit_that_means_something_else`: an edit to a file that sets a key twice is
  refused with a problem naming the key, and the text is unchanged.
- `depth_and_size_are_capped`: `MAX_JSON_DEPTH` and `MAX_SETTINGS_BYTES` at N and N + 1; a top level
  that is not an object.
- `duplicate_keys_are_found`: at the top and nested; the first path is named.
- `parse_errors_name_line_and_column`: a trailing comma, a comment, a missing quote, with CRLF.
- `edited_keys_are_checked`: each key of the Behaviour list, a good and a bad value, with the
  problem's path and line.
- `setting_limits_hold_at_n_and_n_plus_one`: every limit of the checks, at N and N + 1.
- `unknown_keys_are_listed_not_checked`: an unknown top-level key, an unknown event and a `prompt`
  hook are listed, not problems.
- `commands_are_found`: hooks of two events, the status line and each E7 key, in file order.
- `secret_names_and_values_are_masked`: `API_TOKEN`, `PASSWORD`, a synthetic JWT under a plain
  name, a URL with user info, a plain `PATH` left as is.
- `masked_text_hides_every_secret`: no secret fixture value appears in the masked text, and the
  unmasked rest is byte for byte the same.
- `debug_holds_no_value`: `format!("{:?}")` of a `Doc`, a `Problem` and an `Edit` holding the
  fixture's secret values holds none of them.
- `front_matter_rules`: none, empty, fields, lists, quotes, CRLF, a BOM, an unclosed block, a bad
  line.
- `agents_need_name_and_description`: missing, empty and present; a name that differs warns.
- `front_matter_caps`: `MAX_FRONT_MATTER_BYTES` and `MAX_FRONT_MATTER_FIELDS` at N and N + 1.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures.
- [ ] Implement the four modules until green; `cargo xtask check`.
- [ ] Commits `test(P8-T03): …` and `feat(P8-T03): …`; review; set this task `done`.
