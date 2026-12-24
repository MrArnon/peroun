# Expected parse results

Every file here is synthetic: names, versions, paths, ports and hashes are invented, and the
shapes are the ones recorded in `docs/spikes/s4-cli-shapes.md` against agent CLI 2.1.358.
Values that look like secrets are fake. Parser tests assert against this file.

`•••` is `peroun_cli::mcp::MASK`. Lists are in output order. "None" is an absent optional value.

## Secrets that must never be kept

No parsed value, `Debug` string or `serde_json` output of any fixture contains any of:
`fake-token-1234`, `fake-plain-5678`, `fake-header-9012`, `fake-pass`, `[REDACTED]`,
`/home/demo/logs/stdio.log`, `fake-part-2`, `fake-part-3`, and no `mcp-` entry id in a serialised
result.

## `plugin-list-installed.json`

Output of `plugin list --json` (a bare array). `parse_plugin_list` gives 6 installed, 0
available, `dropped == 0`. The same id in two scopes is two rows.

| # | id | name | marketplace | version | scope | enabled | errors | update | description |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `demo-broken@demo-market` | `demo-broken` | `demo-market` | `0.0.1` | local | true | 1 | None | None |
| 2 | `demo-extra@demo-market` | `demo-extra` | `demo-market` | `0.3.1` | project | false | 0 | None | None |
| 3 | `demo-tools@demo-market` | `demo-tools` | `demo-market` | `1.2.0` | user | true | 0 | `1.4.0` | None |
| 4 | `demo-tools@demo-market` | `demo-tools` | `demo-market` | `1.4.0` | project | true | 0 | None | None |
| 5 | `demo-helper@builtin` | `demo-helper` | `builtin` | None | user | true | 0 | None | `A built-in plugin for tests` |
| 6 | `demo-quiet@builtin` | `demo-quiet` | `builtin` | None | user | false | 0 | None | `A built-in plugin the user turned off` |

- Row 1's error: `Path not found: /home/demo/market/plugins/demo-broken/hooks/missing.json (hooks)`.
- Row 3's update comes from `folderVersion` (`1.4.0`) differing from `version` (`1.2.0`).
- Rows 1, 2 and 4 have `projectPath` `/home/demo/work/api-service`; rows 3, 5 and 6 have none.
- Row 3's `mcpServers` holds `fake-token-1234`; it must not reach the result.

## `plugin-list-available.json`

Output of `plugin list --json --available`. 2 installed, 4 available, `dropped == 0`.

- Installed: `demo-tools@demo-market` (user, `1.2.0`, enabled, update None) and
  `demo-helper@builtin` (user, version None, enabled).
- Available, in order:

| id | name | marketplace | version | installed | cost |
| --- | --- | --- | --- | --- | --- |
| `demo-extra@demo-market` | `demo-extra` | `demo-market` | `0.3.1` | false | None |
| `demo-broken@demo-market` | `demo-broken` | `demo-market` | `0.0.1` | false | None |
| `demo-cmd@demo-market` | `demo-cmd` | `demo-market` | `2.0.0` | false | None |
| `demo-remote@demo-url-market` | `demo-remote` | `demo-url-market` | `0.1.0` | false | None |

- First id `demo-extra@demo-market`, last id `demo-remote@demo-url-market`.
- Descriptions: `Extra command that needs demo-tools`, `Points at a hooks file that does not exist`,
  `Installed by running a marketplace command`, `Remote plugin`.

## `plugin-details.txt`

Output of `plugin details demo-tools@demo-market`. `always_on == Some(1234)`. Components, in
order:

| kind | name | tokens |
| --- | --- | --- |
| skill | `greet` | 900 |
| skill | `wave` | 320 |
| agent | `reviewer` | None |
| hook | `SessionStart` | None |
| hook | `PreToolUse` | None |
| mcpServer | `demo-echo` | None |

## `plugin-details-not-installed.txt`

Output (stdout, exit 1) of `plugin details` for a plugin that is not installed:
`always_on == None`, no components.

## `marketplace-list.json` and `marketplace-list.txt`

`plugin marketplace list --json` and the text form of the same configuration. Both give the same
two entries; the text form's built-in directory entry is skipped.

| name | source | kind | plugins |
| --- | --- | --- | --- |
| `demo-market` | `/home/demo/market` | Directory | None |
| `demo-url-market` | `https://market.example.invalid/marketplace.json` | Url | None |

## `plugin-results.jsonl`

One `--json` result line per row, as the last stdout line of a plugin or marketplace write.
Fields per line (`command` / `outcome` / `failureCode`):

