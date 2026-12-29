# S13: Release 1.1 probe (P10-S1)

Run on 2026-12-29 on macOS (arm64) and in the Linux gate's container (`peroun-linux`, arm64), on
`lane/p10-s1` (the design at `lane/p10-design`). Scratch: `spike/p10/` (ignored) and
`/tmp/peroun-p10/`. Versions: git 2.54.0, the installed default agent program 2.1.358 (and its
Linux arm64 build of the same version for E12), the agent library 0.3.353, the protocol library
2.15.0, the terminal library 6.0.0 with its fit add-on 0.11.0, the framework 2.13.1 (runtime
2.14.0, webview layer 0.58.2), `rfd` 0.18.0, `trash` 5.4.2, `libc` 0.2.192, `process-wrap` 11.1.0.

## Isolation

Every agent run on macOS: `env -i` with `HOME`, `USERPROFILE`, `CLAUDE_CONFIG_DIR`, the four `XDG_*`
folders, `APPDATA`, `LOCALAPPDATA`, `TMPDIR` and `CLAUDE_CODE_TMPDIR` under
`/tmp/peroun-p10/agent/<case>`; the traffic, update, telemetry, error-report, survey and marketplace
switches on; the proxies at the closed port `127.0.0.1:9`; `ANTHROPIC_BASE_URL` the fake model
service on `127.0.0.1`; `ANTHROPIC_API_KEY` `FAKE_KEY_sample_0000`; under `sandbox-exec` denying
every outbound connection but `localhost`, the owner's `~/.claude`, `~/.claude.json`, `~/.config`,
`~/.npmrc` and `~/Library/Keychains`, and the security server's, notification and window services.
The owner's agent folder: the same 42 top-level names (the same SHA-256 of the list) before the
first run and after the last, and no `projects/` entry from the probe. Git ran with a temporary
`HOME`, `XDG_CONFIG_HOME` and `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0`,
and `GIT_ASKPASS`, `SSH_ASKPASS`, `GIT_SSH` and `GIT_SSH_COMMAND` removed. The `trash` crate ran only
in the container. Browsers ran headless only. Every server started was stopped.

**Rule 5 came after part of E12 ran.** Before Rule 5 was added, the probe ran `auth status`,
`auth logout` (signed out) and `auth login` (stopped at the address) on macOS, under the sandbox
above with an empty temporary config folder: the security server's services were denied, `open`
and the launch services were denied (no browser opened), nothing was signed in. After Rule 5 the
same commands ran only in the container; the macOS answers matched the container's line for line.

## Measurements

### M1: room in the first chunk

