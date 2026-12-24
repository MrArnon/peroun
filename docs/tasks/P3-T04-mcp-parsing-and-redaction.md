---
id: P3-T04
title: "MCP parsing and redaction"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T02]
test_commit: 2bd6df142aa3e56d2681d8d563b04a4d8d6ee4ba
feat_commit: 68d91f06fb3ceb533bd13efb28da9b2af53717de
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
    pub target: String,            // redacted program line or URL; the real program behind the wrapper
    pub status: McpStatus,
    pub detail: Option<String>,    // the cleaned, redacted status text: ≤ 300 bytes, then `…`
    pub scope: Option<McpScope>,   // when the list shows it
    pub read_only: bool,           // a plugin's or a managed server
    pub in_keychain: bool,         // started through Peroun's wrapper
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
    pub in_keychain: bool,         // Peroun's helper holds the values
    pub status: Option<McpStatus>,
    pub read_only: bool,
}
pub fn parse_mcp_list(stdout: &str) -> McpList;
pub fn parse_mcp_get(stdout: &str) -> Option<McpServerDetails>;
pub fn status_from_text(text: &str) -> McpStatus;
pub fn redact_url(url: &str) -> String;
pub fn redact_args(args: &[String]) -> Vec<String>;
pub fn redact_detail(text: &str) -> String;   // free text from the agent CLI or an MCP server
pub fn holds_secret(url: Option<&str>, args: &[String]) -> bool;   // P3-T08's add consent
```

## Behaviour

- **Values are never copied.** When a line holds a name and a value (environment `NAME=value`,
  header `Name: value`), the parser slices out the name only; no field, temporary kept in a
  struct, or error ever holds the value.
- **Status words**, matched on the cleaned, lower-cased text, first match wins: `fail` or `error`
  → `Failed`; `auth`, `sign in`, `log in`, `login` → `NeedsAuth`; `approval`, `approve` →
  `NeedsApproval` (a folder's shared server waiting for the user's approval; never `Pending`);
  `not checked`, `untrusted`, `not trusted`, `skipped` → `NotChecked`; `disabled`, `turned off` →
  `Disabled`; `pending`, `connecting`, `starting` → `Pending`; `connected` or `✓` → `Connected`;
  otherwise `Unknown`.
- **`redact_url`:** for `scheme://[userinfo@]host…` with any scheme `[A-Za-z][A-Za-z0-9+.-]*`
  (`https`, `postgresql`, `redis`, `mongodb+srv`, `wss`, …): user info (everything in the
  authority up to its last `@`, `redis://:pw@` included) becomes `•••@`; each query pair `k=v`
  becomes `k=•••` (a key with no value is kept); the fragment is dropped; scheme, host, port and
  path are kept. A string that is not such a URL goes through the argument rules instead.
- **Secret words:** `token`, `key`, `secret`, `pass`, `auth`, `bearer`, `cred`, `header`,
  `cookie`. A flag is secret-looking when its name (dashes and any `=…` removed, lower-cased)
  contains one of them, or when it is exactly `-H`.
- **`redact_args`** walks the arguments left to right. A *masking run*, once started, turns every
  following argument that does not start with `-` into `•••`; the first argument that starts with
  `-` ends it and goes through the rules below. Per argument, first match wins:
  1. `--name=value` or `-name=value` with a secret-looking name → `--name=•••` (the dashes as
     given), and a masking run starts (so `--token=a b` masks `b` too);
  2. a secret-looking flag without `=` → kept, and a masking run starts (the agent CLI prints
     arguments joined by spaces, so a value with spaces arrives as several arguments);
  3. `bearer` or `basic` (any case) → kept, and the next argument → `•••`;
  4. a word ending in `:` (quotes around it ignored) whose name is `authorization`,
     `proxy-authorization` or `cookie`, or contains a secret word → kept, and a masking run
     starts (header-shaped values such as `"Authorization: Bearer x"`);
  5. `NAME=value` with `NAME` matching `[A-Za-z_][A-Za-z0-9_]*` → `NAME=•••`;
  6. starting (any case) with `bearer` and a space, `sk-`, `ghp_`, `gho_`, `github_pat_`, `xox`,
     `glpat-`, `akia` or `eyj` (a JWT) → `•••`;
  7. 32 or more characters, all in `[A-Za-z0-9_+=-]`, with at least one letter and one digit →
     `•••`;
  8. an argument that holds a `scheme://` URL once leading `(`, `"`, `'`, `<` and trailing `)`,
     `"`, `'`, `>`, `,`, `.`, `;`, `:` are set aside → those characters kept around
     `redact_url` of the URL;
  9. anything else unchanged.
