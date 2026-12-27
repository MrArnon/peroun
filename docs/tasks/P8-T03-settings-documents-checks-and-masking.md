---
id: P8-T03
title: "Settings documents, checks and masking"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T02]
test_commit: 13706012cbcbd6b1ad45ba5ffa838ef191645a98
feat_commit: 4a29073d16a76fe89783a64ceeeaa0fbca278411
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
  `fixtures/config/settings/` and `fixtures/config/front-matter/`. The test author deletes lane A's
  stub test, `crates/peroun-config/tests/smoke_a.rs`, in the `test(P8-T03)` commit (spec
  Decision 53)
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
  - `RemoveAt(path, index)` removes one list item the same way;
  - `Move(path, from, to)` moves one list item, its bytes unchanged, to index `to` of the list
    without it (the separators and indentation of the places it leaves and joins follow the list's
    own).
  A new member or item is written on its own line in the indentation of its siblings, or, in an
  empty object or list, the parent's indentation plus the file's unit (two spaces, four spaces or a
  tab, from the first indented line; two spaces when there is none); a value is serialised with
  that indentation. Existing bytes keep their line ends whatever they are; the lines an edit adds
  use CRLF when the file has any CRLF and no bare LF, else LF (so a file of mixed line ends keeps
  them and gets LF for new lines). Its BOM and its final line end are kept; a new file (`{}` with a
  final line end) gets LF. The
  result is parsed again, and `apply` fails with a `Problem` unless its value equals the old value
  with exactly the edits applied (spec Decision 3); a document with a duplicate key is refused
  first, naming the key. A path through a missing list, a non-object, or
  an index out of range is a `Problem` naming the path.
