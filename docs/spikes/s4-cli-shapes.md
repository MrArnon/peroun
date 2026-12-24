# Spike S4: agent CLI output shapes (P3-S1)

- Date: 2026-12-24
- CLI: `claude` 2.1.358 (native build). SDK: `@anthropic-ai/claude-agent-sdk` 0.3.353, the version
  the sidecar pins, installed in the ignored `spike/p3/` folder for C13 only. Node.js 26.7.0.
- Scratch: every command ran under `env -i` with a fresh `mktemp -d` folder holding
  `CLAUDE_CONFIG_DIR`, `HOME`, `TMPDIR`, two git folders as working folders (one untrusted, one
  marked trusted in the scratch config) and copies of `fixtures/cli/market` and
  `fixtures/cli/servers`. `HOME` was moved into the scratch folder too, so nothing under the real
  home could be read. stdin was `/dev/null` for every run; stdout and stderr went to files, so no
  run had a TTY.
- Network: `HTTPS_PROXY` and `HTTP_PROXY` pointed at a local proxy that logs the request line and
  answers 403; `NO_PROXY=127.0.0.1,localhost` let the CLI reach the local test servers directly.
- Machine-wide managed settings: none present, so managed entries were not observed.
- No sign-in, no prompt, no model request. Only `plugin`, `plugin marketplace` and `mcp`
  subcommands, their `--help`, and one SDK session per C13 check that never received a prompt.
- Scripts (ignored by git): `spike/p3/{c.sh,r.sh,proxy.mjs,sdk/toggle.mjs}`. Scratch removed after
  the run.

## Decisions

- **C6, marketplace list: JSON.** `plugin marketplace list --json` exists and prints an array. The
  text form stays as a fallback fixture only.
- **C8, MCP list: text.** `mcp list` has no `--json`; neither has `mcp get`. Both are parsed as text.
- **C10, `headersHelper`: usable.** `mcp add-json` accepts it on `http` servers; `mcp list`,
  `mcp get` and SDK sessions run it and send its `Authorization` header; `mcp get` does not show it.
