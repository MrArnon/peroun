---
id: P3-T04
title: "MCP parsing and redaction"
plan: plan-3-plugins-and-mcp
status: todo
depends_on: [P3-T02]
test_commit: null
feat_commit: null
---

# P3-T04: MCP parsing and redaction

Tolerant parsers for the agent's MCP list and server details. They keep the names of environment
variables and headers, never their values, and hide user info, query values and token-shaped
arguments, so nothing secret can reach the UI.

**Files:** `crates/peroun-cli/src/mcp.rs`; Tests: `crates/peroun-cli/tests/mcp.rs`, reading
`fixtures/cli/` and `fixtures/cli/EXPECTED.md` (P3-S1).

## Interfaces

```rust
// every type: #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
//             #[serde(rename_all = "camelCase")]
pub const MASK: &str = "•••";
pub enum McpStatus { Connected, Failed, NeedsAuth, NeedsApproval, Pending, Disabled, NotChecked,
    Unknown }
pub enum Transport { Stdio, Http, Sse, Other }
pub enum McpScope { User, Project, Local, Managed, Plugin, Other }
pub struct McpServer {
    pub name: String,
    pub transport: Transport,
    pub target: String,            // redacted program line or URL
    pub status: McpStatus,
    pub detail: Option<String>,    // the cleaned, redacted status text, at most 300 bytes
    pub scope: Option<McpScope>,   // when the list shows it
    pub read_only: bool,           // a plugin's or a managed server
}
pub struct McpList { pub servers: Vec<McpServer>, pub skipped: usize }
pub struct McpServerDetails {
    pub name: String,
    pub scope: McpScope,
    pub transport: Transport,
    pub command: Option<String>,   // the real program, also behind Peroun's wrapper
    pub args: Vec<String>,         // redacted
    pub url: Option<String>,       // redacted
    pub env_names: Vec<String>,
    pub header_names: Vec<String>,
    pub keychain_entry: Option<String>, // set when Peroun's helper holds the values
    pub status: Option<McpStatus>,
    pub read_only: bool,
}
pub fn parse_mcp_list(stdout: &str) -> McpList;
pub fn parse_mcp_get(stdout: &str) -> Option<McpServerDetails>;
pub fn status_from_text(text: &str) -> McpStatus;
pub fn redact_url(url: &str) -> String;
pub fn redact_args(args: &[String]) -> Vec<String>;
```

## Behaviour

- **Values are never copied.** When a line holds a name and a value (environment `NAME=value`,
  header `Name: value`), the parser slices out the name only; no field, temporary kept in a
  struct, or error ever holds the value.
- **Status words**, matched on the cleaned, lower-cased text, first match wins: `fail` or `error`
  → `Failed`; `auth`, `sign in`, `log in`, `login` → `NeedsAuth`; `approval`, `approve` →
  `NeedsApproval` (a folder's shared server waiting for the user's approval; never `Pending`);
  `not checked`, `untrusted`,
  `not trusted`, `skipped` → `NotChecked`; `disabled`, `turned off` → `Disabled`; `pending`,
  `connecting`, `starting` → `Pending`; `connected` or `✓` → `Connected`; otherwise `Unknown`.
- **`redact_url`:** for `scheme://[userinfo@]host…`: user info becomes `•••@`; each query pair
  `k=v` becomes `k=•••` (a key with no value is kept); the fragment is dropped; scheme, host, port
  and path are kept. A string that is not such a URL goes through the argument rules instead.
- **`redact_args`**, per argument:
  1. `--name=value` or `-name=value` where the lower-cased name contains `token`, `key`, `secret`,
     `pass`, `auth`, `bearer` or `cred` → `--name=•••` (the dashes as given);
  2. after such a flag (one without `=`), every following argument up to the next one that
     starts with `-` → `•••` each (the agent CLI prints arguments joined by spaces, so a value
     with spaces arrives as several arguments);
  3. `NAME=value` with `NAME` matching `[A-Za-z_][A-Za-z0-9_]*` → `NAME=•••`;
  4. starting (any case) with `bearer` and a space, `sk-`, `ghp_`, `gho_`, `github_pat_`, `xox`,
     `glpat-` or `akia` → `•••`;
  5. 32 or more characters, all in `[A-Za-z0-9_+=-]`, with at least one letter and one digit →
     `•••`;
  6. an `http://` or `https://` argument → `redact_url`;
  7. anything else unchanged.
- **Unbalanced quotes.** Before splitting an `Args:` line or a program target, the parser counts
  `"` and `'` in it. When either count is odd, the text cannot be split reliably: it is split on
  whitespace up to and including the first secret-looking flag (rule 1 or 2), and everything after
  that flag becomes one `•••`.