- **Checks.** `settings(value)` answers the problems and the key paths it did not check. It checks,
  by the spec's Research table and Limits: `permissions.allow`, `ask`, `deny` (lists of at most
  `MAX_RULES` strings of 1 to `MAX_RULE_CHARS` characters without control characters),
  `permissions.defaultMode` (`default`, `acceptEdits`, `plan`, `auto`, `dontAsk`,
  `bypassPermissions`: a valid shape when read; writing the last is refused by `bypass_set`,
  below),
  `permissions.additionalDirectories` (at most `MAX_EXTRA_DIRS` absolute paths of at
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
  problem. Each problem names the key path (`permissions.allow[3]`,
  `hooks.Stop[0].hooks[1].timeout`)
  and says what is wrong in one line. A key the agent knows set to a value of the wrong JSON type
  (a number for `model`, a string for `permissions`) is a problem that begins "The agent ignores
  this whole file: ", since the agent then reads none of the file (P8-S1's E6).
- **Code keys.** `code_keys(value)` lists, in file order, every entry of the spec's code-key
  classes a settings value holds, as `CodeKey { place, key, text }`: each hook command
  (`place` "A `PreToolUse` hook (`Bash`)", `key` the index-free path `hooks.PreToolUse(Bash)`,
  `text` the command), `statusLine.command`, each `COMMAND_KEYS` key, each `env` entry whose name
  matches a `LOADER_ENV` name without regard to case (`Path`, `node_options`; `text` the value),
  each `SERVER_KEYS` key (`text` its compact JSON), each `permissions.allow` entry, and each
  `MODE_KEYS` key whose value is not on `ASKING_MODES` (`acceptEdits`, and any value Peroun does
  not know; `BYPASS_MODE` is `bypass_set`'s). `markdown_code_keys(kind, text)` does the same for a Markdown
  file: each `CODE_FIELDS` front matter field present (`hooks` for agents and skills,
  `allowed-tools`, `permissionMode`; `text` the field's lines) and, for commands and skills, each
  body line that starts with `SHELL_LINE_PREFIX` followed by a non-space (outside fenced code
  blocks). Keys never hold a list index (`permissions.allow`, `env.NODE_OPTIONS`), so moving or
  removing an entry changes no other entry's key. `new_code(old, new)` answers the entries of `new`
  that `old` does not hold with the same `key` and `text`, counted as a multiset (a second copy of
  an existing hook is new), in `new`'s order; removing or reordering entries answers none.
- **Guards.** `guard_keys(value)` lists, as `CodeKey`s, every `GUARD_KEYS` entry the value holds:
  `disableAllHooks` when `true` (`key` `disableAllHooks`, `text` `true`), each `permissions.deny`
  and `permissions.ask` entry (`key` `permissions.deny`, `text` the rule), and each `MODE_KEYS` key
  whose value is on `ASKING_MODES` (`text` the value). `lost_guards(old, new)` answers, in `old`'s
  order, each guard of `old` that `new` does not hold with the same `key` and `text` (a multiset,
  as `new_code`), except a mode changed to a stricter `ASKING_MODES` value (`default` to `plan`)
  and a mode whose old value is `default` (removing it loses nothing, since an absent mode is
  `default`; changing it to a value off `ASKING_MODES` is new code),
  with `place` saying what is lost ("All hooks turn back on", "Deny rule removed", "Ask rule
  removed", "The permission mode is no longer `plan`"). A mode changed to a value off
  `ASKING_MODES` is both a lost guard and new code; the caller shows it once, as new code.
- **The skipping mode.** `bypass_set(old, new)` answers every `MODE_KEYS` key path whose value in
  `new` is `BYPASS_MODE` and whose value in `old` (absent when `old` is `None`) is not; an
  unchanged value answers nothing. `markdown_bypass_set(old, new)` is `true` when `new`'s front
  matter `permissionMode` is `BYPASS_MODE` and `old`'s is not.
- **Masking.** `mask(value)` answers a copy with each masked value replaced by `MASK`: an `env`
  member whose name passes `is_secret_name` or whose value passes `is_secret_value`, and any other
  string value that passes `is_secret_value`; every other string is replaced by `mask_words` of it.
  `mask_words(text)` splits the text into whitespace-separated words, the whitespace kept, passes
  the words to `peroun_cli::mcp::redact_args` (Plan 3's rule: a secret-looking word, the word after
  a secret-named flag or after `Bearer` or `Basic`, the value of a secret-named `NAME=value`), and
  joins them back with the original whitespace. `is_masked(value)` is `true` when any string in the
  value holds `MASK`. `masked_text(doc)` answers the document's text with each string value's span
  replaced by the JSON encoding of its masked form (`"•••"` for a whole value), so a diff of two
  masked texts shows which lines changed and never a value or a secret-looking word. `Doc`'s and
  every type's `Debug` print key paths and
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

From P8-T02 (spec Interfaces, `peroun-config`), copied:

```rust
pub struct Doc { /* text, spans, tree */ }
pub fn parse(text: &str) -> Result<Doc, ParseError>;                              // document
impl Doc { pub fn value(&self) -> &serde_json::Value; pub fn duplicate_key(&self) -> Option<String>; }
pub enum Edit { Set(Vec<String>, Value), Remove(Vec<String>), Insert(Vec<String>, usize, Value),
    RemoveAt(Vec<String>, usize), Move(Vec<String>, usize, usize) }
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, Problem>;              // document
pub struct Problem { pub path: String, pub message: String }
pub struct ParseError { pub line: usize, pub column: usize, pub message: String }
pub fn settings(value: &Value) -> (Vec<Problem>, Vec<String>);                    // check
pub struct CodeKey { pub place: String, pub key: String, pub text: String }        // check
pub fn code_keys(value: &Value) -> Vec<CodeKey>;                                  // check
pub fn markdown_code_keys(kind: ItemKind, text: &str) -> Vec<CodeKey>;            // check
pub fn new_code(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey>;                // check
pub fn bypass_set(old: Option<&Value>, new: &Value) -> Vec<String>;               // check
pub fn markdown_bypass_set(old: Option<&str>, new: &str) -> bool;                 // check
pub fn guard_keys(value: &Value) -> Vec<CodeKey>;                                 // check: GUARD_KEYS held
pub fn lost_guards(old: &[CodeKey], new: &[CodeKey]) -> Vec<CodeKey>;             // check: removed or loosened
pub fn mask(value: &Value) -> Value;  pub fn masked_text(doc: &Doc) -> String;    // mask
pub fn mask_words(text: &str) -> String;  pub fn is_masked(value: &Value) -> bool; // mask
pub struct FrontMatter { pub fields: Vec<(String, String)>, pub body_start: usize }
pub fn front_matter(text: &str) -> Result<Option<FrontMatter>, String>;           // front
pub fn check_markdown(kind: ItemKind, name: &str, text: &str) -> (Vec<Problem>, Vec<String>);
```

The limits and named lists of `peroun_config::limits` (`MAX_SETTINGS_BYTES` … `MAX_EDITS`,
`COMMAND_KEYS`, `LOADER_ENV`, `SERVER_KEYS`, `MODE_KEYS`, `BYPASS_MODE`, `ASKING_MODES`,
`GUARD_KEYS`, `CODE_FIELDS`, `SHELL_LINE_PREFIX`); from `peroun_cli::mcp`: `MASK`,
`is_secret_name(&str) -> bool`,
`is_secret_value(&str) -> bool`, `redact_args(&[String]) -> Vec<String>`.

## Tests

- `spans_cover_every_value`: for each fixture, every member's and item's value span, cut from the
  text, parses to that value.
- `set_replaces_only_the_value`: changing `model` in each fixture changes only that value's bytes;
  a missing nested key creates its objects as last members.
- `new_members_use_the_file_indent`: two, four, tab and none; an empty object and an empty list.
- `remove_takes_its_comma`: first, middle, last and only member, and list items the same.
- `insert_and_remove_at_in_lists`: at 0, the middle and the end; an index past the end is a problem.
- `move_keeps_the_item_bytes`: a list item moved up, down, to the ends and onto itself keeps its
  bytes; an index out of range is a problem.
- `line_ends_and_final_newline_are_kept`: CRLF, LF, and mixed (existing bytes kept, new lines LF),
  with and without a final line end.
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
- `wrong_types_drop_the_file`: `fixtures/config/settings/wrong-type.json` and `permissions` a string
  each give one problem beginning "The agent ignores this whole file: ".
- `unknown_keys_are_listed_not_checked`: an unknown top-level key, an unknown event and a `prompt`
  hook are listed, not problems.
- `code_keys_of_every_class_are_found`: hooks of two events, the status line, each `COMMAND_KEYS`
  key, a `LOADER_ENV` variable (`NODE_OPTIONS`) and a plain one (not listed), each `SERVER_KEYS`
  key, an allow rule and `acceptEdits`, in file order; in Markdown an agent's `hooks`, a skill's
  `allowed-tools`, a command's `!` line (and one inside a fence, not listed).
- `loader_names_match_in_any_case`: `env` keys `Path`, `node_options` and `Ld_Preload` are code keys;
  `PATHS` and `NODE_OPTIONS_X` are not.
- `unknown_mode_values_ask`: `permissions.defaultMode` set to `acceptEdits` and to a made-up
  `autoApprove` are code keys; `default` and `plan` are not.
- `guards_are_found_and_lost`: `guard_keys` finds `disableAllHooks: true`, a deny rule, an ask rule
  and `plan`, not `disableAllHooks: false`; `lost_guards` answers removing `disableAllHooks`, a deny
  rule, an ask rule, removing a `plan` mode and `plan` to `default`, and nothing for removing a
  `default` mode, `default` to `plan`,
  an added deny rule or a reordered list; a second copy of a deny rule removed is lost once.
- `new_code_ignores_moves_and_removals`: a changed command, an added rule and a second copy of a
  hook are new; a removed hook, a reordered rule list and a hook moved to another group with the
  same matcher are not; a hook moved to a group with another matcher is new.
- `default_mode_bypass_is_never_written`: `bypass_set` names `permissions.defaultMode` when it is
  set to or changed to `bypassPermissions` (from absent, from `plan`), and nothing when the old
  value was already it or another key changed; `markdown_bypass_set` the same for an agent's
  `permissionMode`.
- `secret_names_and_values_are_masked`: `API_TOKEN`, `PASSWORD`, a synthetic JWT under a plain
  name, a URL with user info, a plain `PATH` left as is.
- `masked_text_hides_every_secret`: no secret fixture value appears in the masked text, and the
  unmasked rest is byte for byte the same.
- `embedded_secrets_are_masked_by_word`: a hook command `curl -H "Authorization: Bearer <JWT>"`, a
  status line with `--token <token>`, a rule with a URL holding user info and a helper with
  `API_KEY=<value>` each keep every other word and their spacing and show `•••` for the secret;
  `is_masked` is true for each, false for a plain value.
- `debug_holds_no_value`: `format!("{:?}")` of a `Doc`, a `Problem` and an `Edit` holding the
  fixture's secret values holds none of them.
- `front_matter_rules`: none, empty, fields, lists, quotes, CRLF, a BOM, an unclosed block, a bad
  line.
- `agents_need_name_and_description`: missing, empty and present; a name that differs warns.
- `front_matter_caps`: `MAX_FRONT_MATTER_BYTES` and `MAX_FRONT_MATTER_FIELDS` at N and N + 1.
- Test support: the `test(P8-T03)` commit deletes `crates/peroun-config/tests/smoke_a.rs`, whose
  stubs of `document`, `check`, `mask` and `front` this task fills, so it would turn red.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures; delete
  `crates/peroun-config/tests/smoke_a.rs` in the same commit.
- [ ] Implement the four modules until green; `cargo xtask check`.
- [ ] Commits `test(P8-T03): …` and `feat(P8-T03): …`; review; set this task `done`.
