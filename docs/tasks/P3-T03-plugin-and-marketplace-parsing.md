---
id: P3-T03
title: "Plugin and marketplace parsing"
plan: plan-3-plugins-and-mcp
status: planned
depends_on: [P3-T02]
test_commit: null
feat_commit: null
---

# P3-T03: Plugin and marketplace parsing

Tolerant parsers turn the agent's plugin and marketplace output into bounded, cleaned values the
host can send to the UI. A CLI upgrade that adds or renames a field degrades a row, never the list.

**Files:** `crates/peroun-cli/src/plugins.rs`, `crates/peroun-cli/src/marketplaces.rs`; Tests:
`crates/peroun-cli/tests/{plugins,marketplaces}.rs`, reading `fixtures/cli/` and
`fixtures/cli/EXPECTED.md` (P3-S1).

## Interfaces

```rust
// plugins.rs — every struct: #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
//              #[serde(rename_all = "camelCase")]
pub struct PluginList { pub installed: Vec<Plugin>, pub available: Vec<AvailablePlugin>,
    pub dropped: usize }
pub struct Plugin {
    pub id: String, pub name: String, pub marketplace: String,
    pub version: Option<String>, pub scope: PluginScope, pub enabled: bool,
    pub description: Option<String>, pub errors: Vec<String>,
    pub update: Option<String>,                 // a newer version the agent reports
}
#[serde(rename_all = "lowercase")]
pub enum PluginScope { User, Project, Local, Managed, Other }
pub struct AvailablePlugin {
    pub id: String, pub name: String, pub marketplace: String,
    pub version: Option<String>, pub description: Option<String>,
    pub installed: bool, pub cost: Option<ContextCost>,
}
pub struct ContextCost { pub every_turn: Option<u64>, pub when_invoked: Option<u64> }
pub struct PluginDetails { pub always_on: Option<u64>, pub components: Vec<Component> }
pub struct Component { pub kind: ComponentKind, pub name: String, pub tokens: Option<u64> }
#[serde(rename_all = "camelCase")]
pub enum ComponentKind { Skill, Agent, Command, Hook, McpServer, LspServer, Other }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub &'static str);        // "not JSON" | "unexpected shape"

pub fn parse_plugin_list(stdout: &[u8]) -> Result<PluginList, ParseError>;
pub fn parse_plugin_details(stdout: &str) -> PluginDetails;

// marketplaces.rs — same derives
pub struct Marketplace { pub name: String, pub source: String, pub kind: SourceKind,
    pub plugins: Option<u32> }
#[serde(rename_all = "camelCase")]
pub enum SourceKind { GitHub, Git, Directory, File, Url, Other }
pub fn parse_marketplace_list(stdout: &str) -> Vec<Marketplace>;
pub fn source_kind(source: &str) -> SourceKind;
```

## Behaviour

- **Tolerance.** Unknown fields are ignored. A field of the wrong type is treated as missing. An
  item that is not an object, has no id, or whose id does not pass
  `peroun_cli::command::PluginId::parse` is dropped and counted in `dropped`. Only invalid JSON
  (`"not JSON"`) or a top level that is neither an array nor an object (`"unexpected shape"`) fails
  the whole parse.
- **Bounds.** `id`, `name`, `marketplace`: `text::clean_line(_, 256)`. `version`, `update`:
  `clean_line(_, 64)`. `description`: `text::clean(_, 2000)`. Each error: `clean_line(_, 500)`, at
  most 20 kept. Component names: `clean_line(_, 200)`. Marketplace `source`: `clean_line(_, 2048)`.