- **Status detail.** The detail is split on whitespace and the words go through `redact_args` as
  one list (so a URL, a secret flag's value, `NAME=value` and token shapes are masked); a word
  that follows `bearer` or `basic` (any case) also becomes `•••`; the words are joined with single
  spaces, then cleaned and bounded. Server error bodies and the agent CLI's own messages can echo
  addresses and tokens, so no detail leaves this crate unredacted.
- **Wrapper.** When the command's file name, without `.exe` and compared case-insensitively, is
  `peroun-mcp-env`, and the arguments are `run <entry> -- <program> [args…]` with `<entry>` passing
  `peroun_secrets::valid_profile_id`, then `keychain_entry = Some(entry)`, `command = <program>`,
  `args = redact_args([args…])`. For web servers, a headers-helper line naming
  `peroun-mcp-env headers <entry>` sets `keychain_entry` the same way.
- `read_only` is true for a name starting with `plugin:` and for scopes `Managed` and `Plugin`.
- Names pass `peroun_cli::command::Name::parse` or the line is skipped (`skipped` counts every
  non-empty line that is not a server line).
- Lengths: names `clean_line(_, 128)`; targets, commands and each argument `clean_line(_, 4096)`;
  at most 64 arguments, 64 environment names and 64 header names are kept.
- CRLF and trailing spaces are tolerated everywhere.

This crate already depends on `peroun-secrets` (P3-T02), for `valid_profile_id`; this task
changes no manifest.

## Shapes (recorded by P3-S1, agent CLI 2.1.358; see `docs/spikes/s4-cli-shapes.md`)

Neither `mcp list` nor `mcp get` has a `--json` form; both are text. No ANSI appears without a
TTY, but the status and `Issue:` texts carry server-provided text, so cleaning stays.

- `mcp list`:
  - The first line is `Checking MCP server health…`, then a blank line. With no servers the only
    line is `` No MCP servers configured. Use `claude mcp add` to add a server. `` (no servers,
    `skipped == 1`).
  - One server per line: `<name>: <target> - <glyph> <status text>`. The name is the text before
    the first `": "` (plugin names such as `plugin:demo-tools:demo-echo` hold `:` but not `": "`).
    The status starts at the first `" - "` that is followed by one of the glyphs `✔`, `✘`, `!`,
    `⏸`, `⊘`, `-` and a space; with no such match, at the last `" - "`. `detail` is the status
    text without the glyph and its space.
  - Statuses seen: `✔ Connected`; `✘ Failed to connect — <detail>`; `! Needs authentication`;
    `` ⏸ Pending approval (run `claude` here and approve when asked) ``;
    `` - Not checked (folder not trusted; run `claude` here) ``;
    `⊘ Disabled for this project (re-enable via /mcp)`. The word rules in Behaviour map them to
    Connected, Failed, NeedsAuth, NeedsApproval, NotChecked and Disabled.
    A 401 from a server with a configured `Authorization` header or a `headersHelper` is `Failed`
    (its text mentions `Authorization`, so the `fail` rule must stay first).
  - Targets: a stdio server prints its command and every argument, unredacted; a web server
    prints its URL unredacted (user info, query, fragment) followed by a space and `(HTTP)` or
    `(SSE)`. Other suffixes were not seen; the rules for `(stdio)` and for an unsuffixed
    `http(s)://` stay.
  - When a name is defined in several scopes, only the winning definition is listed (local over
    project over user), and a block follows after a blank line: `MCP config diagnostics ⚠`, a
    help line, `[Conflicting scopes]` and lines starting `├` or `└`. Parsing stops at the line
    starting `MCP config diagnostics`; it and the lines after it are not counted in `skipped`.
  - The list shows no scope; `scope` is `None`, except `Plugin` for names starting with `plugin:`.
- `mcp get <name>` (exit 1 with `No MCP server named "<name>". Configured servers: …` on stderr
  for an unknown name):
  - The first line is `<name>:`. Then two-space-indented `Key: value` lines, in this order when
    present: `Scope`, `Status` (glyph and text as in the list), `Issue` (the failure detail),
    `Type` (`stdio`, `http`, `sse`), `Command`, `Args` (one line, split on whitespace), `URL`.
    `Environment:` and `Headers:` open blocks of four-space-indented `NAME=value` and
    `Name: value` lines. A blank line and `To remove this server, run: claude mcp remove <name> -s
    <scope>` end the output; that line is ignored.
  - Scope by the first two words of the value: `User config` → User, `Project config` → Project,
    `Local config` → Local, `Dynamic config` → Plugin for a `plugin:` name, else Other; a value
    containing `managed` or `enterprise` → Managed (not observed). Matching by "contains" is wrong:
    `User config (available in all your projects)` contains `project`.
  - Values: the CLI prints `[REDACTED]` in place of some values (names it judges secret, such as
    `FAKE_TOKEN`, `Authorization`, `CLAUDE_PLUGIN_ROOT`) and others in clear (`FAKE_LOG`,
    `X-Demo`). The parser keeps names only, whatever the value.
  - A plugin's server prints `Command: stdio`, no `Args:` line, and the `Environment:` names
    `CLAUDE_PLUGIN_ROOT` and `CLAUDE_PLUGIN_DATA`. The command is kept as printed.
  - A `headersHelper` is never printed, by `get` or `list`. The web-server branch of the wrapper
    rule (a headers-helper line) therefore never matches; `keychain_entry` is set only by the stdio
    wrapper in `Command:`/`Args:`.
  - `get` health-checks the server, like `list` (0.1 to 2.7 s per server in the probe).

## Tests

- `list_fixture_parses`: `mcp-list.txt` gives the names, transports, statuses, read-only flags
  and targets in `EXPECTED.md`, in order.
- `status_words_mapped`: one example per rule above, plus `"✓ Connected"`, `"! Needs
  authentication"`, `` "⏸ Pending approval (run `claude` here and approve when asked)" `` →
  `NeedsApproval`, `"Not checked (untrusted folder)"`, `"???"` → `Unknown`.
- `failed_wins_over_connected`: `"✗ Failed to connect"` → `Failed`.
- `transport_from_suffix`: `"https://x.invalid/mcp (HTTP)"` → Http, target without the suffix;
  `"(SSE)"` → Sse; `"node server.js"` → Stdio; `"https://x.invalid"` with no suffix → Http.
- `list_ignores_banner_and_blank_lines`: a banner, blank lines and one valid line → one server,
  `skipped == 1`.
- `list_redaction_fixture`: `mcp-list-redaction.txt` gives the targets and details in
  `EXPECTED.md`, and none of its secrets listed there appears in `format!("{:?}")` or
  `serde_json::to_string` of the result, the diagnostics block included.
- `detail_words_redacted`: `"✘ Failed to connect — https://u:p@h.invalid/?t=abc"` → detail
  `Failed to connect — https://•••@h.invalid/?t=•••`; `"✘ Failed — Bearer abc --token xyz"` →
  `Failed — Bearer ••• --token •••`.
- `args_value_with_spaces_masked`: `mcp-get-args-spaces.txt` gives the args in `EXPECTED.md`
  (both parts of the value masked, `--verbose` kept); `redact_args(["--token","a","b","-v","c"])`
  → `["--token","•••","•••","-v","c"]`.
- `args_unbalanced_quotes_masked`: `mcp-get-args-quotes.txt` gives the args in `EXPECTED.md`
  (everything after `--token` is one `•••`); the same text as a `mcp list` program target gives
  `node /home/demo/srv.mjs --token •••`; neither result holds `fake-token-1234` or `fake-part-3`.
- `get_stdio_fixture_parses`: `mcp-get-stdio.txt` gives scope, command, args, environment names and
  status from `EXPECTED.md`.
- `get_http_fixture_parses`: `mcp-get-http.txt` gives the redacted URL and header names from
  `EXPECTED.md`.
- `values_never_kept`: for both `get` fixtures and an inline case
  (`Environment:\n    API_KEY=fake-token-1234`), no secret listed in `EXPECTED.md` (and not
  `fake-token-1234`) appears in `format!("{:?}")` or `serde_json::to_string` of the result.
- `redact_url_hides_userinfo_query_fragment`:
  `https://user:pw@h.invalid:8443/p?token=abc&x#frag` → `https://•••@h.invalid:8443/p?token=•••&x`.
- `redact_args_masks_secret_flags`: `["--token","abc","--api-key=xyz","--verbose","-p","8080",
  "API_KEY=abc"]` → `["--token","•••","--api-key=•••","--verbose","-p","8080","API_KEY=•••"]`.
- `redact_args_masks_token_shapes`: `ghp_abc`, `sk-abc`, `Bearer abc`, a 40-character
  `[A-Za-z0-9]` string with digits → `•••`; `/usr/local/bin/server`, `server.js`, `-y` unchanged.
- `wrapper_recognised`: `mcp-get-wrapper.txt` → `keychain_entry` and the real command from
  `EXPECTED.md`; a command named `peroun-mcp-env.exe` in another case is recognised too; a wrapper
  with an invalid entry id is shown as is, with `keychain_entry == None`.
- `crlf_tolerated`: each fixture with `\r\n` line ends parses to the same result.
- `never_panics_on_noise`: 1,000 byte strings from a fixed-seed generator written in the test, fed
  through `String::from_utf8_lossy` to both parsers and to both redactors: no panic.

## Rulings

- Redaction is applied in this crate, before any value leaves it. The host never re-parses CLI
  output.
- No regex dependency; hand-written scanning.

## Steps

- [x] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Parsers and redactors implemented.
- [ ] `cargo xtask check` passes.