- **C12, sign-in: `mcp login <name>` in a terminal.** It exists, refuses without a TTY ("this isn't
  an interactive terminal"), and refuses stdio servers. `--no-browser` prints the address instead.
- **C13, persistent MCP on/off: yes, per folder, but not on the command line.** There is no
  `mcp enable` or `mcp disable` (exit 1, `unknown command`). The SDK's `toggleMcpServer(name,
  false)` writes the name into `disabledMcpServers` of the session folder's entry in the agent's
  user config; `mcp list` and `mcp get` in that folder then show `⊘ Disabled for this project
  (re-enable via /mcp)`, a new session reports `disabled`, and another folder is unaffected.
  `toggleMcpServer(name, true)` removes it. It works for user, project (`.mcp.json`) and plugin
  servers alike. There is no switch for "every folder". This needs the owner (see Open points).
- **C14, `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`: keep it.** Marketplace add and update,
  install, disable, list, details and `mcp list` behave the same, and their background connections
  drop from one per command to none.

## Results

Times are wall clock on the maintainer's laptop with a warm disk. "Proxy" counts connection
attempts the refusing proxy logged during the run, without the flag of C14, unless the row says
so.

| # | Command | Exit | stdout | stderr | Time | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| C1 | `plugin list --json`, nothing installed | 0 | JSON array of 7 built-in items (`<name>@builtin`) | empty | 0.14 s | Built-ins always present; proxy 1 |
| C1 | `plugin list --json`, installed at user, project and local, one disabled, one failing | 0 | JSON array, one item per plugin per scope | empty | 0.09 s | Same id appears once per scope; a failing plugin has `errors` (`Hook load failed: JSON Parse error: …` for a broken hooks file, `Path not found: … (hooks)` for a missing one; a hooks file of the wrong schema loads silently with no error); proxy 1 |
| C1 | `plugin list` (text) | 0 | `Installed plugins:` then `❯ <id>` blocks with `Version:`, `Read from:`, `Scope:`, `Status: ✔ enabled` or `✘ disabled`, then `Built-in plugins:` | empty | 0.09 s | Text form not needed |
| C2 | `plugin list --json --available` | 0 | `{"installed":[…],"available":[…]}`; 5.3 KB here | empty | 0.12 s | Installed plugins are left out of `available`; no cost figures; proxy 3 (2 with C14's flag): it tries to refresh the built-in directory |
| C3 | `plugin details <id>`, installed | 0 | Text: header, `Component inventory`, `Projected token cost`, optional per-component table | empty | 0.09 s | Built-ins work too |
| C3 | `plugin details <id>`, not installed or unknown | 1 | `Plugin "<id>" not found. Run …` | empty | 0.09 s | Error on stdout |
| C4 | `plugin install <id> --scope user` | 0 | `Installing plugin "<id>"...✔ Successfully installed plugin: <id> (scope: user)` | empty | 0.13 s | Spinner text and result on one line |
| C4 | `plugin install <id> --scope project --json` | 0 | one JSON result line | empty | 0.11 s | Dependencies installed with it: message says `(+ 1 dependency: demo-tools)` |
| C4 | `plugin install <id> --scope local` (local) | 0 | as above | empty | 0.12 s | Writes the folder's `.claude/settings.local.json` |
| C4 | `command`-source plugin, stdin closed, no `--yes`, `--json` | 1 | Notice lines (command, mode, "Not an interactive terminal…") then the JSON line with `failureCode` `command_source_refused` and `shownCommand` | one-line reason | 0.09 s | Text form: same notice, `Installing plugin…`, reason on stderr. Nothing ran |
| C5 | `plugin disable <id> --scope project --json` refused by a dependent | 1 | JSON line, `failureCode` `required_by_dependents`, `reverseDependents`, `disableFirst` | `✘ Failed to disable plugin "<id>": …` | 0.09 s | Text form: stdout empty |
| C5 | `plugin enable` and `disable` with no scope | 0 | `✔ Successfully disabled plugin: <name> (scope: local)` | empty | 0.10 s | Auto-detects the scope that holds it |
| C5 | `plugin enable` already enabled | 1 | JSON `failureCode` `already_in_goal_state` | `✘ Failed to enable…` | 0.08 s | |
| C5 | `plugin update <id>` | 0 | text: `Checking for updates…` then `✔ Plugin "<name>" updated from 1.2.0 to 1.3.0 for scope local (<folder>). Restart to apply changes.`; JSON: `updateOutcome` `updated` or `up_to_date`, `oldVersion`, `newVersion` | empty | 0.11 s | No scope picks the innermost scope |
| C5 | `plugin uninstall <id> --scope <s> --json` | 0 | JSON line, `keptData` | empty | 0.14 s | Wrong scope: exit 1, `not_installed_at_scope`, `installedScope`. Uninstalling a dependency of a disabled plugin is not refused |
| C6 | `plugin marketplace list` | 0 | `Configured marketplaces:` then indented `❯ <name>` and `Source: <Kind> (<where>)` blocks | empty | 0.09 s | Text lists the built-in directory; JSON does not |
| C6 | `plugin marketplace list --json` | 0 | JSON array: `name`, `source` (`directory`, `url`), `path` or `url`, `installLocation` | empty | 0.08 s | No plugin count in either form; `[]` when only the built-in exists |
| C7 | `plugin marketplace add <dir>` | 0 | `Adding marketplace…✔ Successfully added marketplace: <name> (declared in user settings)` | empty | 0.13 s | Adding again: exit 0, "already on disk". A directory is read in place, not copied |
| C7 | `plugin marketplace add <url> --json` (local HTTP server) | 0 | JSON line, `message` with the steps | empty | 0.17 s | `file://` git URLs are refused (`invalid_source`); git and GitHub sources not probed (network) |
| C7 | `plugin marketplace update <name> --json` | 0 | JSON line | empty | 0.09 s | `--json` only with a name |
| C7 | `plugin marketplace update` (all) | 0 | `Updating marketplaces...… could not be refreshed and was skipped (see --debug)` `✔ Successfully updated 1 marketplace` | empty | 0.11 s | The built-in directory refresh fails behind the proxy without failing the command |
| C7 | `plugin marketplace remove <name> --json` | 0 | JSON line; `message` lists the plugins it uninstalled | empty | 0.70 s | **Removes every plugin from that marketplace in every scope**, with their data. Unknown name: exit 1, `not_configured` |
| C8 | `mcp list`, nothing configured | 0 | `` No MCP servers configured. Use `claude mcp add` to add a server. `` | empty | 0.09 s | |
| C8 | `mcp list`, trusted folder, 8 servers | 0 | `Checking MCP server health…`, blank, one line per server, optional diagnostics block | empty | 2.3 s | Every stdio server started; every remote one contacted |
| C8 | `mcp list`, untrusted folder | 0 | as above | empty | 0.6 s (2.2 s with the OAuth server) | User and plugin stdio servers `- Not checked`; `.mcp.json` servers `⏸ Pending approval`; **local-scope stdio servers are started**; remote servers are contacted |
| C9 | `mcp get <stdio name>` | 0 | `<name>:` then indented `Key: value` lines, an `Environment:` block of `NAME=value`, blank, `To remove this server, run: …` | empty | 0.7 s | Health-checks the server |
| C9 | `mcp get <http name>` | 0 | same with `Issue:`, `URL:` and a `Headers:` block of `Name: value` | empty | 0.3 s | Values: see finding 6 |
| C10 | `mcp add-json --scope user <name> <json>` with `headersHelper` | 0 | `Added http MCP server <name> to user config` | empty | 0.12 s | Accepted; run by `mcp list`, `mcp get` and sessions |
| C10 | `mcp add-json --scope local <name> <json>`, stdio command = wrapper `run <id> -- node server.js` | 0 | `Added stdio MCP server <name> to local config` | empty | 0.29 s | The wrapper started the server; `mcp get` shows the wrapper and its args |
| C10 | `mcp add-json` with JSON `-` and stdin closed | 1 | empty | `There is no JSON on stdin. Pipe it in, or pass it as the argument.` | 0.08 s | |
| C11 | `mcp add-json` a name that exists in the same scope | 1 | empty | `MCP server <name> already exists in user config` | 1.2 s | Same name in another scope is accepted |
| C11 | `mcp list` with one name in user, project and local | 0 | one line for the name (local wins), then a `MCP config diagnostics ⚠` block naming every scope | empty | 3.7 s | |
| C11 | `mcp remove <name>` in several scopes, no `--scope` | 1 | empty | `MCP server "<name>" exists in multiple scopes:` with file paths, then one `claude mcp remove <name> -s <scope>` per scope | 0.5 s | |
| C11 | `mcp remove --scope <s> <name>` | 0 | `Removed MCP server <name> from <scope> config` and `File modified: <path>` | empty | 0.7 s | Not in that scope: exit 1, `No MCP server named "<name>" in <scope> scope` (project: `… in .mcp.json`) |
| C12 | `mcp login <http name>`, no TTY | 1 | empty | `Couldn't complete authentication for "<name>": this isn't an interactive terminal. …` | 0.4 s | `--no-browser` given; it contacted only the local server |
| C12 | `mcp login <stdio name>` | 1 | empty | `"<name>" doesn't support OAuth login — it's only available for HTTP and SSE servers.` | 0.3 s | |
| C13 | `mcp enable <name>`, `mcp disable <name>` | 1 | empty | `error: unknown command 'enable'` | 0.4 s | No CLI switch |
| C13 | SDK `toggleMcpServer(name, false)` then `true`, no prompt | — | — | — | 1.3 s per session | Persists per folder; see Decisions |
| C14 | C1, C2, C4, C7 add and update, C3, C8 with the flag | same as without | same | same | same | Proxy 0 for every command except `--available` (2) and `marketplace update` with no name (1) |
| C15 | Any command, no TTY, with `TERM=xterm-256color FORCE_COLOR=1`, or `NO_COLOR=1 TERM=dumb` | — | no ESC byte in any of 168 recorded stdout files or their stderr | none | — | Glyphs (`❯ ✔ ✘ ⏸ ⊘ ⚠ ├ └ —`) remain |
| C16 | Unknown plugin id: install / update / uninstall / details | 1 | JSON with `failureCode` `not_found` / `not_found` / `not_installed`; details prints `Plugin … not found` | `✘ Failed to …` | 0.08 s | |
| C16 | Unknown plugin id: `enable` / `disable` | **0** | `Successfully enabled plugin: nope (scope: user)` | empty | 0.09 s | The CLI writes an entry for a plugin that does not exist |
| C16 | Unknown server: `mcp get`, `mcp remove`, `mcp login` | 1 | empty | `No MCP server named "<name>". Configured servers: <every name>…` | 0.08 s | The list of every server name goes to stderr |
| C16 | Bad scope: plugin commands | 1 | empty | `Unknown scope "bogus". Use one of: user, project, local` | 0.07 s | marketplace remove: `✘ Unknown scope 'bogus'. …` |
| C16 | Bad scope: `mcp add-json`, `mcp remove` | 1 | empty | `Invalid scope: bogus. Must be one of: local, user, project, dynamic, enterprise, claudeai, managed, agent` | 0.08 s | Bad JSON and bad names: one line each on stderr |
| C17 | `--` before the positional argument, every subcommand used | as without | as without | as without | — | Accepted by `plugin install, enable, disable, update, uninstall, details`, `marketplace add, update, remove`, `mcp get, add-json, remove, login`; `mcp get -- -x` looks up a server named `-x`, `mcp get -x` is `unknown option '-x'` |