- **Unbalanced quotes** (program targets and `Args:` lines only, never details). The parser counts
  `"` and `'` in the text before splitting it. When either count is odd, the text cannot be split
  reliably: it is split on whitespace and goes through `redact_args` up to the first
  secret-looking flag (kept) or the first word that holds a quote, whichever comes first, and
  everything after that point becomes one `•••`, so a value with no secret-looking flag is still
  hidden.
- **`redact_detail`** cleans the text (`text::clean_line` with a 64 KiB bound), splits it on
  whitespace, passes the words through `redact_args` as one list, and joins them with single
  spaces. It does not bound the result; callers do. Parsers use it for the status detail, then
  `clean_line(_, 300)` (≤ 300 bytes, then `…`). The host uses it for every other piece of free
  text from the agent CLI or the SDK that reaches the webview (P3-T06, P3-T07, P3-T08). Server
  error bodies and the agent CLI's own messages can echo addresses and tokens.
- **`holds_secret`** is true only for values redaction would mask as secrets. The spec's
  Security 3 decides: "An address or argument that holds a secret (user info, a secret-named
  query parameter, a secret-named `NAME=value`, a secret flag's value) needs a native
  confirmation in the core first". So it is true for:
  - user info, or a query parameter whose key contains a secret word, in the URL or in any URL
    found in an argument (rule 8, any scheme, such as `postgresql://u:p@h/db`);
  - a `NAME=value` argument whose `NAME` contains a secret word (`GITHUB_TOKEN=x`), with the same
    secret words as the flags above;
  - a value masked by rules 1 to 4 (a secret-looking flag's value, the word after `bearer` or
    `basic`, a header-shaped value) or rule 6 (a token prefix).

  A plain query (`?page=2`), a fragment, a URL without user info (`redis://h:6379`), a
  `NAME=value` with a plain name (`LOG_LEVEL=debug`) and rule 7 (a long name such as a
  39-character dashed server name) do not count.
- **Wrapper.** When the command's file name, without `.exe` and compared case-insensitively, is
  `peroun-mcp-env`, and the arguments are `run <entry> -- <program> [args…]` with `<entry>`
  exactly `mcp-` and 24 lowercase hexadecimal digits (the form of P3-T05's `is_mcp_entry_id`,
  checked here), then `in_keychain = true`, `command =
  <program>`, `args = redact_args([args…])`. The same applies to `mcp list` program targets: the
  target becomes `<program> <redacted args>` and `in_keychain` is true, so lists show the real
  program, not the helper. Any other entry (a connection profile id such as `profile1`) is not
  recognised. The agent CLI never prints a `headersHelper`, so web servers are never recognised
  here; P3-T08 marks them from its own record.
- `read_only` is true for a name starting with `plugin:` and for scopes `Managed` and `Plugin`.
- Names pass `peroun_cli::command::Name::parse` or the line is skipped (`skipped` counts every
  non-empty line that is not a server line).
- Lengths: names `clean_line(_, 128)`; targets, commands and each argument `clean_line(_, 4096)`;
  at most 64 arguments, 64 environment names and 64 header names are kept.
- CRLF and trailing spaces are tolerated everywhere.

This task changes no manifest.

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
    rule (a headers-helper line) therefore never matches; `in_keychain` is set only by the stdio
    wrapper in `Command:`/`Args:`.
  - `get` health-checks the server, like `list` (0.1 to 2.7 s per server in the probe).

## Tests

- `list_fixture_parses`: `mcp-list.txt` gives the names, transports, statuses, read-only flags,
  keychain flags and targets in `EXPECTED.md`, in order.
- `wrapper_hidden_in_list`: row 11 of `mcp-list.txt` has the target
  `node /home/demo/servers/stdio-server.mjs` and `in_keychain` true; no other row has it.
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
- `redact_detail_masks_free_text`: `redact_detail("Failed https://u:p@h.invalid/?k=fake-token-1234
  Bearer fake-token-1234")` holds neither `fake-token-1234` nor `u:p@`.
