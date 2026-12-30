# S15: Release 1.1.1 probe (P11-S1)

Run on 2026-12-30 on macOS 26.7 (arm64) and in the Linux gate's container (`peroun-linux`, arm64,
`--network none`), on `lane/p11-s1` (the design at `409de629`, then its fix rounds `30a13a75` and
`992b0654`, whose probe items are covered below). Scratch: `/tmp/peroun-p11/` and `spike/p11/`
(ignored; the container's mount, since its virtual machine shares only the home folder). Every
case folder was deleted after its run; the fixtures are in `fixtures/release-1-1-1/`.

## Versions

| Version | Where | How it ran |
| --- | --- | --- |
| 2.1.358 | installed (`~/.local/bin/claude`, as `find_claude` resolves it), 1.1.0's one known version, and the registry's `latest` on 2026-12-30 | macOS from its own path; Linux build fetched |
| 2.1.357, 2.1.355 | earlier builds kept beside it on this machine | macOS from their paths |
| 2.1.352 | the registry's `stable` tag | macOS and Linux builds fetched |

The installed, the known and the newest published are one version, so the two builds already on
the machine and the `stable` tag were added: four versions, all run. The builds were fetched with
`npm pack <platform package>@<version> --ignore-scripts` (a temporary `HOME` and cache under
`/tmp/peroun-p11/`, the registry named explicitly, the owner's npm settings never read), each
tarball's SHA-512 equal to the registry's `dist.integrity`, unpacked with `tar`. The platform
packages hold the program itself; nothing needed an install script. No other network than that
fetch.

## Isolation

- **macOS, every agent run:** `env -i` with `HOME`, `USERPROFILE`, `CLAUDE_CONFIG_DIR`, the four
  `XDG_*` folders, `APPDATA`, `LOCALAPPDATA`, `TMPDIR` and `CLAUDE_CODE_TMPDIR` under
  `/tmp/peroun-p11/c/<case>`; the update, traffic, telemetry, error-report, survey and marketplace
  switches on; the proxies at `127.0.0.1:9`; `BROWSER` a script that records its argument and
  exits 0; under `sandbox-exec` with a profile denying every outbound connection but loopback, the
  owner's `~/.claude`, `~/.claude.json`, `~/.config`, `~/.npmrc` and `~/Library/Keychains`, writes
  under `~/.local`, and the security server's, launch services', notification, window and
  pasteboard services. A check run in the sandbox: the owner's files unreadable, an outbound
  connection refused, the keychain unreachable ("A default keychain could not be found").
- **Linux:** the same variables, `--network none` (one check run: an outbound connect fails, no
  name lookup), the fakes started inside the same container.
- **Fakes, all on `127.0.0.1`:** a stand-in for the sign-in service reached only through the
  agent's proxy setting (a scratch certificate authority given to the agent alone through
  `NODE_EXTRA_CA_CERTS`), answering the exchange with `FAKE_ACCESS_0000`, or 400, or never; a
  stand-in credential tool on the case's `PATH` (records only its subcommand; keeps the fake item
  in the case folder, or never answers); the fake model service; two fakes for E7 and E8 (an MCP
  server that asks for a sign-in, and its sign-in server); opener shims for `open`, `xdg-open` and
  `wslview` in E8.
- **Evidence check** of the owner's agent folder, names only: 47 top-level names, the same SHA-256
  of the list (`5fec17bd…`) before the first run and after the last; `projects/` 29 entries, the
  same SHA-256, none from the probe. The top-level agent file (A11, added after the first runs):
  253,528 B at 15:52:57, 253,598 B at 16:14:21; the owner's own sessions write it (this one
  included); every probe run was denied it by the sandbox.
- **Deviations, each recorded:** (1) one `claude --version` ran in the owner's environment before
  the first check (a version print). (2) The shell did not split a loop's arguments, so in each
  macOS version `"auth --help"` and six like it ran as one prompt in print mode: each waited 3 s
  for input and answered "Not logged in · Please run /login" with no request (sandboxed, temporary
  folders). (3) One run had `/dev/zero` as input, ignored SIGTERM and was stopped with SIGKILL.
  (4) One control `security find-generic-password` for a name that does not exist ran outside the
  sandbox; it read nothing. (5) Rule 3 names E8's fake token as its one exception (A11, which
  arrived after these runs): E3's and E4's fake sign-ins also kept `FAKE_ACCESS_0000` in the
  stand-in credential tool's item file inside their case folders on macOS, which were deleted.
  (6) E9's headless WebKit answered a clipboard write with success; if that reached the system
  pasteboard, the owner's clipboard held `FAKE_CODE_0000#FAKE_STATE_0000` (not checked, so as not
  to read it).

## Measurements

### M1: room in the first chunk