## Findings

1. **Every run tries to reach the network** without C14's flag: 112 `CONNECT` attempts to the
   vendor's API host and 6 to a storage host over the probe, about one per command. All were
   refused and no command failed because of it. With the flag, only `plugin list --available` and
   `plugin marketplace update` (no name) still try, to refresh the built-in directory. The spec's
   point 4 (the flag on every management command) holds.
2. **`--json` exists on most plugin writes**: `install`, `enable`, `disable`, `update`,
   `uninstall`, `marketplace add`, `marketplace remove`, `marketplace update <name>`. The result is
   one JSON object on the **last line** of stdout; human notices may come before it (a
   command-source install prints four). Exit codes are the same as without `--json`. Failed runs
   also print a `✘ …` line on stderr.
3. **Installed list is global.** `plugin list --json` returns project and local installs of
   **every** folder, each with `projectPath` (canonical: `/private/var/…` on macOS where the
   working folder was `/var/…`). `enabled` is computed for the working folder: an item whose
   `projectPath` is another folder reads `enabled: false` whatever its own settings say.
   `projectEnabled` is true when the working folder's shared settings enable it.
4. **No "update available" field.** For a directory marketplace, `folderVersion` is the version in
   the marketplace folder; when it differs from `version`, an update is available. Git and URL
   marketplaces were not probed for this field.
