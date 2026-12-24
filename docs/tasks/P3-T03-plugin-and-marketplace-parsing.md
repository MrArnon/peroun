---
id: P3-T03
title: "Plugin and marketplace parsing"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T02]
test_commit: a6adac012b58ff10a205e1824c795d898727ab69
feat_commit: 5813cea3f7c05913565788b337e04292426ebffe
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
    pub project_path: Option<String>,           // the folder a project or local install belongs to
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
  `project_path`: `clean_line(_, 4096)`, from `projectPath` as the agent CLI prints it (it is not
  canonicalised here; the host compares it, P3-T07).
- `update` is set only when it differs from `version`.
- `source_kind`: an `https://` or `http://` address ending in `.json` → `Url`; any other
  `https://`, `http://`, `ssh://` or `git@` address → `Git`; a path starting with `/`, `./`, `../`,
  `~` or a Windows drive (`C:\`, `C:/`) → `File` when it ends in `.json`, else `Directory`;
  `owner/repo` with an optional `#ref` (both sides `[A-Za-z0-9._-]`) → `GitHub`; anything else →
  `Other`.
- Hand-written scanning only; no regex dependency.

## Shapes (recorded by P3-S1, agent CLI 2.1.358; see `docs/spikes/s4-cli-shapes.md`)

- `plugin list --json`: a bare array of installed items. `plugin list --json --available`: an
  object `{"installed": […], "available": […]}`. The `{plugins:[…]}` form was not seen; keep
  accepting it.
- Installed item fields:
  - id: `id` (`<name>@<marketplace>`); built-in plugins have the marketplace `builtin`. Name and
    marketplace are the two sides of the id.
  - version: `version`; the value `unknown` (built-ins) is treated as missing.
  - scope: `scope`; `user`, `project`, `local` seen; keep the mapping for `managed`, `policy`,
    `enterprise` and others.
  - enabled: `enabled` (bool), computed by the agent for the working folder.
  - errors: `errors`, an array of strings (a parallel `errorDetails` array of objects is ignored).
  - update: `folderVersion` when it differs from `version` (only directory marketplaces were
    seen; `latestVersion` and `updateAvailable` never appeared, keep them as fallbacks).
  - description: `summary` (built-ins only). Installed marketplace plugins carry no description
    in the list.
  - `mcpServers` holds the plugin's server configuration, which may include `env` values: never
    read it. Also ignored: `installPath`, `readFromFolder`, `installedAt`, `lastUpdated`,
    `projectEnabled`, `hasUserConfig`, `displayName`, `category`, `defaultEnabled`,
    `mcpServerNamespace`.
  - `projectPath` (project and local items) names the folder the install belongs to and becomes
    `project_path`. The list holds the project and local installs of every folder, not only the
    working folder's; P3-T07 keeps the chosen folder's rows.
- Available item fields: `pluginId` (the id), `name`, `marketplaceName`, `version`,
  `description`, `source` (a string path, or an object whose `source` is `command` or `url`).
  Installed plugins are left out of `available`, so `installed` is always false. No cost figures
  appear, so `cost` is always `None`. Lookup order for the id: `id`, then `pluginId`, then `name` +
  `@` + `marketplace` or `marketplaceName`.
- `plugin details <id>` is text (exit 1 with `Plugin "<id>" not found. …` on stdout when not
  installed). The layout, as in `fixtures/cli/plugin-details.txt` (shortened):

  ```text
  demo-tools 1.2.0
    Description: Greeting skill, review agent and a session hook
    Source: demo-tools@demo-market

  Component inventory
    Skills (2)  greet, wave
    Agents (1)  reviewer
    Hooks (2)  SessionStart, PreToolUse  (harness-only — no model context cost)
    MCP servers (1)  demo-echo  (tool schemas resolved at runtime; not counted)
    LSP servers (0)

  Projected token cost
    Always-on:   ~1,234 tok   added to every session

  Per-component (rounded)
    component  always-on  on-invoke
    greet           ~900      ~1,500
    reviewer        < 20       < 20
  ```

  - Inventory rows follow the `Component inventory` line: the kind is the text before the
    parenthesised count (`Skills`, `Agents`, `Commands`, `Hooks`, `MCP servers`, `LSP servers`;
    singular or plural, any case); the names are the text after the count and the whitespace
    that follows it, up to the next double space or `(`, split on a comma and a space. Commands
    are counted under `Skills`.
  - The line starting with `Always-on:` (after indentation) gives `always_on`; `~` prefix and `,`
    or `_` separators allowed.
  - Rows under the `component  always-on  on-invoke` header give each named component's `tokens`
    from the always-on column (`~N` → N; `< N` → `None`). Components without a row (hooks, MCP
    and LSP servers) have `None`.
- `plugin marketplace list --json`: an array of `{name, source, path | url | repo, installLocation}`.
  `source` gives the kind: `directory` → Directory, `url` → Url, `github` → GitHub, `git` → Git,
  `file` → File, else `source_kind` of the shown source. The shown source is `repo`, else `url`,
  else `path`. No plugin count exists, so `plugins` is `None`. Only `directory` and `url` were
  recorded. The agent's built-in directory is not in the JSON.
- `plugin marketplace list` (text, kept as a fallback; `parse_marketplace_list` reads JSON when the
  trimmed input starts with `[`): `Configured marketplaces:`, then per entry a line `❯ <name>`
  indented by two spaces and a line `Source: <Kind> (<where>)` indented by four, with Kind
  `Folder` (Directory), `URL` (Url), `GitHub`, `Git` or `File`; `Built in (…)` entries are
  skipped so text and JSON agree. The source is the text inside the last pair of parentheses.
  Every other line is skipped.

## Tests

`tests/plugins.rs`:

- `installed_fixture_parses`: `plugin-list-installed.json` gives the ids, names, versions, scopes,
  enabled flags, error counts, updates and project paths listed in `EXPECTED.md`, in file order,
  `dropped == 0`.
- `mcp_config_never_kept`: `format!("{:?}")` and `serde_json::to_string` of the parse of
  `plugin-list-installed.json` contain neither `fake-token-1234` nor `mcpServers`.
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

- `marketplace_fixture_parses`: `marketplace-list.json` and `marketplace-list.txt` each give the
  names, sources, kinds and plugin counts in `EXPECTED.md`, the same for both.
- `marketplace_json_source_kinds`: inline JSON entries with `source` `github` (and `repo`), `git`
  (and `url`), `file` (and `path`) and an unknown `source` with a `path` → GitHub, Git, File and
  `source_kind` of the path; an entry with `repo`, `url` and `path` shows `repo`, one with `url`
  and `path` shows `url`.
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

- [x] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Parsers implemented.
- [ ] `cargo xtask check` passes.
