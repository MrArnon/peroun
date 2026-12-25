---
id: P3-T11
title: "MCP servers panel"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T09]
test_commit: c15480639271f848601aa2c2ff9bc84348eca8c2
feat_commit: 4800f09a5a727ac00578dbf03bf582a45038c8ed
---

# P3-T11: MCP servers panel

The MCP servers tab: a list with health badges that merges the last check with live status from open
sessions, details with redacted values, a per-folder off switch and per-session reconnect, the short
add form and pasted JSON, remove, sign-in in a terminal, automatic checks and the user's health
command.

**Files:** `app/ui/src/extensions/mcp/**` (from the placeholder `McpPanel.tsx` on) and its CSS file
there; Tests: `app/ui/tests/extensions/mcp/*.test.tsx`. Tests mock `app/ui/src/extensions/api.ts`
and `app/ui/src/api.ts` (`agentList`).

## Interfaces

`McpPanel(props: PanelProps & { onLiveStatus: (sessionKey: string, servers: McpLive[]) => void })`
as P3-T09 defines, using its parts and API wrappers. No new exports for other lanes.

## Behaviour

### Checks and watching

- A check never runs on its own. Only "Check now" runs `extMcpList(folder)` and then, when health
  commands exist, `extHealthRun(folder)`; becoming visible, a `folder` change and `ext-changed`
  run no check. Timed checks come only from the interval the user turns on (P3-T08).
- Live status starts nothing, so it is asked when the panel becomes `visible`, when `folder`
  changes, on `ext-changed` with `mcp` and on "Check now": `agentMcpStatus(key)` for every session
  from `agentList()` that is not closed; each answer is passed to `onLiveStatus`.
- Beside "Check now" the notice "Checking starts every configured local server" is always shown.
  Until a check of the chosen folder has finished in this app run, the list area says "Not checked
  yet. Check now lists this folder's servers." (the result of an earlier check of that folder in
  this app run is kept in memory and shown).
- While `visible` is true: `extHealthWatch(true, folder)` (again on a folder change); when it turns
  false or the panel unmounts: `extHealthWatch(false, null)`.
- The header: "Check now", and a select "Automatic checks" with Off, Every 5 minutes, Every 15
  minutes, Every hour (0, 5, 15, 60) loaded from `extHealthSettings()` and saved with
  `extHealthSetInterval`; Off is the default. The select is described by "Turning this on lets
  Peroun check on its own, at this interval, while this tab is open." The status line:
  "Checking…", or "Checked just now", "Checked 1 min ago", "Checked N min ago", "Checked N h ago"
  from `checkedAtMs`.

### Rows

`<ul aria-label="MCP servers">`, one row per server:

- **Badge**, first source that has one: the worst live status across open sessions (failed, then
  needs-auth, then pending, then connected, then disabled, then unknown), else the last check,
  else an unhealthy health command result (`problem` "Health command failed").
- Status texts and shapes: Connected (`ok`), Failed (`problem`), Needs sign-in (`attention`),
  Needs approval (`attention`), Starting (`busy`), Off (`off`), Not checked (`unknown`), Unknown
  (`unknown`). The text is always visible. Needs approval is the check's `needsApproval`: a
  server the folder shares that waits for the user's approval; it is never shown as Starting.
- The name as a button that opens details; the transport (program, http, sse) and the redacted
  target; a scope badge when known (You, Project, Local, Plugin, Managed).
- A second line: the status text, then "in N open sessions" for live status, else the check time;
  for Failed the cleaned detail ("Failed: could not start"); for Not checked "Not checked: this
  folder is not trusted yet. Open a session in it and trust the folder."; for Needs approval
  "Approve it in a terminal session in this folder."
- Needs sign-in rows have a "Sign in" button.
- `ActionsMenu` "More actions for <name>": Details, Sign in, Remove…. Read-only rows (plugin and
  managed servers) have Details only and say "from plugin <x>" or "set by your organisation".