5. **Plugin items carry `mcpServers`** with the plugin's server configuration, which can include
   `env` values. The plugin parser must not keep this field.
6. **Where MCP values appear.** `mcp list` prints each server's full command line and URL, with
   user info, query and fragment, unredacted. `mcp get` prints `Args:` unredacted, the URL
   unredacted, and each environment variable and header as `NAME=value` / `Name: value`, replacing
   the value by `[REDACTED]` only for names it judges secret (`FAKE_TOKEN`, `Authorization`, plugin
   paths); `FAKE_LOG`, `FAKE_PROJECT` and `X-Demo` were printed in clear. Plugin servers show
   `Command: stdio` (a CLI quirk) and no `Args:` line.
7. **`headersHelper` is invisible** in `mcp get` and `mcp list`; only the URL shows. The CLI's own
   failure text names it `headers[redacted]` for `http` servers and `headersHelper` for `sse`
   ones, so no parser may rely on that wording. So Peroun cannot learn from the
   CLI which keychain entry an `http` server uses (see Open points).
8. **Status glyphs** in `mcp list` and `mcp get`: `✔ Connected`, `✘ Failed to connect` (with
   `— <detail>` in the list, an `Issue:` line in get), `! Needs authentication`, `⏸ Pending
   approval (…)`, `- Not checked (folder not trusted; …)`, `⊘ Disabled for this project (…)`.
   With `headers.Authorization` or a `headersHelper` set, a 401 is `Failed`, not `Needs
   authentication`: the CLI turns off its OAuth fallback.