The gate's encoder (`xtask::budget::measure`, linked from `xtask` by a scratch program) on
`5eec7046` (this branch's code): **169,600 B**, as the 1.1.0 record. Under A25 the reserve is
173,610 − 169,600 − 400 = **3,610 B** (floor 3,000 B). A scratch copy (`git archive` of the same
commit, same depth) builds to the same bytes.

| Part (prototype) | First chunk | Notes |
| --- | --- | --- |
| P11-T02: the four limits, `MenuChoice.kind`, the stubs | −13 B | the constants are tree-shaken; the checkbox kind is in `ContextMenu` (+18 B there); the change is the lazy chunks' new names |
| Lane E, direct: its own stored-list module, a key handler per button, the lazy menu | +410 B | the read 185 B, the wires 225 B: over its 300 B |
| Lane E with two trims | **+284 B** | the read through `groupPrefs.ts`' `useGroupList` (the same parse, cache and `storage` event; `ACTIVITY_VIEWS_MAX` checked on its list) and one key handler on the bar, reading the focused button from the event |
| Every lane's prototype together | 169,912 B (+312 B) | about 40 B of it the lazy chunks' new names in the first chunk's map; 3,698 B under the cap |

### M2: lazy chunks

| Chunk | `5eec7046` | Prototype | Budget |
| --- | --- | --- | --- |
| `AccountSignIn` | 2,325 | 2,704 | 4 KiB, kept |
| `SignInGuide` (new) | — | 1,480 (code field, both texts, the poll) | 3 KiB, kept |
| `ProfileForm` | 2,380 | 2,436 | 4 KiB, kept |
| `ContextMenu` | 715 | 732 | 2 KiB, kept |
| `activityMenu` (new) | — | 510 | 2 KiB, kept |
| `otherFolders` | 1,001 | 1,223 | 3 KiB, kept |
| `mcpRecheck` | 1,461 | 1,599 | 2 KiB, kept (449 B left) |
| `ExtensionsView` | 19,762 | 19,930 | 30 KiB, kept |
| `SettingsView` | 4,177 | 4,376 | 5 KiB, kept (744 B left) |
| `accountApi` | 370 | 407 | 1 KiB, kept |

## Experiments

### E5: the help, across versions

`auth --help`, `auth login --help`, `auth status --help`, `auth logout --help`, `mcp --help`,
`mcp login --help` and `mcp logout --help`: exit 0 and **the same text in all four versions**, on
macOS and Linux (`fixtures/release-1-1-1/account/help-*.txt`, `mcp/help.txt`). `auth --help`'s
first line is `Usage: claude auth [options] [command]`, its `Commands:` list `login [options]`,
`logout [options]`, `status [options]`; `auth login --help` lists `--claudeai`, `--console`,
`--email <email>`, `--sso`; `auth status --help` lists `--json` ("(default)") and `--text`. A
program without `auth` (a stand-in: the agent given an unknown command) prints its top-level help,
first line `Usage: claude [options] [command] [prompt]`, exit 0; a word given as one argument with
input open is read as a prompt and waits 3 s for input. The interactive agent has `/login` (its
shipped text names "run /login" for the sign-in).

**Durations (A17, A46).** macOS: the first run of a freshly unpacked build, `auth --help` 1,878 ms,
and `--version` of the first fetched build 4,082 ms; every later run 32 to 36 ms (2.1.358 and
2.1.352); 2.1.357 and 2.1.355, unused for days, 119 and 120 ms. Linux: 188 ms first, 72 to 86 ms
after. 1.1.0's `VERSION_MS` is 5,000 ms.

### E1: the login's two addresses

`auth login` and each choice option, pipes, every version (`account/login-pipes.txt`):
"Opening browser to sign in…", then "If the browser didn't open, visit:", **the printed address**,
and "Paste code here if prompted > " (no line end), all within 46 to 65 ms (199 to 236 ms on a
version's first run), then `BROWSER` is called 40 to 45 ms later with **the automatic address**.
The two differ:

- printed: `https://<service>/oauth/authorize?z-<challenge>` (subscription and SSO; `T-<challenge>`
  on the console's host): the challenge only, no state, no client, no redirect;
- automatic (`BROWSER` only): another host's `…/oauth/authorize?code=true&client_id=…&
  response_type=code&redirect_uri=http://localhost:<port>/callback&scope=…&code_challenge=<the
  same challenge>&code_challenge_method=S256&state=<43 characters>`, SSO adding
  `login_method=sso`; a new port and state per login; the listener binds `127.0.0.1` only.

With `BROWSER` exiting 1, unset, or the system opener denied, the agent prints the same lines and
nothing else, and waits. It never prints the automatic address. Linux: the same.

### E2: the paste prompt in pipes and in a pty

In a pty (`TERM=xterm-256color`, 120×40) the same words; the address is wrapped in an OSC 8 link and
colour codes; no screen of its own (`account/login-pty.txt`). The prompt is `Paste code here if
prompted >` with one space after it, in all four versions, both modes, both systems. A key is echoed
and the login waits; an empty line reprints the prompt in a pty, and in pipes prints "That doesn't
look like the full code. Copy all of it, including the # in the middle." and waits; Ctrl+C in a pty
exits 130; SIGINT in pipes exits **0**; closing its input changes nothing (it waits for the
browser).

### E3: the stuck sign-in

All with outbound connections denied; the hand-back is `GET http://localhost:<port>/callback?
code=FAKE_CODE_0000&state=<the automatic address's state>` (`account/handback.json`).

- **H1.** No service: the listener answers 200 "Sign-in was canceled or failed. You can close this
  window." 8 ms after the request, once the exchange failed; the agent prints "Couldn't log in:
  connect ECONNREFUSED …" and exits 1. With the stand-in service: **302 to the service's success
  page 18 to 22 ms after the request, after the exchange and the profile read and before the
  credentials are saved.** Saved by the stand-in tool: "Login successful." and exit 0, 130 to
  172 ms after the request. The store unreachable (the sandbox), or a stand-in tool that never
  answers (given up after two 2-s attempts): "Couldn't log in: Couldn't save your login. If your
  Mac's keychain is locked, unlock it and log in again." and exit 1, **4.2 s after the browser
  heard success**. An exchange that hangs: the browser waits too, 30 s, then the failure page and
  "Couldn't log in: timeout of 30000ms exceeded". A 400 from the service: the failure page and
  "Couldn't log in: Request failed with status code 400". So the browser hears success only once
  this login has its tokens; what can still fail is the save, and it says so and exits.
- **H2.** In a pty with a sign-in tab's environment (H4's), the agent takes the hand-back while
  its prompt waits, with no key. Not the cause.
- **H3.** A login stopped after its address, then a new one: a hand-back to the stopped login's
  port is refused (the browser shows its own error, never success); the first login's state at the
  new port gets 400 "Invalid state parameter" and the new login exits 1 ("Couldn't log in: Invalid
  state parameter"). **Two terminal-style logins waiting at once (A26)**, one folder: each called
  `BROWSER` with its own port; a hand-back to the newest page ended the second ("Login successful.",
  exit 0) **while the first still waited at its prompt**, and a later hand-back to the first ended
  it too. Two logins at once in one folder raise no lock.
- **H4.** The environment of a 1.1.0 sign-in tab (`TERM`, `COLORTERM`, `PEROUN_TERMINAL_TAB`; for
  an account connection the 52 names `account_removed()` blanks set to empty and both folder
  variables set): no difference from E1.
- **A pasted code** (`account/code-refused.txt`). `FAKE_CODE_0000#FAKE_STATE_0000` and a line end:
  in a pty the code is echoed, then "Finishing sign-in…" (a finished line); in pipes nothing. Then
  the exchange: refused by the stand-in service, "Couldn't log in: That code wasn't accepted. It
  may be incomplete, expired, already used, or from an earlier sign-in attempt. Sign in again to
  get a new code." and exit 1; it never prompts again. Without `#`: "That doesn't look like the
  full code…" and the login waits. The pasted state is sent to the exchange as it is; the agent
  does not compare it with its own. The shipped text adds three hints for a pasted verification
  code, a local address and a web address, and "Input ended before a code was pasted…".
- **The status beside a waiting login** (A13; `account/status-beside-login.json`): six
  `auth status --json` runs 5 s apart, 66 to 84 ms each, no file changed, the login unharmed and
  signed in by the hand-back after them; the status then read `loggedIn: true`.
- **What the sandbox hides.** A save that waits on a real system prompt (an unlock or an access
  question) could not run here: not reproduced; P2-T16 gains a row.
- **The installed version.** On this machine the installed program is 2.1.358, 1.1.0's known
  version, so 1.1.0 reads it as known when `--version` answers within 5 s; the first run after an
  update can take about 4 s here (E5), and any other version reads "Unknown" with no status asked.

### E4: the status's fields

On all four versions, macOS and Linux (`account/status-*.json`): JSON by default. Signed out: exit
1, `loggedIn: false`, `authMethod: "none"`, `apiProvider`, `analyticsDisabled`,
`projectsDirectory`, `configDirectory`, `loginExpiresAt: null`, `consoleProfileSignInOffered`; text
"Not logged in. Run claude auth login to authenticate.". A made-up key: exit 0, `loggedIn: true`,
`authMethod: "api_key"`, `apiKeySource: "ANTHROPIC_API_KEY"`. An unreadable folder: exit 1 and
`loggedIn: false` after 2.7 s. After a fake sign-in whose profile named the plan: exit 0,
`authMethod: "claude.ai"` and `subscriptionType` `pro`, `max`, `team` or `enterprise`, with `email`,
`orgName`, `orgId`, `planTier`, `apiKeySource`, `storedClaudeAiLogin`,
`storedLoginOrganizationUuid`. The console choice's value was not seen (the stand-in's token read
as a subscription's). **Writes:** the first status in a folder writes `.claude.json` and one
`backups/.claude.json.backup.<ms>`; later runs change no file.

### E6: an account connection's status in an empty folder

`auth status` in an empty folder: 63 to 68 ms (196 ms on a version's first run), asks nothing,
writes `.claude.json` and one backup. `auth login` writes the same two names before its prompt;
after the fake hand-back on macOS the folder holds nothing more (the credentials go to the system
store); on Linux the agent keeps credentials in the folder's `.credentials.json` (E8 saw it for a
server's token). A folder's names cannot tell a signed-in folder from one a status or a cancelled
login touched.

### E7: an MCP server's sign-in

A case folder with an HTTP server on the fakes, a stdio server, and a local marketplace's plugin
carrying an HTTP server (`mcp/login-*.txt`). `mcp login [options] <name>` exists in all four
versions, with `--no-browser`. In pipes it refuses: "Couldn't complete authentication for
"<name>": this isn't an interactive terminal…", exit 1. In a pty, for the HTTP server: "Starting
authentication for "<name>"…", "If the browser didn't open, visit:", the address, "Waiting for
authorization… (^C to cancel)", "Or paste the redirect URL here: ", and `BROWSER` gets the address
(`--no-browser`: "Visit this URL to authorize:" and no `BROWSER`). The stdio server: ""<name>"
doesn't support OAuth login — it's only available for HTTP and SSE servers.", exit 1. The plugin's
server, as `plugin:sample-plugin:remote`, `sample-plugin:remote` or `remote`: "No MCP server named
"…". Configured servers: …", exit 1 (the plugin enabled; `mcp get` says the same). `Name::parse`
takes all three forms.

### E8: a reconnect after a sign-in elsewhere

In the container (`mcp/reconnect.json`), within the time box: a session through the agent library
0.3.353 against the fake model service lists the HTTP server `needs-auth`; a reconnect then
answers "Server status: needs-auth" in 16 to 26 ms. A second agent process signs in with
`mcp login` in a pty against the two fakes (the browser's part done by an HTTP client following
the fake's redirect): "Authenticated with "<name>". Its tools are now available", exit 0, the
fake token in `.credentials.json` of that case folder. The first session's status stays
`needs-auth`, also 5 s later; **after a reconnect it is `connected`** (26 to 32 ms). Recording
shims for `open`, `xdg-open` and `wslview` first on `PATH` and the `BROWSER` recorder saw **no
call** from the session's reconnects (the one `BROWSER` call was the second process's own
sign-in). On macOS under the sandbox: the same `needs-auth` answers (4.2 s each, the system store
denied), no `BROWSER` call; the system log held no sandbox reports for these runs, so the
launch-services side shows nothing either way; the second process's sign-in did not finish there
(its token store is the system store, denied). The shipped text names `open` and `xdg-open` only in
a list of commands the agent knows and in a hint for links, not on a reconnect path.

### E9: the clipboard

Headless Chromium and WebKit of the driver 1.1.0's round used (`/tmp/peroun-p10-pw`, its browsers
already in the driver's cache), on the built UI served from `127.0.0.1` (a secure context):
Chromium with the permission granted reads the clipboard; without it, `NotAllowedError` for read
and write. WebKit refuses every read with `NotAllowedError` (no permission to grant), after a write
it accepted. P2-T16 gains the real-desktop rows.

## Rulings

The spec carries each as P1 to P15 under "Amendments from P11-S1", with what it changes; the plan
and the task files name them.

1. **P1, E5: the help words; four versions, one text.**
2. **P2, E5: `ACCOUNT_HELP_MS` 21,000 ms.**
3. **P3, E2: the paste-prompt pattern.**
4. **P4, E2/E3: the hidden run stays in pipes.**
5. **P5, E3: item 3 is two logins at once; one sign-in per connection, ended by the status.**
6. **P6, E3: the code's shape; no binding to the printed address (A33 and A41 replaced).**
7. **P7, E3: the signs after a code and after a hand-back.**
8. **P8, E1: no no-browser words (A35's default stands).**
9. **P9, E4: the status's fields and kinds; the poll kept.**
10. **P10, E6: the empty-folder rule holds; names cannot tell more.**
11. **P11, E7: `mcp login` in a tab for configured servers, the agent for a plugin's.**
12. **P12, E8: reconnects open nothing; automatic reconnects on (A39's default replaced).**
13. **P13, E9: the clipboard's two answers.**
14. **P14, M1/M2: lane E's two trims; every budget kept.**
15. **P15: the versions probed.**