- No on/off switch on the row (spec, question 6); the per-folder control is in Details.

### Details

`DetailsFrame` titled with the name, Back "Back to MCP servers" (focus returns to the row):

- Opening details first shows "Details check this server: a local server is started, a remote
  one is contacted." at the top of the frame, then calls `extMcpGet(name, folder)`, because the
  agent CLI's `mcp get` checks the server it reads.
- from `extMcpGet(name, folder)`: "<transport> · <redacted URL, or program and arguments>"; the
  scope phrase ("yours, every folder", "everyone in this folder", "yours, in this folder", "from a
  plugin", "set by your organisation"); the status with "Sign in in a terminal" when it needs it;
- **Environment** (programs) and **Headers** (web addresses): one line per name, followed by
  "•••• in the keychain" when `inKeychain` is true, else "•••• in the agent's config file". No
  value is ever shown or requested;
- **Health command**: the saved program and arguments, the last result ("healthy" or "failed",
  its line, its time), and buttons "Change program…" (`extHealthPick`), "Arguments…" (a textarea,
  one per line, saved with `extHealthSetArgs`) and Remove (`extHealthRemove`); with none, "Add a
  health command…" (`extHealthPick`). A hint: "Do not put secrets in the arguments."
- **This folder**: "Turn off in this folder", or "Turn on in this folder" when the server is Off in
  the chosen folder. It calls `agentMcpToggle(key, name, enabled)` with the first key that
  `extSessionsInFolder(folder)` returns (the core compares canonical paths, P3-T08; the panel asks
  it when details open, when `folder` changes, and on every agent `ready` or `closed` event, so
  the button's state is known before any click), then asks that
  session's status again (no check runs). The server counts as Off from that session's live status
  or the last check. The change is persistent: it holds for that folder in every later session and
  terminal until it is turned back. With no open session in the chosen folder the button is disabled
  and described by "Open a session in this folder to turn it off" (or "… to turn it on"); with
  `folder` `null` ("Everywhere") it is disabled and described by "Choose a folder first". No session
  is started for it.
- **Open sessions**: each open session whose live rows include this server: its folder name, the
  status text and "Reconnect" (`agentMcpReconnect`), then that session's status is asked again.
- "Remove server…" (not on read-only servers): a dialog "Remove <name>? Sessions started after
  this will not have it." with Remove and Cancel; Remove runs `extMcpRemove(name, scope, folder,
  inKeychain)` with the scope and `inKeychain` from details (user, project or local).

### Add

"Add server" opens a `DetailsFrame` "Add an MCP server" (Back "Back to MCP servers"):

- **Name** (required); **Kind**, a radio group: "Local program", "Web address (HTTP)", "Web
  address (SSE)".
- Local program: **Program**, **Arguments** (a textarea, one per line; `\r` removed; trailing empty
  lines dropped), **Environment** rows of Name and Value with "Add variable" and a remove button per
  row.
- Web address: **URL**, **Headers** rows of Name and Value with "Add header".
- Every Value field is `type="password"` with `autocomplete="off"`, never prefilled, with no
  "show" toggle. Hint: "Values are kept in the system keychain."
- **Save for**, a radio group: "You, everywhere" (user), "Everyone in this folder" (project), "You,
  in this folder" (local); the last two are disabled when `folder` is `null`, described by
  "Choose a folder first".
- "Paste JSON" switches to one textarea "Server JSON" (kind `json`); "Use the form" switches back.
- "Add server" sends `extMcpAdd({ name, scope, folder, server })`. Every Value field and the JSON
  textarea are emptied as soon as the request is sent, whatever the outcome. An `invalidInput`
  error shows above the button (`role="alert"`) and keeps the other fields; `declined` shows the
  toast "Cancelled"; success returns to the list with the toast "Added <name>".

### Sign-in

"Sign in" and "Sign in in a terminal" call `extMcpLogin(name, folder, 100, 30)`, then
`onOpenTerminal(ptyId, "Sign in: <name>")`; a returned hint is shown as an info toast.

### Rendering

All text from results is rendered as React text: no `dangerouslySetInnerHTML`, no Markdown, no
links.

## Tests

- `rows_show_status_text_and_scope`: one server per status → its visible text, a distinct shape,
  the transport and target, and the scope badge when known.
- `live_status_merges_with_check`: the check says connected, one open session says failed → the
  row says Failed and "in 1 open session"; with no live rows it says Connected and the check time.
- `plugin_and_managed_servers_read_only`: their menus hold Details only; no Remove anywhere.
- `check_now_runs_check`: the button runs `extMcpList(folder)`, `extHealthRun` when commands
  exist, and `agentMcpStatus` for each open session; `onLiveStatus` receives each answer.
- `interval_setting_persists_and_watches`: the select shows the saved interval and saves a new
  one; becoming visible calls `extHealthWatch(true, folder)`, hiding calls it with `false`.
- `details_warn_before_check`: opening details renders "Details check this server: a local
  server is started, a remote one is contacted." before `extMcpGet` is called, and keeps it shown
  while the call is pending and after it resolves.
- `details_never_show_values`: details with `inKeychain` true and environment names → each
  name with "•••• in the keychain"; without it "•••• in the agent's config file"; the DOM holds no
  value from the mocked results (which carry none) and no input for a value.
- `per_session_reconnect`: Reconnect sends the session key and the name, then asks that session's
  status again.
- `turn_off_in_this_folder`: with `extSessionsInFolder` mocked to return `["k1"]` for the chosen
  folder, "Turn off in this folder" sends `k1`, the name and `false`, then asks its status again and
  runs no check; a server the check reports Off offers "Turn on in this folder" and sends `true`;
  with the mock returning `[]` the button is disabled with "Open a session in this folder to turn it
  off", and with `folder` `null` with "Choose a folder first"; nothing is sent. Opening details, a
  folder change and an agent `closed` event each call `extSessionsInFolder` again.
- `needs_approval_row_explained`: a `needsApproval` server shows "Needs approval", an attention
  shape and "Approve it in a terminal session in this folder."
- `no_check_until_asked`: becoming visible, a `folder` change and an `ext-changed` with `mcp`
  call `agentMcpStatus` but never `extMcpList` or `extHealthRun`; the notice "Checking starts
  every configured local server" and "Not checked yet. Check now lists this folder's servers."
  are shown; after "Check now" the rows appear.
- `add_form_stdio_args_one_per_line`: "-y\r\nexample-server\n\n" → `args: ["-y",
  "example-server"]`; environment rows go in `env` as name and value pairs.
- `add_form_http_headers`: the http kind sends `url` and `headers`; the SSE kind sends `kind: "sse"`.
- `secret_fields_are_password_inputs`: every Value input is `type="password"` and
  `autocomplete="off"`, and is empty after a submit that fails and after one that succeeds.
- `paste_json_mode`: the JSON textarea sends `kind: "json"` and is emptied after the submit.
- `sign_in_opens_terminal`: the row's Sign in opens a terminal titled "Sign in: <name>" and shows
  a returned hint.
- `health_command_pick_and_remove`: "Add a health command…" calls `extHealthPick(name)` and shows
  the saved command; Remove calls `extHealthRemove(name)`.
- `untrusted_folder_explained`: a Not checked row shows the trust explanation.
- `text_rendered_inert`: a server detail `<img src=x onerror=alert(1)>` renders as text and adds
  no element.

## Rulings

- No product name in any label.
- The panel never calls `invoke` directly; only the wrappers in `extensions/api.ts`.
- Values live only in the form's own state between typing and sending.

## Steps

- [ ] Tests written blind and failing.
- [ ] Panel, details, add form, sign-in, health settings.
- [ ] Screens checked in light and dark in the demo (P3-T12 captures them).
- [ ] `cargo xtask check` passes.