9. **Scopes in `mcp get`**: `User config (available in all your projects)`, `Project config (shared
   via .mcp.json)`, `Local config (private to you in this project)`, `Dynamic config (from command
   line)` for plugin servers. Managed was not observed.
10. **Trust.** In an untrusted folder the CLI does not start user, plugin or managed stdio servers
    but **does** start local-scope ones (the wrapper server connected) and contacts every remote
    server. A folder outside any git repository (the scratch home) behaved as trusted.
11. **Marketplace remove uninstalls** the marketplace's plugins in every scope and deletes their
    data; the JSON result names them only inside `message`.
12. **`enable` and `disable` accept ids that are not installed** and report success. Peroun should
    only offer them for ids its list returned.
13. **SDK status rows** (`mcpServerStatus()`) have `name, status, error, config, transport, scope,
    source`; statuses seen: `connected`, `failed`, `pending`, `needs-auth`, `disabled`; plugin
    servers have scope `dynamic`. `config` holds the full configuration (P3-T06 already drops it).
14. **No ANSI** in any output without a TTY, even with `FORCE_COLOR=1`. The cleaner is still needed
    for server-provided text in `Issue:` lines and error details.

## Open points for the owner (resolved; see Rulings)

1. **MCP switch (question 6).** A persistent off exists, per folder, through the SDK only. Two
   consequences:
   - the spec's per-session "Turn off here" (P3-T06 `session/mcpToggle`) is not per session: it
     turns the server off for that folder in every later session and terminal, until turned on
     again;
   - a row switch is possible for a chosen folder, through an open session in that folder, but not
     for "Everywhere" and not without a session.

   Options: (a) keep no row switch and rename "Turn off here" to "Turn off in this folder" with
   that meaning (smallest change: P3-T06 and P3-T11 wording); (b) add a per-folder switch that
   needs an open session in that folder; (c) (b) plus a short-lived headless SDK session to apply
   it, which approach C rejected. The tasks are unchanged until the owner chooses.
2. **Keychain entry of a web server.** `mcp get` does not show `headersHelper`, so P3-T08's
   remove cannot find the entry of an `http` or `sse` server from the CLI output. Options: keep a
   name-to-entry map, without values, in `extensions.json`; or leave orphaned entries for web
   servers. Stdio servers are unaffected (the wrapper shows in `Args:`).
3. **Pending approval.** Under P3-T04's word rules `⏸ Pending approval` maps to `Pending`
   ("starting"), but it means the folder's `.mcp.json` server waits for the user's approval in a
   terminal. The UI may want to say so; this touches P3-T04's Behaviour, so it is listed, not
   changed.

4. **Folder of project and local plugins.** `plugin list --json` returns the project and local
   installs of every folder, each with `projectPath`, and `enabled` is only right for the working
   folder. P3-T03's `Plugin` has no field for the folder, so P3-T07 cannot keep only the chosen
   folder's rows. Proposal: add `project_path: Option<String>` (canonical, as the CLI prints it)
   to `Plugin`, run the list in the chosen folder, and keep user rows plus rows whose
   `project_path` equals the folder's canonical path ("Everywhere": user rows only).
5. **`plugin update` without a scope updates one scope only**, the innermost that holds the plugin
   (local over project over user); the other scopes keep the old version. P3-T02's `PluginUpdate`
   has no scope. Proposal: give it `scope: Option<Scope>` and pass the row's scope.