The gate's measure (`xtask::budget`'s encoder, `flate2` best level, copied into
`spike/p10/measure`) of the first chunk on `main` (`9310764b`; this branch's code is the same):
**172,851 B**; `gzip -9` gives 172,671 B, the design's figure. The room under 173,610 B is
**759 B**, not 939 B. The runtime chunk is 651 B and the initial CSS 10,365 B (20 KiB).

The scratch copy (`spike/p10/ui`, the same depth, so relative paths hold; its builds measure about
20 B under the real path) with P10-T02's wires as its task file gives them, measured by removing
each one:

| Part (first chunk) | Cost |
| --- | --- |
| the store's `retargetViewer` (file and folder prefix, ids, panes, closing a clean duplicate) | 183 B |
| the store's `terminalAttention`, its clearing on `activate`, the lazy listener's loader and the status bar's count | 166 B |
| `TerminalOpener` with its provider and `ChatView`'s `onSignInTerminal` and its pass through `MessageList` | 101 B |
| the retarget handler in `Workspace.tsx` (`dirty.move` first) and its two props | 48 B |
| `mcpWatch.ts` moved out of `Workspace.tsx` | 32 B |
| `releaseTerminal`, `onOpenTerminal`, the `saveAs` key | 10 B |
| `noteAuth` on every event | 9 B |
| **P10-T02 together** | **629 B** (over its 200 B) |

`api.ts` types, the wrappers in `editorApi.ts` and `agentsApi.ts`, `dirty.move`, `repoSignal.ts`
and `terminalTargets.ts` cost nothing in the first chunk (lazy chunks only). Each lane's first-chunk
prototype on top: E (park, release, the drop's terminal skip) 38 B, H (the fold reading in two rows)
40 B, I (one resize observer, the tight state, the paste text) 157 B, J (folders and ask times in the
store) 6 B, K (the target test that picks the lazy link) 114 B, L (the grouping key and the states)
51 B; all six 389 B. P10-T02 and the lanes together: 1,018 B against 759 B.

**The move:** the Markdown syntax extensions (`markdownGfm.ts`) loaded after the first paint, with
replies shown before it parsing again when it lands (a `useSyncExternalStore` over the plugin list):
the first chunk falls by **6,122 B**; P10-T02, the move and every lane together measure
**167,700 B** (about 167,720 B on the real path), **5,890 B under the cap**, well over the 1.5 KB
reserve. The moved chunk is 6,982 B. Next candidates, if ever needed: the terminal attention state
into the lazy `terminalNotify` chunk (about 110 B) and the sign-in terminal call into the lazy card
(about 100 B).

### M2: lazy chunks

On the scratch build with the wires, the lanes' parts and the planned imports (the Changes view
importing `explorer/ContextMenu`, a stub `SourceControl` loaded from `ChangesView`, a `StepStatus`
shared by both, a stub `FileActions` loaded from `ExplorerPanel`, a stub `mcpRecheck`):

| Chunk | `main` | Scratch | Budget |
| --- | --- | --- | --- |
| `ChangesView` | 3,130 | 3,406 (with `StepStatus`) | 16 KiB, holds |
| `SourceControl` | — | 321 (stub) | 8 KiB, holds |
| `StepStatus` | — | no chunk: inlined into `ChangesView` while `SourceControl` loads only from it | none |
| `FileActions` | — | 242 (stub) | 4 KiB, holds |
| `mcpRecheck` | — | not built (stub unused) | 2 KiB, holds |
| `ContextMenu` | inside `openWith` | **631, a chunk of its own** | **new: 2 KiB** |
| `openWith` | 1,598 | 1,187 | 2 KiB, holds |
| `agentsApi` | inside `AgentSettings` | **291, a chunk of its own** (the chat view's lazy call) | **new: 1 KiB** |
| `markdownGfm` | in the first chunk | **6,982** (M1's move) | **new: 8 KiB** |
| `targetLink` | — | 138 (stub) | **new: 3 KiB** (lane K's parser and link) |
| `dirty` | 877 | **1,079** (with `move`) | **1 KiB → 2 KiB** |
| `ExplorerPanel` | 6,212 | 6,355 | 8 KiB, holds |
| `AgentSettings` | 3,213 | 3,191 | 6 KiB, holds |
| `SignInCard` | 668 | 669 | 3 KiB, holds |
| `terminalAttach` | 697 | 724 | 3 KiB, holds |
| `terminalNotify` | — | 69 (stub) | 2 KiB, holds |
| `treeDrag` | 1,071 | 1,091 | 3 KiB, holds |
| `EditorView`, `TasksPanel`, `PlanCard`, `SettingsView`, `ExtensionsView` | 13,844, 3,276, 625, 3,580, 19,604 | 13,886, 3,277, 624, 3,594, 19,598 | 16, 6, 2, 5, 30 KiB, hold |

Lane H's `turnFold` and lane L's `otherFolders` make chunks too (both lazy by design); they need
budget files: 2 KiB and 3 KiB.

## Experiments

### E1: the Trash

`trash` 5.4.2 (2026-12-13, the newest at least 14 days old; MIT). Default features
`coinit_apartmentthreaded`, `jiff`, `freedesktop`, all needed (`jiff` writes the deletion date;
`portal` stays off). It adds seven crates to the lock: `trash` (MIT), `jiff`, `jiff-core`,
`jiff-static` (Unlicense OR MIT), `portable-atomic`, `portable-atomic-util` (Apache-2.0 OR MIT, only
on targets without pointer atomics), `urlencoding` (MIT); `cargo deny check licenses` with the
repository's `deny.toml`: ok.

From the source: paths are made absolute by canonicalising the **parent only**, so the last
component, a link included, is the item trashed, never its target.

- **macOS:** the default `DeleteMethod` is `Finder` (an `osascript` asking the file manager app:
  a sound, an automation prompt, and "Put Back"). `DeleteMethod::NsFileManager` is chosen through
  `TrashContextExtMacos::set_delete_method` on a `TrashContext`; it calls `trashItemAtURL`, with a
  link's URL built without a trailing slash, so the link moves. No "Put Back" (A22).
- **Windows:** `ITransferSource::RecycleItem` into the Recycle Bin, never `IFileOperation::DeleteItem`:
  an item that cannot be recycled (a network share, too large) stays where it is and the call says
  why; nothing is deleted outright. COM is initialised single-threaded on the calling thread; a
  thread already in the multithreaded apartment fails the call.
- **Linux, in the container** (a temporary `HOME`, user 1000): a file, a folder, a link to a file, a
  link to a folder and a broken link all went to `~/.local/share/Trash/files` with `.trashinfo`
  files (`Path=`, `DeletionDate=`), the links as links and their targets left in place. On a `tmpfs`
  whose top folder the user can write, the items went to its own `.Trash-1000`. On a `tmpfs` whose
  top folder the user cannot write (no Trash there): the file and the folder were copied into the
  home Trash and removed; the link was refused (`CrossesDevices`, os error 18) and stayed. The file
  managers' restore reads `.trashinfo`, so "Put Back" works on Linux.

### E2: no-replace renames

`renamex_np(RENAME_EXCL)` on APFS (case-insensitive) and `renameat2(RENAME_NOREPLACE)` in the
container (overlay, `tmpfs`, a bind mount): onto an existing file, an existing folder, or a folder
from a file, `EEXIST` (17); a new name, ok; across devices, `EXDEV` (18). A case-only rename
(`case.txt` → `Case.txt`) succeeds directly on APFS (the same file) and through a temporary name.
`linkat` without following on a link makes a link. `EINVAL` and `ENOTSUP` did not occur on these
file systems; the test seam of A17 forces them.

### E3: git's steps

All cases are in `fixtures/release-1-1/git-failures.json`. The facts that decide interfaces:

- Git **never names a failing hook**: `pre-commit`, `commit-msg` and `pre-push` print only the
  hook's own lines (in the order written, both streams) and exit 1; a refused push adds `error:
  failed to push some refs to '<remote>'`. The same through `core.hooksPath`. A hook that is not
  executable is skipped with two `hint:` lines and the commit goes on.
- `git commit -F -` takes the message from standard input, with `--amend` too; an empty one
  answers "Aborting commit due to empty commit message." (exit 1); with `-F` only white space is
  cleaned, so a line starting with `#` is kept and commits. During a merge, `-F -` replaces
  `MERGE_MSG` and the commit has two parents.
- Push with the refspec `HEAD:refs/heads/<name>`: refused as `(fetch first)` or
  `(non-fast-forward)` with `! [rejected]` and hints, exit 1; with `remote.<r>.mirror` set, "fatal:
  --mirror can't be combined with refspecs" (128), as A1 expects. `--set-upstream` sets the
  tracking branch.
- `git pull --no-rebase --ff-only` with `pull.rebase=true` and `pull.ff=false` still only
  fast-forwards; diverged: "fatal: Not possible to fast-forward, aborting." (128); no upstream:
  "There is no tracking information for the current branch." (1).
- With `GIT_TERMINAL_PROMPT=0` against a server answering 401: "fatal: could not read Username for
  '<url>': terminal prompts disabled" (128) in 52 ms.
- SSH in a new session with standard input closed and `SSH_ASKPASS_REQUIRE=never`: "Permission
  denied (publickey).", "Host key verification failed." and a passphrase asked through the terminal
  all fail at once (51–254 ms) with "fatal: Could not read from remote repository.". A fake that
  read its standard input waited on git's own pipe for 20 s: a prompt is only safe because SSH asks
  through the terminal, which a new session does not have.
- `git switch` over local changes: "error: Your local changes to the following files would be
  overwritten by checkout:", the paths, "Aborting" (1). `git switch --no-guess --end-of-options
  -dash` is accepted and reads `-dash` as a name. `check-ref-format --branch` rewrites `@{-1}` to the
  previous branch and refuses `HEAD`, `@{upstream}`, `-x`, `a..b`, a space, `.lock`.
- `git apply --cached`, `--cached -R` and `-R` of one hunk cut from `git diff`'s own text (with the
  amended prefixes) work; "\ No newline at end of file" must stay (without it the patch fails); a
  changed file fails with "error: patch failed". **From a subfolder `git apply --cached` skips the
  path and exits 0** ("Skipped patch 'f.txt'." with `-v`): it must run in the top folder (A2).
- A `pre-commit` hook that sleeps 60 s through `process-wrap`'s process group (and its session
  wrapper), stopped after 2 s: git, the hook and the hook's child all ended; no `index.lock`
  stayed. A held `index.lock` answers "fatal: Unable to create '<repo>/.git/index.lock': File
  exists." (128).
- Times: a commit with a trivial hook 19–23 ms (207 ms cold), a push to a local bare remote
  35–50 ms. `rev-list --left-right --count @{upstream}...HEAD` prints behind, then ahead.
  `GIT_NO_LAZY_FETCH=1` (2.54.0) stops a partial clone's fetch: "warning: lazy fetching disabled;
  some objects may not be available" and "fatal: could not fetch <blob> from promisor remote".

### E4: a plugin's server in the default agent

A one-plugin marketplace from `scripts/make-marketplace.mjs` whose plugin carries a stdio server
that exits 1 until a flag file exists, installed with the agent's own `plugin` commands in the
case's config folder; turns against the fake model service (`fixtures/release-1-1/mcp-frames.json`):

- The `ready` frame names the server `plugin:<plugin>:<server>` with `source: "plugin"`.
- The agent started the server twice within 30 ms at the session's start and **never again**:
  `mcpServerStatus` answered `failed` ("Connection closed") every second for 5 s, and 1.5 s after the
  server could start. `reconnectMcpServer` answered in 60 ms and the next status was `connected`.
- A second turn's `ready` frame carries the status of that moment.
- **The owner's case:** two sessions, the server failed in both, a reconnect in one: that session
  answers `connected`, the other `failed`, also 3 s later. Asking again never clears it; only a
  reconnect in that session does.
- With a made-up key, `auth status` answers `loggedIn: true`, `authMethod: "api_key"`,
  `apiKeySource: "ANTHROPIC_API_KEY"` and the temporary `configDirectory`; without one, `loggedIn:
  false`, `authMethod: "none"`. `accountInfo()` gives `apiKeySource: "ANTHROPIC_API_KEY"`,
  `tokenSource: "none"`. The program has no switch that keeps it from the system keychain;
  `CLAUDE_SECURESTORAGE_CONFIG_DIR` (or `CLAUDE_CONFIG_DIR`) changes the keychain entry's name (E12).

### E5: the protocol's account requests

`@agentclientprotocol/sdk` 2.15.0 (2026-12-11, the newest at least 14 days old), `schema/v1/
schema.json`, the **stable** schema: `auth/status` (no parameters; answers `state`, required, one of
`authenticated`, `unauthenticated`, `not_required`, `unknown` or a custom value starting with `_`,
and `accounts`, optional, each `{ label, description?, active?, name?, email?, organization? }`),
`auth/status_update` (the same fields as a notification), `logout` (no parameters, an empty answer),
the agent's `agentCapabilities.auth` `{ status?: {}, logout?: {} }` (null or absent means not
declared), the client's `clientCapabilities.auth.terminal` (boolean, default false), and a sign-in
method of `type: "terminal"` with `id`, `name`, `description?`, `args` (strings) and `env` (an object
of strings). All stable. `fixtures/release-1-1/account.json` holds them.

### E6: moving a terminal's element

In both headless engines (the test browser driver's Chromium and WebKit builds), with the terminal
library 6.0.0 and its fit add-on: a prompt and red text written, the element moved into another
parent and fitted (80 → 64 columns), then parked 10 s in a hidden holder and moved back (64 → 80):
the buffer's rows, the renderer's rows and the red cell's colour (`rgb(204, 0, 0)`) stayed; text
written after the park showed. No redraw call was needed. WebKit paints the first frame only after a
frame passes, so a test reads the screen after one.

### E7: drops over a terminal, and file links

- **Drop positions** (the webview layer's source): macOS reports the drop in the view's points
  (`draggingLocation`, the view's height minus `y`), Linux in the widget's logical units, Windows in
  client pixels (`ScreenToClient`); the runtime wraps all three in a `PhysicalPosition` without
  scaling. So the page's CSS pixels are the position as given on macOS and Linux and the position
  divided by `devicePixelRatio` on Windows. `PaneDrop.tsx` divides on every system today, which puts
  a drop on a 2× display at half its place on macOS; the element under the pointer is then found with
  `elementFromPoint` on the converted point.
- The terminal library's `paste(text)` wraps the text in `ESC[200~` … `ESC[201~` when the program
  turned bracketed paste on, and sends line ends as carriage returns.
- **Link targets** (the repository's Markdown parser and renderer): `[r](/a/b c.md)` is no link
  (the space ends it); `[r](</a/b c.md>)` gives the parsed URL `/a/b c.md` but the renderer's
  default address filter hands the element `/a/b%20c.md`; `%20` stays `%20`; `~/a/b.md`, `./a/b.md`
  and a name with `..` inside pass unchanged; **`file:///…`, `C:\…` and `C:/…` reach the element as
  an empty `href`** (the default filter drops any scheme it does not allow, and a drive letter reads
  as one); a bare `file:///…` in text is no link.

### E8: keys and menus

The menu's access keys off macOS are `&File`, `&Edit`, `&View`, `&Window` (and `&Quit`); off macOS
the webview's key handler runs every shortcut and the menu only shows them. ⌥⌘N, ⇧⌥⌘N, Alt+N and
Alt+Shift+N are free in `keyboard.ts` and the menu; the tree's type-ahead ignores keys with Alt,
Ctrl or ⌘; AltGr reports `AltGraph` and is skipped already. On macOS ⌥N is a dead key on common
layouts, so the letter is matched by `code` (`KeyN`) when Alt is held, as Save All does for `KeyS`.
F2 and ⇧⌘S / Ctrl+Shift+S are free.

### E8b: Save As's dialogs

`rfd` 0.18.0 with `gtk3` and no `xdg-portal` (the repository's features): on macOS the system's save
panel asks before replacing; on Windows the save dialog keeps its default options, which include
`FOS_OVERWRITEPROMPT` (rfd only adds options to the defaults); on Linux the toolkit's chooser is set
with `gtk_file_chooser_set_do_overwrite_confirmation(1)`. The portal backend is not compiled in.

### E10: the agent's hooks for terminal attention

The installed agent in a pseudo-terminal (temporary home and config folder, a made-up key, the fake
model service), with a `Notification` and a `Stop` hook whose script records its arguments,
`PEROUN_TERMINAL_TAB`, `PEROUN_SESSION` and the time:

- `Stop` runs at the end of every turn; `Notification` runs when a permission is asked
  (`notification_type: "permission_prompt"`, "… needs your permission") and after 60 s of waiting
  for input (`"idle_prompt"`, "… is waiting for your input"). A question from the agent was not
  reproduced (the fake model service has no step for it); it is a `Notification` by the agent's
  documentation.
- Both variables reach the hook unchanged from the agent's environment.
- Standard input is one JSON object: `session_id`, `transcript_path`, `cwd`, `hook_event_name`, the
  mode, the model and, for `Stop`, `last_assistant_message`, the reply's own text. The helper's rule
  to read nothing from it holds.
- A hook that prints nothing and exits 0 adds one `stop_hook_summary` record (`hasOutput: false`)
  to the transcript and nothing to any model request. The agent waits for `Stop` hooks before the
  turn ends (37–759 ms recorded).
- Plan 8's editor (`hook_edit_with`, then `save_with`, on a scratch user settings file): a `Stop`
  entry joins the existing `Stop` group's `hooks` list, written inline as
  `{"type":"command","command":"\"<path>\" finished"}`; a `Notification` entry, with no group yet,
  gets a new group. Removing both (`hook_remove_with`) leaves the file byte for byte as before.

### E11: where the session groups come from

Peroun's own index on this machine, read-only, counts and folder kinds only: 328 top-level
sessions in 172 groups today. 141 sessions (126 of them in groups of one) are in temporary
folders, almost all in groups of the names the owner reported; 40 sessions have a `projectCwd`
other than their `cwd`; 2 are in folders that are gone; 20 have no folder ("Other sessions").
Under A37 and A38 every temporary and gone folder goes to "Other folders", the 40 moved sessions
rejoin the group of the folder they started in (7 of today's groups split that way, and one
reported group of 2 moves whole into its project's), and one group of a reported name holds 3
sessions in real folders, which stay groups of their own. Nothing
is left that the new grouping does not explain.

### E12: the default agent's account commands

Under Rule 5, in the container with the program's Linux build of the installed version, a temporary
home, an empty `CLAUDE_CONFIG_DIR` and `BROWSER` a script that records its argument
(`fixtures/release-1-1/account/`):

- **Commands:** `claude auth login [--claudeai | --console | --sso] [--email <email>]`, `claude auth
  status [--json | --text]` (JSON by default), `claude auth logout`, and `claude setup-token`.
  There is no choice menu: the option picks the account (the subscription by default, the developer
  console, an organization's sign-in). All three run without a pty.
- **Login** prints "Opening browser to sign in…", "If the browser didn't open, visit:", the
  address, and "Paste code here if prompted > ", then waits for the browser's answer or a pasted
  code (stopped after 1.5 s here). It runs `BROWSER` with the address, so a recorder keeps the
  browser shut; the subscription and SSO choices share one host (SSO adds a `login_method` key),
  the console choice another.
- **Status** signed out: `{ loggedIn: false, authMethod: "none", apiProvider, configDirectory,
  projectsDirectory, loginExpiresAt: null, … }`, exit 1; text "Not logged in. Run claude auth login
  to authenticate.". With a key: `loggedIn: true`, `authMethod: "api_key"`, `apiKeySource`, exit 0.
  From the code, signed in through the browser it reports the account kind in `authMethod` and
  `subscriptionType`. **Logout** signed out: "Successfully logged out …", exit 0.
- **The folder.** `configDirectory` and `projectsDirectory` follow `CLAUDE_CONFIG_DIR`; sessions'
  transcripts are written under `<folder>/projects`. On Linux and Windows the credentials are
  `<folder>/.credentials.json` (the agent library's shipped code reads `CLAUDE_CONFIG_DIR ||
  ~/.claude` joined with `.credentials.json`). **On macOS the keychain entry is named per folder**
  (A68): the shipped code names the service `Claude Code<suffix>` + `-credentials` + `-<first 8 hex
  of SHA-256 of the folder>` whenever `CLAUDE_SECURESTORAGE_CONFIG_DIR` or `CLAUDE_CONFIG_DIR` is
  set (no suffix for the default folder), with the account `$USER`. This is read from the agent
  library 0.3.353's readable code, the same code family as the program (whose bundled text the
  binary does not expose as plain text); Plan 8's probe read the same rule. **Sure, not proven:
  about 85%.** Nothing was run against the keychain.
- **Not signed in.** A session through the agent library, the empty folder and the fake model
  service: the `ready` frame says `apiKeySource: "none"`, then an assistant message with
  `error: "authentication_failed"` and the text "Not logged in · Please run /login", then a result
  with `is_error: true`; the library then throws. **No model request is made** (the fake service
  logged none). The first message sent with the start is **kept** in the session's transcript and
  never answered. The text and the error code are in the macOS and Linux builds alike (the same
  bundle), so macOS and Windows report it the same way (from the shipped code).

## Rulings

Each ruling names the documents it changes; the spec lists them under "Amendments from P10-S1".

1. **M1: the room is 759 B; P10-T02 moves the Markdown syntax after the first paint.**
2. **M2: four new budget files and one raised.**
3. **E1: `trash` 5.4.2 with default features; macOS through `NsFileManager`; links as links.**
4. **E2: no change.**
5. **E3: hooks named by Peroun; pull flags confirmed; the sign-in line's trigger; apply in the top
   folder.**
6. **E4: a reconnect reaches every problem session; the e2e check reads the key's source.**
7. **E5: all stable; the account is the active one's label.**
8. **E6: the park holds; no redraw.**
9. **E7: drop positions per system; paste bracketed; link targets before the renderer's filter.**
10. **E8, E8b: the keys hold; every dialog asks.**
11. **E10: the hook entries' shape.**
12. **E11: nothing left over.**
13. **E12: A68 holds on macOS; the not-signed-in signal.**

The spec's "Amendments from P10-S1" carries each ruling as decision, why and cost if wrong.
