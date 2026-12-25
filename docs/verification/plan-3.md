# Plan 3 verification (Plugins and MCP manager)

- Date: 2026-12-25
- Machine: macOS 26.7.3, Apple silicon; agent CLI 2.1.358 for the end-to-end checks; Linux checks
  in Docker; Windows compile and clippy through the x86_64-pc-windows-gnu target in Docker
- Commit range: the 0.4.2 release commit (`4651bcb131495b46d1d44e07f1e7c24023c1a82d`) through the
  0.5.0 release commit on `main`
- Spec: [2026-12-24-plugins-and-mcp.md](../specs/2026-12-24-plugins-and-mcp.md); plan:
  [plan-3-plugins-and-mcp.md](../plans/plan-3-plugins-and-mcp.md); decision:
  [ADR 0012](../adr/0012-mcp-secrets-and-consent-in-the-core.md)
- No screenshots and no browser checks in this release, by the maintainer's rule. Everything that
  needs a person at a desktop is listed under [Open: maintainer](#open-maintainer) with its steps.

## Gates

Results at the release candidate, after every lane merged.

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass at `bf8502574d0d33ebde47562ae8d2caf0ca2052ed` |
| `cargo xtask linux` (Debian bookworm container) | Pass (724 Rust tests, coverage ok) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass |
| CI (GitHub Actions) | Pass on macOS, Windows and Linux at the same commit (run 51723964546) |
| Rust tests (nextest) | 727 passed, 35 skipped; 11 end-to-end tests run separately |
| UI tests (Vitest) | 553 passed |
| Sidecar tests (Vitest) | 237 passed |
| Bundle budget: initial JavaScript, 170 KiB | 165.1 KiB; manager view 18.1 KiB of its 30 KiB |
| Bundle budget: CSS, 20 KiB | 7.7 KiB; manager view 2.2 KiB |

The manager's view is a lazy chunk, loaded only when Plugins and MCP is first opened, and the
dev-only `demo.html` with its fakes is not part of the production build, so neither counts toward
the initial JavaScript.

## Release gate

0.5.0 is tagged only after the maintainer's native consent dialog checks
([Open: maintainer, item 2](#2-the-native-store-in-clear-dialog-macos-windows-linux)) pass on
macOS, Windows and Linux. On each, Enter must never add a server, and Escape must cancel. Until
all three pass, there is no tag.

## End-to-end checks

`app/src-tauri/tests/e2e_extensions.rs` drives the installed agent CLI (2.1.358, macOS) through
`ExtensionsCore` with the real runner. Each test makes a temporary agent configuration folder, a
scratch git folder and copies of the synthetic marketplace and servers, and removes them
afterwards. A guard refuses to run when the temporary configuration resolves inside the real one.
The configuration holds no credentials, so no model runs: "connected" comes from the CLI's own
`mcp list` check. Secrets go to a file-backed test store that the debug `peroun-mcp-env` reads.
Every test runs behind a refusing logging proxy (`HTTPS_PROXY`, `HTTP_PROXY`), with `NO_PROXY`
for the local test servers.

```sh
cargo build -p peroun-secrets
cargo nextest run -p peroun --run-ignored only --test e2e_extensions
```

The release-candidate run was at `9324a6aff368516521187a7a698efc8ea6bac784`, on macOS with
agent CLI 2.1.358: 11 of 11 passed, 9.2 s in all. The commits after it on the lane change only
UI code, its tests and docs, none of which these tests reach. The times are nextest's, per test,
with the tests running in parallel.

| Test | Result | Time | What the pass shows |
| --- | --- | --- | --- |
| `lists_installs_and_uninstalls_from_a_local_marketplace` | pass | 1.9 s | the marketplace and its plugins are listed; install at user scope, after one consent, then disable, enable and uninstall: each list shows the new state |
| `stdio_server_receives_keychain_env` | pass | 1.1 s | one keychain record; `connected` and in the keychain; the server's log has the fake value, and no file in the configuration folder holds it |
| `http_server_receives_keychain_header` | pass | 1.1 s | one keychain record; `connected`; the server's log line ends with the fake bearer value from `headersHelper`, and no file holds it |
| `remove_deletes_the_entry` | pass | 1.2 s | removing each server deletes its entry from the test store and its record; neither is listed after |
| `remove_without_scope_wording` | pass | 1.0 s | the scope-less remove ends `done` and the store and records are empty |
| `remove_in_several_scopes_reports_it` | pass | 1.0 s | fails with "This server is set up in more than one scope. Open its details to choose which to remove."; both entries keep their values |
| `no_outbound_connection_from_reads` | pass | 9.2 s | none of the 7 reads tried to connect through the proxy; the local HTTP server was reached |
| `available_read_attempts_recorded` | pass | 1.9 s | exactly 2 refused attempts, the count P3-S1 recorded for 2.1.358 |
| `enable_and_disable_relisted` | pass | 1.6 s | each second list shows the new state; enabling an id that is not installed fails with "This plugin is not installed here" |
| `turn_off_for_me_disables_a_project_plugin_locally` | pass | 0.7 s | after the local disable the folder's state is off and the project row is still listed |
| `marketplace_remove_lists_every_scope` | pass | 1.6 s | one consent, listing the plugin for "you, everywhere", "everyone in this folder" and "you, in this folder"; afterwards none is installed |

Questions P3-S1 left open, answered by these runs:

- `mcp add-json --scope <s> <name> -` with the JSON on stdin works with 2.1.358; both keychain
  tests' adds ended `done` and their servers then reported connected.
- The `--available` plugin list makes exactly 2 outbound attempts with the traffic flag set, as
  recorded; the "Show available plugins" note ("This contacts the plugin directories.") stands.
- A project plugin turned off at local scope is accepted, and the folder's effective state is off.
- One plugin installed at user, project and local scope in one folder lists all three rows.

## Demo scenes

`app/ui/demo.html` has one scene per manager state. The demo's fake answers the manager's
commands and job events from synthetic data (`app/ui/src/demo/manager.ts`), and each scene's steps
open the view and click through it as a user would (`app/ui/src/demo/steps.ts`).
`app/ui/tests/demo/manager-scenes.test.tsx` renders the app for every scene, runs its steps and
finds the key element by role and name; for the two "every state" scenes it also checks each
state's text. It passed in the lane's full gate (UI 522 passed, this file included). It also checks
that the page holds no product name.

| Scene (`?state=`) | Shows | Key element in the test |
| --- | --- | --- |
| `plugins` | Installed plugins: on, off, problem, managed, update available, and one busy turning off | switch "slow-indexer", busy |
| `plugin-details` | Details of `code-review`: about 1,840 tokens every turn, five parts | region "code-review" and the cost line |
| `install-menu` | Available plugins with the install scope menu open on `release-notes`, Everywhere chosen | menu "Install release-notes" |
| `reload-banner` | The banner after a plugin was turned on | button "Reload open sessions" |
| `marketplaces` | Marketplaces from a git repository, a folder, a web address and a file | button "Update shared-list" |
| `mcp-servers` | Servers with every badge: live, connected, needs sign-in, needs approval, failed, starting, off, not checked, unknown, health command failed, from a plugin, set by the organisation | button "Sign in" and "Health command failed" |
| `mcp-details-keychain` | A web server whose header values are in the keychain | region "docs-search" and "•••• in the keychain" |
| `mcp-details-config` | A program server whose values are in the agent's config file, with a masked argument | region "files" and "•••• in the agent's config file" |
| `mcp-add-program` | The add form for a local program with one variable filled | text box "Variable name 1" |
| `mcp-add-web` | The add form for a web address with one header filled | text box "Header name 1" |
| `problem-marker` | The activity bar marker after a session reports two servers in trouble | button "Plugins and MCP, 2 problems" |

All values are made up (`fake-token-0000`, hosts under `example.test`, folders under
`/work/demo`).

## Open: maintainer

None of these has been done. Each needs a person at a real desktop. Where a check adds servers or
plugins, run the app against a scratch agent configuration so your own stays untouched:

```sh
export CLAUDE_CONFIG_DIR="$(mktemp -d)"
mkdir -p /tmp/peroun-check && git -C /tmp/peroun-check init
npm run dev   # from the repository root, in the same shell
```

On Windows, in PowerShell:

```powershell
$env:CLAUDE_CONFIG_DIR = (New-Item -ItemType Directory (Join-Path $env:TEMP (New-Guid))).FullName
$check = Join-Path $env:TEMP "peroun-check"
New-Item -ItemType Directory -Force $check | Out-Null
git -C $check init
npm run dev   # from the repository root, in the same window
```

Below, the check folder is `/tmp/peroun-check` on macOS and Linux and `$check` on Windows.

Before going on, open Plugins and MCP and check that it lists none of your own plugins or servers.

### 1. Screenshots of every demo scene

1. Stop the app if it is running from the setup above (its dev server holds port 1420), then
   `npm run --workspace app/ui dev` and open <http://localhost:1420/demo.html>.
2. For each scene in [Demo scenes](#demo-scenes), open
   `http://localhost:1420/demo.html?state=<scene>&theme=light` and `…&theme=dark`, and take each
   at a page size of 1280×800 and of 900×700: four shots per scene, 44 in all. Set the size with
   the browser's responsive design mode (in Firefox, Command-Option-M; in Chrome, the device
   toolbar of the developer tools) and take the shot from there. Wait for the scene's steps to
   finish (the key element in the table is on screen).
3. Check each shot against the spec,
   [2026-12-24-plugins-and-mcp.md](../specs/2026-12-24-plugins-and-mcp.md):

   | Scene | Check |
   | --- | --- |
   | every scene | Text and icons readable in both themes; nothing clipped or overlapping at 900×700; focus ring visible where a step left focus; no product name anywhere |
   | `plugins` | One shape per state, told apart without colour (● on, ○ off, ✕ problem, ▲ update, ■ managed); scope badges aligned; the managed row has no switch action and reads "set by your organisation"; the busy row shows its spinner and "Turning off…" |
   | `plugin-details` | Back link, title, meta line with marketplace, version and scope; context cost line; the parts list with token counts; Problems "None" |
   | `install-menu` | The menu sits under (or above, near the bottom) its button and inside the window; the two folder scopes are dimmed with "Choose a folder first"; the note about the plugin directories is next to the button |
   | `reload-banner` | The banner sits above the list, its text and button on one line at 1280, wrapping cleanly at 900 |
   | `marketplaces` | Add form, one row per source kind with its label and plugin count, row actions |
   | `mcp-servers` | Every badge's shape and text; the second line of each row (where the status came from); Sign in on the needs-sign-in row; the approval hint; owners on the plugin and organisation rows |
   | `mcp-details-keychain`, `mcp-details-config` | The warning line first; names only, each with its "••••" mark; the masked argument; the health command and folder sections; Remove server |
   | `mcp-add-program`, `mcp-add-web` | Kind radios, fields with their hints, the value fields masked, "Values are kept in the system keychain.", Save for with "Choose a folder first" |
   | `problem-marker` | The red dot on the Plugins and MCP item, clear of the icon, in both themes |

4. Write down every finding, fix them in one wave, and take the shots again.

### 2. The native "store in clear" dialog (macOS, Windows, Linux)

On each OS, with the scratch configuration above:

1. Copy the synthetic server into the check folder:
   - macOS and Linux: `cp fixtures/cli/servers/stdio-server.mjs /tmp/peroun-check/server.mjs`
   - Windows: `Copy-Item fixtures\cli\servers\stdio-server.mjs (Join-Path $check server.mjs)`
2. In the app: Plugins and MCP, MCP servers, Add server. Name `clear-check`, kind Local program,
   program `node`, arguments the copied `server.mjs` path on the first line and
   `--token=fake-token-1234` on the next. Save for: You, everywhere. Add server.
3. The core asks twice, in this order. First "Store this value in clear?", with "Cancel" and
   "Add anyway". Only after "Add anyway" comes "Add MCP server?", whose confirming button is
   "Add server". The server is added only when both are confirmed.
4. Check and record, on the first dialog:
   - "Cancel" is the first button, and the default.
   - Press Enter: write down what it does. It must never choose "Add anyway": the second dialog
     never appears and nothing is added.
   - Add the server again and press Escape: it cancels, the second dialog never appears and
     nothing is added.
   - Add it again and click "Add anyway": "Add MCP server?" appears. Click "Add server": now, and
     only now, `clear-check` is added.
   - Linux (GTK): check that "Cancel" has keyboard focus when the dialog opens and that Enter
     answers Cancel.
   - On every OS, Escape must cancel: the dialog closes and nothing is added. A dialog that only
     beeps on Escape fails this check.
   - If Enter ever adds a server, or Escape does not cancel, it blocks the release (see
     [Release gate](#release-gate)).
5. Remove `clear-check` from its row.

### 3. Keyboard only

With the pointer untouched, from the app's start:

1. Tab to the activity bar and press Enter on Plugins and MCP. The Folder picker and the tab row
   follow in Tab order.
2. In the tab row, Left and Right move between Plugins, MCP servers and Marketplaces and select
   each; Home and End go to the first and last. Tab leaves the row into the selected panel.
3. Plugins: Space turns a plugin's switch on and off; Enter on "More actions" opens the menu, Up
   and Down move, Enter chooses, Escape closes it and focus returns to the button. Open Details,
   then "Back to plugins": focus returns to that plugin's name. Show available plugins, open an
   Install menu: the arrows reach the two dimmed folder scopes too, and Enter on one does
   nothing. Tab out of the menu closes it and lands back on its button.
4. After a change, reach the reload banner and its button by Tab. Dismiss a toast with the
   keyboard; focus lands on the control that opened it, else the panel's first control.
5. MCP servers: Add server, Check now and the Automatic checks list by Tab; each row's name, menu
   and Sign in button. Remove… and its confirmation, Cancel returning focus to the row.
6. The add form: every field, the Kind and Save for radios with the arrow keys, Add variable and
   each pair's Remove, Paste JSON and back, Add server and Cancel. An error appears and is
   reachable.
7. Marketplaces: the add field and button, each row's Update and menu.
8. Write down any control that cannot be reached, any focus that is lost to the page, and any
   trap.

### 4. VoiceOver (macOS)

Turn VoiceOver on (Command-F5) and repeat the walk above, listening for:

- The switch: its name, "switch", and on or off; the new state after Space.
- The menus: "menu" with the item count when opened; each item, and dimmed items read as
  dimmed with "Choose a folder first".
- The tabs: "tab, 1 of 3, selected" and the panel's name after Tab.
- The live regions: the status line ("Turning off <name>…", "Loading…"), toasts and the reload
  banner are each read once, without moving focus. An error that also shows an inline alert in
  its panel is read twice, once for the alert and once for its toast (see Known limits). Dismiss
  is announced; "Checked just now" is read once after Check now, and not again as the time ticks;
  the problem marker's name ("Plugins and MCP, 2 problems").

### 5. The install layer and the virtual list (real app)

1. Make a synthetic local marketplace of 30 plugins. Each holds one command file and nothing
   that runs:

   ```sh
   node scripts/make-marketplace.mjs /tmp/peroun-check/market 30
   ```

   On Windows, in PowerShell: `node scripts\make-marketplace.mjs (Join-Path $check market) 30`.
2. With the scratch configuration, open Plugins and MCP, Marketplaces, and add the folder
   `/tmp/peroun-check/market` (on Windows, the folder printed by the script). `check-market`
   lists 30 plugins.
3. Plugins: Show available plugins. The `check-plugin-…` rows fill a scrolling list.
4. Open the Install menu of a row near the middle of the list as soon as the list appears, and
   leave the pointer still for a few seconds while the list measures its rows and scrolls itself.
   Expected: the menu stays open.
5. Open the menu with the keyboard (Enter on Install), so focus is in the menu, then scroll the
   list that holds the button with the wheel or trackpad. Expected: the menu closes and focus is
   back on that row's Install button. Do the same by scrolling the panel around the list, with
   the same result.
6. Nothing else closes the menu while it is open, apart from Escape, Tab, a choice, a click
   outside it and a window resize.
7. Remove `check-market` on the Marketplaces tab.

### 6. The helper on Windows

In PowerShell, with the scratch configuration and `$check` from the Windows setup above, and
the app started from that window with `npm run dev`:

1. Copy the synthetic server:
   `Copy-Item fixtures\cli\servers\stdio-server.mjs (Join-Path $check server.mjs)`. Print the
   two paths the form needs: `Join-Path $check server.mjs` and `Join-Path $check server.log`.
2. In the app: Plugins and MCP, MCP servers, Add server. Name `env-check`, kind Local program,
   program `node`, arguments the `server.mjs` path on one line. Add variable twice:
   `FAKE_SECRET` = `fake-token-1234`, and `FAKE_LOG` = the `server.log` path. Save for: You,
   everywhere. Add server, then confirm "Add MCP server?" with "Add server".
3. The helper copy exists:
   `Test-Path (Join-Path $env:LOCALAPPDATA "dev.peroun.desktop\bin\peroun-mcp-env.exe")` prints
   `True`.
4. The agent's configuration names that copy and holds no value:
   `Select-String -Path (Join-Path $env:CLAUDE_CONFIG_DIR ".claude.json") -Pattern peroun-mcp-env`
   shows the `env-check` entry, and
   `Get-ChildItem $env:CLAUDE_CONFIG_DIR -Recurse -File | Select-String fake-token-1234` prints
   nothing.
5. Check now: `env-check` reads Connected, and
   `Get-Content (Join-Path $check server.log)` has a `start` line with
   `FAKE_SECRET=fake-token-1234`, so the server started through the helper with its saved value.
6. Remove `env-check` from its row.

### 7. The keychain end-to-end tests on Linux and Windows

P3-S1 probed the `headersHelper` quoting and the helper's `run` form on macOS only. On a Linux
desktop and on Windows, with the agent CLI and Node.js installed:

```sh
cargo build -p peroun-secrets
cargo nextest run -p peroun --run-ignored only --test e2e_extensions \
  -E 'test(=stdio_server_receives_keychain_env) | test(=http_server_receives_keychain_header)'
```

On Windows, in PowerShell, the second command on one line:

```powershell
cargo build -p peroun-secrets
cargo nextest run -p peroun --run-ignored only --test e2e_extensions -E 'test(=stdio_server_receives_keychain_env) | test(=http_server_receives_keychain_header)'
```

Both must pass. Record the agent CLI version (its `--version`) next to the result.

### 8. Debug bundle on macOS

1. From the repository root:
   `cargo tauri build --debug --bundles app --config app/src-tauri/tauri.release.conf.json`.
2. `ls target/debug/bundle/macos/Peroun.app/Contents/MacOS/`: `peroun-mcp-env` sits beside the
   app binary, with `peroun-key`.
3. Stop the app if it is running. In the shell with the scratch configuration, start the bundle's
   binary directly, `target/debug/bundle/macos/Peroun.app/Contents/MacOS/peroun` (`open` drops
   the shell's environment).
4. `cp fixtures/cli/servers/stdio-server.mjs /tmp/peroun-check/server.mjs`, then add a local
   program server `env-check`: program `node`, argument `/tmp/peroun-check/server.mjs`, variables
   `FAKE_SECRET` = `fake-token-1234` and `FAKE_LOG` = `/tmp/peroun-check/server.log`, Save for
   You, everywhere. Confirm "Add MCP server?" with "Add server".
5. `grep -r fake-token-1234 "$CLAUDE_CONFIG_DIR"` finds nothing, and the server's entry in
   `$CLAUDE_CONFIG_DIR/.claude.json` names
   `~/Library/Application Support/dev.peroun.desktop/bin/peroun-mcp-env` as its command.
6. In the system terminal, in `/tmp/peroun-check` and with the same `CLAUDE_CONFIG_DIR`, run
   `claude mcp list`: `env-check` is connected, and `server.log` has a `start` line with
   `FAKE_SECRET=fake-token-1234`.
7. Remove `env-check` in the app; its keychain entry goes with it.
8. The scratch configuration has no sign-in, so an agent session cannot start in it. To see the
   server start inside an agent session as well, use a second scratch configuration that you sign
   into, never your own:
   1. Quit the app. In a new shell, `export CLAUDE_CONFIG_DIR="$(mktemp -d)"`, run `claude`, sign
      in, and quit it.
   2. From that shell, start the bundle's binary again (step 3).
   3. If `/tmp/peroun-check/market` is not there from step 5, make it:
      `node scripts/make-marketplace.mjs /tmp/peroun-check/market 30`. Add it on the Marketplaces
      tab, then on Plugins, Show available plugins and install `check-plugin-001` For you,
      everywhere, confirming "Install plugin?".
   4. Add `env-check` again as in step 4.
   5. Open `check-plugin-001`'s details and choose Configure in a terminal. In the agent session
      that opens in a Peroun terminal tab, type `/mcp`: `env-check` is connected.
   6. Remove `env-check`, uninstall `check-plugin-001`, and remove `check-market`. Quit the app,
      run `claude` in that shell, type `/logout`, then delete the second scratch folder.

### 9. Earlier manual checks still open

- [P1-T16](../tasks/P1-T16-manual-checks-on-a-real-desktop.md): the Plan 1 desktop checks.
- [P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md): the Plan 2 desktop checks,
  including the feedback pass (0.4.2).
- [P7-T04](../tasks/P7-T04-manual-windows-terminal-check.md): the Windows terminal by hand.

## Known flaky tests

No test is left flaky. These failed under load, on a slow machine or on one OS during Plan 3,
and each is fixed at its cause.

| Test | Where | Cause | Status |
| --- | --- | --- | --- |
| `list_during_long_sync_returns_within_50ms` | `app/src-tauri/tests/commands.rs` | Setup, not indexing: it reopened each session file for every appended line, 40,000 open and close cycles at about 1.4 ms each on a machine that scans every file on close (59 s of 62 s) | Fixed in `198cfebfe1d6c3ad0ce469b978c10d74772cfe08`: each file's lines are written at once (fixture-only edit of a blind file, approved), bytes and assertions unchanged; 3.1 s. Its nextest override went in `6945d7f2896fad2c995e98a48413ea30eefd68da` |
| `timeout_kills_grandchildren` | `crates/peroun-cli/tests/process_tree.rs` | The fake had not started its grandchild before the 3 s limit, under load or on the first run of a freshly built binary, so no pid file was found | Fixed in `eaa200f049e663646ae54c5362e7c6630d84711f`: limits of 3, 10 and 30 s are tried until the fake reports a pid, and the pid file is renamed into place; passes with every core busy |
| `version_ignoring_sigterm_is_killed_and_reads_as_unknown` | `sidecar/tests/claude-version.test.ts` | Two races in the fake script: killed before it wrote its pid file, or between creating and filling it, leaving an empty file read as pid 0 | Fixed in `52786de6eb2ba6358349a1eff91cf0724274f700`: the trap is set first, a finished pid file is renamed into place, and limits of 0.8, 3 and 10 s are tried; passes three times with every core busy |
| `megabytes_of_noise_do_not_panic` | `crates/peroun-cli/tests/redaction_adversarial.rs` | Not flaky but near the 120 s kill limit: the debug build ran it in about 79 s, spread over small std generics left unoptimised | Fixed in `ec1f0a5b853eea9cca1db69761cc1ed61a41266c`: `opt-level = 2` for the peroun-cli test profile only; 4.5 s, the test unchanged |
| The keychain record tests | `app/src-tauri/tests/ext_mcp_paths.rs` (Windows only) | Not flaky but failing on Windows every run: records were matched by exact folder text, and the tests stored the `\\?\` form `fs::canonicalize` gives while Peroun looks up the plain form | Fixed in `99bc126c9cdf41d3758e79ec6154895f728164b3`, with UNC folders in `7554eb2d24f625d7a72b71773e888aa9424cca6e`: one folder key for every spelling, compared on both sides; only a Windows run shows it (CI on `main` in [Gates](#gates)) |

## Known limits

- Redaction masks too much in places:
  - `Name:` in prose hides the rest of the line.
  - `monkey:` and `hotkey:` read as secret names.
  - The values of `--session-name`, `--author`, `--pwd` and `--auth-url` are masked.
  - An unclosed quote or bracket masks to the end of the line.
- Redaction misses some secrets:
  - Non-ASCII or lookalike secret names are not matched.
  - `user:pass@host` without a scheme is not masked.
  - Unpadded base64 that contains "/" is not masked.
  - JSON escaped twice, such as `\\\"password\\\":\\\"x\\\"`, is not masked.
- The list can show a spoofed target: a server line whose command is any file named
  `peroun-mcp-env`, such as `/usr/bin/sh ./x/peroun-mcp-env run mcp-<id> -- node s.mjs`, reads
  as wrapped and lists `node s.mjs`. The server's details show the real command, and a remove is
  decided by Peroun's records only.
- On Windows the helper cannot end a server's process tree when the agent ends the helper, and
  an `npx.cmd` shim exits with 127, as it does for the agent itself.
- On Windows, when a run's direct child has already exited, its grandchildren survive, the run
  reads as a timeout, and its output reader threads are not reclaimed.
- On Unix, ending a timed-out run signals its process group, which in theory could be a recycled
  group of the same number.
- On Windows, if the second rename while installing the helper fails, no helper is at its path
  until the next install succeeds, so servers that use it do not start. No value leaks.
- A script in the web view can type into any open terminal through `pty_write`, the agent's own
  terminal included, so it can run agent commands there. The core cannot stop that today; the gap
  predates Plan 3.
- The core applies a health-watch call only when its number is higher than the last it applied.
  After a reload of the web view with the system clock set back, the new page's calls are ignored
  until the clock passes the old page's last number; an ignored "off" leaves timed checks running
  while the tab is hidden.
- If sending a job's running event panics, that job's work and its final event are lost, and the
  UI waits on it forever. Sending ignores its own errors, so this needs a panic inside it.
- An error that a panel also shows as an inline alert is read twice by a screen reader, once for
  the alert and once for its toast. Frozen tests require both.
- Health commands are keyed by server name: removing a server drops the command for that name in
  every scope and folder.
- Saved values stay in the keychain for a server that leaves the list without a remove Peroun
  saw; there is no cleanup screen yet.
- After an unreadable `extensions.json`, the first write is refused once, after the file is
  backed up (three copies kept).
- `available_read_attempts_recorded` pins the attempt count of agent CLI 2.1.358; a newer CLI
  that changes it fails the test, and the record and the "Show available plugins" note are then
  revisited.
- The end-to-end harness does not move the system temporary folder, so anything the agent CLI
  writes there stays outside the test's own folder.

## Follow-ups

Every Minor finding of the three final reviews that 0.5.0 leaves open, from the fix reports'
"left" lists and the re-reviews. None touches consent, secrets, or whether a keychain value is
deleted.

| Item | Source | What is left |
| --- | --- | --- |
| A-M2 | Final review A; Rust fix report | Windows: end a run's whole tree with a Job Object, so grandchildren of an exited child do not survive |
| A-M3 | Final review A; Rust fix report | Unix: change the reap order so a timed-out run never signals a recycled process group |
| A-M4 | Final review A; Rust fix report | Windows: restore the helper when its second rename fails |
| A-R1 | Final review A, re-review 1 | Treat a list target as wrapped only when it names the helper Peroun installed |
| A-R2 | Final review A, re-review 1 | Mask secrets in JSON that is escaped twice |
| B-M4 | Final review B; Rust fix report | Work out each keychain record's folder key once, at load and insert, not under the settings lock on every lookup |
| B-M5 | Final review B; Rust fix report | Give "Show available plugins" the 300 s network timeout; a blind test pins 20 s, so the spec changes first |
| B-M7 | Final review B; Rust fix report | Match folders without case on macOS, so a case variant finds its record and its open sessions |
| B-M8 | Final review B; Rust fix report | Send a change event after a failure that still changed state, so the list is not stale |
| B-M9 | Final review B; Rust fix report | Count every lazy chunk of the manager in its budget, not only `ExtensionsView-*` |
| B-R-M1 | Final review B, re-review 1 | Send a job's failed event once when sending its running event panicked |
| C-1 | Final review C; UI fix report | Read an error once: an inline alert or a toast, not both; frozen tests hold both |
| C-2 | Final review C; UI fix report | Drop `role="status"` from the quiet toast stack and reload banner; frozen tests hold it |
| C-3 | Final review C; UI fix report | Give Refresh plugins and Refresh marketplaces a busy state |
| C-5 | Final review C; UI fix report | Name each row's Sign in button after its server; frozen tests hold the bare name |
| C-6 | Final review C; UI fix report | Colour a row from open sessions in the chosen folder only; a frozen test holds every session |
| C-7 | Final review C; UI fix report | Replace the product-name label for the `gitHub` source kind with a generic one; the owner's decision, and a frozen test holds it |
| C-8 | Final review C; UI fix report | Amend the spec or build what it still asks: search on every tab, a checked time on Plugins, no switch for managed plugins, the Homepage line |
| C-12 | Final review C; UI fix report | After Add, say how to see the new server; a frozen test holds the toast text |
| C-R1-2 | Final review C, re-review 1 | Name the folder in messages from work that ends after a folder change, and close details only for the folder a remove was for |
| C-R1-4 | Final review C, re-review 1 | Let the core accept a page's health-watch numbers after a reload with the clock set back |

Parked earlier for later plans:

- partial output after the grace period;
- U+009B control handling;
- the `taskkill` path repeated in three crates;
- the data folder's owner check;
- cleanup of leftover `.tmp` files;
- the duplicate terminal-size constant;
- the double failure report;
- a transient read error that sets a good file aside.

## Tasks

| Id | Task | Status |
| --- | --- | --- |
| P3-S1 | Agent CLI output shapes | done |
| P3-T02 | The peroun-cli crate and runner | done |
| P3-T03 | Plugin and marketplace parsing | done |
| P3-T04 | MCP parsing and redaction | done |
| P3-T05 | MCP secrets in the keychain | done |
| P3-T06 | Live MCP status and plugin reload in open sessions | done |
| P3-T07 | Host commands for plugins and marketplaces | done |
| P3-T08 | Host commands for MCP, health and sign-in | done |
| P3-T09 | Manager entry, lazy chunk and shared parts | done |
| P3-T10 | Plugins and marketplaces panels | done |
| P3-T11 | MCP servers panel | done |
| P3-T12 | Verification and 0.5.0 | done when the gates are filled |

Every feature task followed the blind-test protocol. P3-T01, the plan's umbrella entry, is done
when P3-T12 is.