6. **`--json` forms.** `plugin marketplace list --json` gives structured data, and the plugin
   writes have a one-line JSON result (`failureCode`, `updateOutcome`, `reverseDependents`, …).
   P3-T02's argument table uses the text forms; P3-T03 reads both list forms, so nothing breaks.
   With the text forms, P3-T07's `{message: first stdout line}` is wrong for `update`, whose first
   line is `Checking for updates…`. Proposal: `MarketplaceList` → `plugin marketplace list
   --json`, and `--json` on install, uninstall, enable, disable, update, marketplace add, update
   (with a name) and remove, with the message taken from the last line's `message`.

## Rulings

The owner asked for the recommended answers; the coordinator applied them on 2026-12-24. Each
ruling names the tasks it changed.

1. **MCP switch: no row switch; "Turn off in this folder".** The off state lasts and belongs to a
   folder, so the control says so and is applied through an open session in that folder; with
   none it is disabled ("Open a session in this folder to turn it off"). No headless session is
   started, because approach C was rejected for running servers and hooks unasked. P3-T06,
   P3-T11.
2. **Keychain entry of a web server: a record in `extensions.json`.** The agent CLI never shows a
   `headersHelper`, so Peroun keeps server name, scope, folder, entry id and the variable and header
   names (never a value) and removes entries only through that record; a missing record is reported,
   not guessed, so a wrong entry is never deleted. P3-T05, P3-T08.
3. **Pending approval is its own status, "Needs approval".** It means a shared server waits for
   the user in a terminal, not that it is starting; the hint says "Approve it in a terminal
   session in this folder". P3-T04, P3-T11.
4. **Plugin folder: `Plugin.project_path`.** The list is global and `enabled` is only right for
   the working folder, so the host keeps rows without a folder plus the chosen folder's rows;
   "Everywhere" shows rows without a folder. P3-T03, P3-T07.
5. **Plugin update takes a scope.** Without one, the agent CLI updates only the innermost scope;
   the UI passes the row's scope so the row it shows is the one that changes. P3-T02, P3-T07,
   P3-T10.
6. **`--json` forms where they exist.** They carry failure codes and the real result line; the
   message comes from the last JSON line. P3-T02, P3-T07.
7. **Marketplace remove confirms with the full list.** The agent CLI uninstalls the marketplace's
   plugins in every scope and folder, which a folder-filtered list cannot show, so the core asks
   with a native dialog listing them all. P3-T07, P3-T10 (the coordinator's note named P3-T11;
   the marketplace panel is P3-T10).
8. **Enable and disable are checked by listing.** The agent CLI exits 0 for ids that are not
   installed, so the job checks the id before and the state after. P3-T07.
9. **Health checks only with the user's consent.** A check starts local programs, even
   local-scope ones in an untrusted folder, and Peroun cannot tell reliably whether the agent
   trusts a folder. So no check runs on its own: only Check now, or the interval the user turns on
   (off by default), runs one, and the panel always says that checking starts every configured
   local server. P3-T08, P3-T11.
10. **Redaction reviewed against what the agent CLI printed.** Arguments, URL user info, query
    values and fragments, environment values and header values were already covered by P3-T04;
    status details were not, since server error bodies and the CLI's own messages can echo
    addresses and tokens. P3-T04 now redacts details word by word, and two test rows and a
    synthetic fixture (`mcp-list-redaction.txt`) cover them, with the diagnostics block. P3-T03
    gains a test that the plugin list's `mcpServers` values never reach its result.
11. **Values with spaces after a secret flag.** `Args:` is one line split on whitespace, so a value
    with spaces became several arguments and only the first was masked. After a secret-looking
    flag, every following argument up to the next flag-shaped one (`-x`, `--name`; URL-safe base64
    can start with `-`) is masked; when the text
    holds an unbalanced `"` or `'`, everything after the flag is masked. P3-T04, with
    `mcp-get-args-spaces.txt` and `mcp-get-args-quotes.txt`.

12. **The panel starts empty.** The agent CLI lists a folder's servers only through `mcp list`,
    which checks them, so until the user presses Check now the MCP tab shows the notice, Check now
    and "Not checked yet"; an earlier result for the same folder in this app run is kept in memory.
    P3-T11.