- `update` is set only when it differs from `version`.
- `source_kind`: an `https://` or `http://` address ending in `.json` → `Url`; any other
  `https://`, `http://`, `ssh://` or `git@` address → `Git`; a path starting with `/`, `./`, `../`,
  `~` or a Windows drive (`C:\`, `C:/`) → `File` when it ends in `.json`, else `Directory`;
  `owner/repo` with an optional `#ref` (both sides `[A-Za-z0-9._-]`) → `GitHub`; anything else →
  `Other`.
- Hand-written scanning only; no regex dependency.

## Shapes (provisional; P3-S1 replaces this section with the recorded shapes)

- `plugin list --json`: the top level is an array of installed plugins, or an object with arrays
  under `installed` (or `plugins`) and `available`.
- Item fields, looked up in this order:
  - id: `id`; else `name` + `@` + `marketplace` (or `marketplaceName`);
  - name and marketplace: those fields, else the two sides of the id;
  - scope: `scope`; `user`, `project`, `local` map to themselves; `managed`, `policy` and
    `enterprise` map to `Managed`; any other string, or none, to `Other`;
  - enabled: `enabled` (bool); else `status` equal to `disabled` → false; otherwise true;
  - errors: `errors` (strings, or objects with a string `message`), or a string `error`;
  - update: `latestVersion` or `updateAvailable` (string);
  - available only: `installed` (bool, default false); cost from `contextCost.everyTurn` and
    `contextCost.whenInvoked` (non-negative integers).
- `plugin details`: the first line containing `always-on` or `always on` (any case) followed by a
  number gives `always_on`, with `,` and `_` thousands separators allowed. Component rows are lines
  whose first word is `skill`, `agent`, `command`, `hook`, `mcp` or `lsp` (any case, a plural `s`
  allowed), then a name, then optionally a number of tokens (`~` prefix allowed).
- `plugin marketplace list`: a name line (after removing leading `❯`, `•`, `*`, `-`, `>` and
  spaces, a value that passes `Name::parse`) followed by an indented line starting `Source:`; the
  source is the text inside the last pair of parentheses on that line if any, else the text after
  the colon. An indented line with a number followed by `plugin` or `plugins` sets `plugins`.
  Every other line is skipped.

## Tests

`tests/plugins.rs`:

- `installed_fixture_parses`: `plugin-list-installed.json` gives the ids, names, versions, scopes,
  enabled flags, error counts and updates listed in `EXPECTED.md`, in file order, `dropped == 0`.
- `available_fixture_parses`: `plugin-list-available.json` gives the expected count, first and last
  ids, `installed` flags and costs.
- `unknown_fields_ignored`: an inline item with ten extra fields parses like the same item
  without them.
- `wrong_types_drop_the_field`: `version: 3`, `enabled: "yes"`, `errors: 7` → version `None`,
  enabled true, no errors; the item is kept.
- `items_without_id_counted`: `[1, {}, {"name":"x"}, {"id":"-bad@m"}, {"id":"ok@m"}]` → one plugin,
  `dropped == 4`.
- `scope_values_mapped`: `user`, `project`, `local`, `managed`, `policy`, `enterprise`, `weird`,
  missing → the mapping above.
- `strings_cleaned_and_bounded`: a description with ANSI codes, `\u{202e}` and 5,000 characters →
  no `\x1b`, no `\u{202e}`, length ≤ 2003 bytes; a `<script>` description is kept as the same
  literal text.
- `top_level_shapes_accepted`: a bare array, `{installed:[…]}`, `{plugins:[…]}` and
  `{installed:[…],available:[…]}` all parse.
- `not_json_is_an_error`: `b"Error: boom"` → `ParseError("not JSON")`; `b"42"` →
  `ParseError("unexpected shape")`.
- `details_fixture_parses`: `plugin-details.txt` gives the always-on figure and component rows in
  `EXPECTED.md`.
- `details_without_cost`: `plugin-details-not-installed.txt` and an empty string give
  `always_on == None` and no components.
- `never_panics_on_noise`: see Rulings.

`tests/marketplaces.rs`:

- `marketplace_fixture_parses`: `marketplace-list.txt` gives the names, sources, kinds and plugin
  counts in `EXPECTED.md`.
- `marketplace_source_kinds`: `owner/repo` and `owner/repo#v1` → GitHub;
  `https://git.example.invalid/a/b.git` and `git@host:a/b.git` → Git;
  `https://example.invalid/m.json` → Url; `./m`, `/opt/m`, `~/m`, `C:\m` → Directory;
  `./m/marketplace.json` → File; `hello world` → Other.
- `marketplace_garbage_lines_skipped`: a banner line, blank lines, a `Source:` line with no name
  before it and a name line with an invalid name are skipped; valid entries around them remain.
- `never_panics_on_noise`: see Rulings.

## Rulings

- Parsers never panic on any input (test `never_panics_on_noise` in both files: 1,000 byte
  strings from a fixed-seed generator written in the test, no new dependency).
- Nothing here runs a process or touches the file system outside the tests' fixture reads.

## Steps

- [ ] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Parsers implemented.
- [ ] `cargo xtask check` passes.