1. `install` / `ok` / none
2. `install` / `ok` / none (message names one dependency)
3. `enable` / `ok` / none
4. `enable` / `failed` / `already_in_goal_state`
5. `disable` / `ok` / none
6. `disable` / `failed` / `required_by_dependents` (`disableFirst`: `demo-extra@demo-market`)
7. `update` / `ok` / none (`updateOutcome` `updated`, `1.2.0` to `1.3.0`)
8. `update` / `ok` / none (`updateOutcome` `up_to_date`)
9. `uninstall` / `ok` / none
10. `uninstall` / `failed` / `not_installed_at_scope` (`installedScope` `local`)
11. `marketplace-add` / `ok` / none
12. `marketplace-add` / `failed` / `invalid_source`
13. `marketplace-update` / `ok` / none
14. `marketplace-remove` / `ok` / none (message names one uninstalled plugin)
15. `marketplace-remove` / `failed` / `not_configured`

## `mcp-list.txt`

Output of `mcp list`. 11 servers, `skipped == 1` (the banner line). Parsing stops at the
`MCP config diagnostics` line; nothing after it is read or counted.

| # | name | transport | target | status | scope | read-only |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `plugin:demo-tools:demo-echo` | stdio | `/usr/bin/true --demo` | failed | plugin | true |
| 2 | `demo-stdio` | stdio | `node /home/demo/servers/stdio-server.mjs --api-key •••` | connected | None | false |
| 3 | `demo-fail` | stdio | `/usr/bin/false` | failed | None | false |
| 4 | `demo-http` | http | `http://•••@127.0.0.1:47001/mcp?token=•••&x=•••` | failed | None | false |
| 5 | `demo-down` | sse | `http://127.0.0.1:9/sse` | failed | None | false |
| 6 | `demo-helper` | http | `http://127.0.0.1:47001/helper` | failed | None | false |
| 7 | `demo-oauth` | http | `http://127.0.0.1:47001/oauth` | needsAuth | None | false |
| 8 | `demo-project` | stdio | `node /home/demo/servers/stdio-server.mjs` | needsApproval | None | false |
| 9 | `demo-later` | stdio | `/usr/bin/true` | notChecked | None | false |
| 10 | `demo-off` | stdio | `node /home/demo/servers/stdio-server.mjs` | disabled | None | false |
| 11 | `demo-wrapper` | stdio | `node /home/demo/servers/stdio-server.mjs` | connected | None | false |

Only row 11 has `in_keychain` true: the wrapper is hidden and the real program shown.

Details (status text without its glyph, cleaned and redacted, ≤ 300 bytes, then `…`):

- 1 and 3: `Failed to connect — CONNECTION_CLOSED: Connection closed`
- 2 and 11: `Connected`
- 4: starts with `Failed to connect — Server rejected the configured Authorization header`
  (242 bytes, kept whole)
- 6: starts with `Failed to connect — Server rejected the Authorization header minted by`
  (341 bytes, so ≤ 300 bytes, then `…`)
- 7: `Needs authentication`
- 8: `` Pending approval (run `claude` here and approve when asked) ``
- 9: `` Not checked (folder not trusted; run `claude` here) ``
- 10: `Disabled for this project (re-enable via /mcp)`

## `mcp-list-redaction.txt`

Synthetic lines in the recorded `mcp list` layout, made to test redaction. 9 servers,
`skipped == 1`; parsing stops at the diagnostics line.

| name | transport | target | status |
| --- | --- | --- | --- |
| `demo-flags` | stdio | `node /home/demo/srv.mjs --api-key ••• --password=••• API_KEY=•••` | connected |
| `demo-shapes` | stdio | `/home/demo/bin/srv ••• ••• •••` | connected |
| `demo-url` | http | `https://•••@remote.example.invalid:8443/mcp?key=•••&mode=•••` | failed |
| `demo-echoed` | stdio | `/usr/bin/true` | failed |
| `demo-db` | stdio | `node /home/demo/db.mjs postgresql://•••@localhost/db redis://•••@cache.example.invalid:6379` | connected |
| `demo-header` | stdio | `npx -y remote-proxy --header ••• ••• ••• •••` | connected |
| `demo-eq` | stdio | `node /home/demo/srv.mjs --token=••• ••• --verbose` | connected |
| `demo-unbal` | stdio | `node /home/demo/srv.mjs --name •••` | connected |
| `demo-paren` | stdio | `/usr/bin/true` | failed |

Details:

- `demo-url`: `Failed to connect — Could not reach https://•••@remote.example.invalid:8443/mcp?key=•••
  (ECONNREFUSED)`
- `demo-echoed`: `Failed to connect — Server said: Bearer ••• is not valid`
- `demo-paren`: `Failed to connect — (https://•••@remote.example.invalid/mcp?key=•••)
  "https://•••@other.example.invalid/?t=•••",`