13. **Server details warn before they check.** `mcp get` checks the server it reads, so opening
    details shows "Details check this server: a local server is started, a remote one is
    contacted." and then runs it. P3-T11.
14. **Masking after a secret flag may hide a plain argument** that follows the value (for example
    `--api-key x server.js` hides `server.js`). Hiding too much is accepted over showing a secret.
    P3-T04.
15. **The Not checked text keeps the agent's trust wording.** "This folder is not trusted yet"
    describes the agent's own folder trust, which a session in that folder can grant; Peroun never
    marks a folder trusted itself. P3-T11.
16. **Token-shaped path segments and bare query keys are masked.** Several hosted MCP services put
    the API key in the URL path, and the spec keeps the path, so such a URL was shown in clear. A
    path segment or a query key with no value is masked when it matches a token shape: a known
    token prefix, a JWT, or a run of 32 or more letters and digits. It counts as a secret for the
    consent check. A UUID or a plain name stays. P3-T04.

### Review of the probe

An independent review of `spike/P3-S1` (0 Critical, 10 Important, 13 Minor) was ruled on by the
coordinator under the owner's delegation, 2026-12-24.

1. **I1, I2. Every piece of free text is redacted.** P3-T04 exports `redact_detail`; live status
    errors (P3-T06 host) and job error lines and messages (P3-T07, P3-T08) go through it, because
    the SDK's errors and the agent CLI's stderr can echo the URLs and arguments it was given.
2. **I3. Five more secret shapes.** URLs of any scheme lose their user info (database connection
    strings are a normal way to configure servers); `--header`, `-H`, `cookie` and header-shaped
    `Authorization:` values start a masking run; URLs inside brackets or quotes in details are
    found; `--token=a b` masks `b`; unbalanced quotes without a secret flag mask from the quote
    on. Each has a fixture line or a test row; JWTs (`eyJ…`) were added to the token prefixes.
3. **I4. Remove never runs `mcp get`.** That would check, and so start, the server without
    consent; remove decides from the record and the `inKeychain` flag the UI already holds.
4. **I5. Details show the names Peroun keeps.** The agent CLI prints no names for a wrapped or
    helper-backed server, so the record also holds the variable and header names (never values)
    and details are enriched from it without reading the keychain.
5. **I6. "Turn off for me" works.** A local-scope enable or disable accepts the same id at a
    wider scope, and the after-check reads the effective state; P3-T12 checks it for real, since
    the probe did not record it.
6. **I7. The available list loads on request.** It reaches the plugin directories even with the
    traffic flag, so it loads only on "Show available plugins", next to "This contacts the plugin
    directories."; the spec lists that action and opening server details among the user actions
    that may reach the network; P3-T12 asserts the recorded attempt count for it and states that
    `mcp list` and `mcp get` reach the local test servers through `NO_PROXY`.
7. **I8. The JSON marketplace form is tested**, since it is now the primary path.
8. **I9. Lists hide Peroun's wrapper** (`in_keychain` on list rows), as the spec always said.
9. **I10. No secret-looking URL or argument is added, and no JSON in argv.** The agent writes URLs
    and arguments to its config in clear, so P3-T08 refuses one that redaction would mask; and
    `RunSpec` gains `stdin`, so `mcp add-json -` reads its JSON from stdin.
10. **Minors.** All 13 applied as wording or consistency fixes: the spec's stale passages and
    amendments, the plan's header, decisions, lanes and review focus, the P3-S1 task file (scratch
    `HOME`, files, fixtures, `feat_commit`), the last-line message fallback, test wording and
    names, the component-name rule, one detail length wording, the entry-id form checked in the
    parser, the user-scope record key, a canonical session-folder lookup through the core
    (`ext_sessions_in_folder`), P3-T12's stale skip and its new end-to-end and cross-platform
    checks, and `inKeychain` in place of the entry id across IPC.

### Re-review of the probe