- `detail_bracketed_urls_redacted`: a detail `(https://u:p@h.invalid/?t=x)` gives
  `(https://•••@h.invalid/?t=•••)`; `"https://u:p@h.invalid/?k=v",` gives
  `"https://•••@h.invalid/?k=•••",`.
- `detail_words_redacted`: `"✘ Failed to connect — https://u:p@h.invalid/?t=abc"` → detail
  `Failed to connect — https://•••@h.invalid/?t=•••`; `"✘ Failed — Bearer abc --token xyz"` →
  `Failed — Bearer ••• --token •••`.
- `args_value_with_spaces_masked`: `mcp-get-args-spaces.txt` gives the args in `EXPECTED.md`
  (both parts of the value masked, `--verbose` kept); `redact_args(["--token","a","b","-v","c"])`
  → `["--token","•••","•••","-v","c"]`.
- `unbalanced_quotes_without_flag_masked`: an `Args:` line `/srv.mjs --name "fake-plain-5678 more`
  → `["/srv.mjs","--name","•••"]`; with no quote it splits normally.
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
- `redact_args_masks_token_shapes`: `ghp_abc`, `sk-abc`, `Bearer abc`, `eyJhbGciOi.e30.sig`, a
  40-character `[A-Za-z0-9]` string with digits → `•••`; `/usr/local/bin/server`, `server.js`,
  `-y` unchanged.
- `redact_args_masks_connection_strings`: `postgresql://demo:fake-pass@localhost/db`,
  `redis://:fake-pass@h.invalid:6379`, `mongodb+srv://u:p@h.invalid/x` and
  `wss://u:p@h.invalid/s?k=v` → user info `•••@` (and `k=•••`); no `fake-pass` left.
- `redact_args_masks_header_values`: `["--header","\"Authorization:","Bearer","x\"","-v"]` →
  `["--header","•••","•••","•••","-v"]`; `["-H","Cookie:","a=b"]` → `["-H","•••","•••"]`;
  `["Authorization:","Bearer","x"]` → `["Authorization:","•••","•••"]`; `["Bearer","x"]` →
  `["Bearer","•••"]`.
- `redact_args_flag_with_equals_masks_following`: `["--token=a","b","--verbose"]` →
  `["--token=•••","•••","--verbose"]`.
- `wrapper_recognised`: `mcp-get-wrapper.txt` → the real command and args from `EXPECTED.md`,
  `in_keychain` true, and neither `format!("{:?}")` nor `serde_json::to_string` holds the `mcp-`
  entry id; a command named `peroun-mcp-env.exe` in another case is recognised too; a wrapper with
  an invalid entry id, or with `profile1`, is shown as is, with `in_keychain` false.
- `holds_secret_only_for_masked_secrets`: true for `https://u:p@h.invalid/mcp`,
  `https://h.invalid/mcp?api_key=x`, `["--api-key","x"]`, `["--token=x"]`, `["Bearer","x"]` and
  `["ghp_x"]`, `["postgresql://u:p@h.invalid/db"]`, `["https://h.invalid/?api_key=x"]` and
  `["GITHUB_TOKEN=x"]`; false for `https://h.invalid/mcp?page=2#top`,
  `["--verbose","-p","8080"]`, `["redis://h.invalid:6379"]`, `["LOG_LEVEL=debug"]` and the
  39-character name `my-long-server-name-with-digits-2026-ab`.
- `crlf_tolerated`: each fixture with `\r\n` line ends parses to the same result.
- `never_panics_on_noise`: 1,000 byte strings from a fixed-seed generator written in the test, fed
  through `String::from_utf8_lossy` to both parsers and to both redactors: no panic.

## Rulings

- Redaction is applied in this crate, before any value leaves it. The host never parses CLI output;
  for free text it passes on (error lines, messages, live status errors) it calls `redact_detail`.
- No regex dependency; hand-written scanning.

## Steps

- [x] Shapes section confirmed or replaced by P3-S1.
- [ ] Tests written blind and failing.
- [ ] Parsers and redactors implemented.
- [ ] `cargo xtask check` passes.