Secrets that must not appear anywhere in the result: `fake-token-1234`, `fake-pass`,
`fake-plain-5678`, `fake-header-9012`, `ghp_fakeFAKEfake0000`, `sk-fake0000`,
`abcdefghijklmnop0123456789ABCDEFGH`, `fake-part-2`, `fake-part-3`.

## `mcp-list-empty.txt`

0 servers, `skipped == 1`.

## `mcp-get-stdio.txt`

| field | value |
| --- | --- |
| name | `demo-stdio` |
| scope | user |
| transport | stdio |
| command | `node` |
| args | `/home/demo/servers/stdio-server.mjs`, `--api-key`, `•••` |
| url | None |
| env names | `FAKE_TOKEN`, `FAKE_LOG`, `FAKE_PLAIN` |
| header names | none |
| keychain entry | None |
| status | connected |
| read-only | false |

## `mcp-get-http.txt`

| field | value |
| --- | --- |
| name | `demo-http` |
| scope | user |
| transport | http |
| command | None |
| args | none |
| url | `http://•••@127.0.0.1:47001/mcp?token=•••&x=•••` |
| env names | none |
| header names | `Authorization`, `X-Demo` |
| keychain entry | None |
| status | failed |
| read-only | false |

## `mcp-get-wrapper.txt`

| field | value |
| --- | --- |
| name | `demo-wrapper` |
| scope | local |
| transport | stdio |
| command | `node` |
| args | `/home/demo/servers/stdio-server.mjs`, `--token`, `•••` |
| keychain entry | `mcp-0123456789abcdef01234567` (not serialised) |
| in keychain | true |
| env names | none |
| status | connected |
| read-only | false |

## `mcp-get-helper.txt`

An `http` server added with a `headersHelper`. The CLI does not print the helper, so:
name `demo-helper`, scope user, transport http, url `http://127.0.0.1:47001/helper`, no header
names, keychain entry None, status failed.

## `mcp-get-plugin.txt`

name `plugin:demo-tools:demo-echo`, scope plugin, transport stdio, command `stdio` (as the CLI
prints it), args none, env names `CLAUDE_PLUGIN_ROOT`, `CLAUDE_PLUGIN_DATA`, status failed,
read-only true.

## `mcp-get-project.txt`

name `demo-project`, scope project, transport stdio, command `node`, args
`/home/demo/servers/stdio-server.mjs`, env names `FAKE_PROJECT`, status needsApproval, read-only
false.

## `mcp-get-args-spaces.txt`

Synthetic. name `demo-spaced`, scope user, transport stdio, command `node`, args
`/home/demo/srv.mjs`, `--api-key`, `•••`, `•••`, `--verbose`, status connected.

## `mcp-get-args-quotes.txt`

Synthetic, with an unbalanced `"`. name `demo-quoted`, scope user, transport stdio, command
`node`, args `/home/demo/srv.mjs`, `--token`, `•••` (the secret-looking flag comes before the
quote, and everything after it is one mask), status connected.

## `errors/`

- `install-needs-confirmation.txt` (stderr) and `.stdout.txt` (stdout) of
  `plugin install demo-cmd@demo-market --scope local --json`, exit 1, stdin closed:
  `needs_terminal` is true. The stdout's last line is JSON with `failureCode`
  `command_source_refused` and `shownCommand.command` `/usr/bin/true`.
- `unknown-plugin.txt` (stderr) and `.stdout.txt` (stdout) of
  `plugin install nope@demo-market --json`, exit 1: `needs_terminal` is false; the first error line
  is `✘ Failed to install plugin "nope@demo-market": Plugin "nope" not found in marketplace
  "demo-market". …`; the JSON `failureCode` is `not_found`.
- `unknown-server.txt` (stderr, stdout empty) of `mcp get nope`, exit 1. The line also lists every
  configured server name.

## `market/` and `servers/`

- `market/` is a directory marketplace named `demo-market` with `demo-tools` (2 skills, 1 agent,
  hooks on `SessionStart` and `PreToolUse`, 1 MCP server `demo-echo`), `demo-extra` (one command;
  depends on `demo-tools`), `demo-broken` (its manifest names a hooks file that does not exist, so
  it installs and then reports a load error) and `demo-cmd` (a `command` source: installing it
  needs confirmation).
- `servers/stdio-server.mjs` answers `initialize` and `tools/list` over stdio and appends
  `start NAME=value …` for its `FAKE_*` variables to the file named by `FAKE_LOG`.
- `servers/http-401.mjs <port>` answers MCP requests with 401 and a `WWW-Authenticate` header,
  serves just enough OAuth discovery and client registration for the agent to report "Needs
  authentication", prints its port, and appends `METHOD path Authorization=<value or ->` to
  `FAKE_LOG`.