A scoped re-review of the review's commit found 1 Important and 6 Minor points, ruled on by the
coordinator on 2026-12-24.

1. **R1. Redact first, then cut.** A cut before redaction can split a secret
   (`postgresql://admin:secr…` has no `@` left), so the P3-T07 error line, the P3-T06 live error
   and the P3-T08 health line are redacted whole and only then bounded; the sidecar keeps live
   errors up to 64 KiB for that. Each has a test row with a URL cut at the boundary.
2. **R2. Consent instead of refusal, and only for real secrets.** Refusing every URL with a query
   or every long name blocked harmless servers, and servers that take a secret only as an
   argument cannot use a variable (no shell expands it). `holds_secret` (P3-T04) is true only for
   user info, a secret-named query parameter and a secret flag's value; then the core asks "This
   looks like a secret. It will be stored in clear in the agent's configuration and visible to
   other local programs while it is added." with Cancel as the default and "Add anyway". A plain
   `?page=2` asks nothing. (The final check below widened `holds_secret` and changed the text and
   the keys.)
3. **R3.** Every description of the keychain record now names the variable and header names it
   holds.
4. **R4.** P3-T11 asks `extSessionsInFolder` when details open, on a folder change and on agent
   `ready` and `closed` events; the test mocks it; `CoreConfig.sessions` lists open sessions only;
   the plan names the command; its test moved to `ext_mcp.rs`.
5. **R5.** The plan says the runner may feed stdin, and P3-T12 notes that the piped `add-json -`
   form was not probed here (only the closed-stdin error was recorded).
6. **R6.** `McpServerDetails.keychain_entry` had no consumer left and was removed; `in_keychain`
   carries what the UI needs, and the entry id never leaves the core.
7. **R7.** The plan's test lists follow the task files' order and are wrapped.

### Final check of the probe

The final check of the re-review's commit found 2 Important and 2 Minor points, ruled on by the
coordinator on 2026-12-24.

1. **F1. The boundary tests bite.** A prefix of 469 (P3-T06), 269 (P3-T07) or 173 (P3-T08)
   characters puts the cut inside the password, so a cut-then-redact implementation keeps
   `fake-pass-lo` and fails; each row says so and asserts `postgresql://•••@` and no `fake`.
   With the old prefixes the cut fell before the password and the tests passed either way.
2. **F2. `holds_secret` covers what redaction masks.** User info in any URL found in an argument
   (the database connection strings I3 was raised for) and a secret-named `NAME=value`
   (`GITHUB_TOKEN=x`) now need consent too, as the spec's Security 3 says.
3. **F3. The consent text says what really happens:** "This looks like a secret. It will be stored
   in clear in the agent's configuration and passed on the server's command line each time it
   starts." The JSON no longer passes on Peroun's command line, but the value sits in the server's
   argv whenever the agent starts it.
4. **F4. Only a click adds.** "Add anyway" needs an explicit click; Escape cancels. P3-T12 checks
   it by hand. (F5 below replaced the fallback window this ruling first named.)
5. **F5. The consent dialog stays native.** A separate consent window would need an answer
   command a webview script could also call, defeating "a script in the webview cannot skip it".
   So every consent is the dialog plugin's native dialog with custom buttons and "Cancel" first,
   which makes it the default on macOS; Escape cancels; the answer is the dialog's return value
   in the core; there is no fallback window, and `capabilities/default.json` stays unchanged.

### Spec amended

The four spec passages the first rulings left out of date (the automatic first check, "Turn off
here" and the probe-dependent switch, the missing "Needs approval", and `extensions.json` in
Call 12) were settled by the coordinator and the spec now carries them, with a dated "Amendments
from P3-S1" note. The automatic first check was dropped: no check runs on its own.

## Not covered

- GitHub and git marketplaces and remote plugin sources (network): their JSON `source` values and
  `folderVersion` behaviour are unknown.
- Managed settings and managed plugins or servers: none on this machine; nothing was faked.
- A real OAuth sign-in (needs a browser and a TTY).
- The size of `--available` with the built-in directory reachable (spike S2 saw over 1 MB).
