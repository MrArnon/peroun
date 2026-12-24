# 0012: MCP secrets live in the keychain, and the core asks before code runs

- Status: accepted
- Date: 2026-12-24

## Context and problem

An MCP server often needs a secret: an API key in its environment, or an `Authorization` header.
The agent's command-line tool keeps whatever `mcp add-json` receives in its own configuration
files, in clear text. Peroun's rule since connection profiles (ADR 0009) is that secrets live only
in the operating system keychain and never in a file Peroun writes, in argv, in a log or in IPC
from the core to the webview.

Adding a server or installing a plugin also makes code run on the user's machine, and the request
to do so arrives from the webview, which shows text from plugin directories and CLI output.

The agent offers two hooks that keep values out of its configuration. A local-program server can
start through any command with any arguments. A web server can take `headersHelper`, a command
whose standard output is one JSON object of headers; the agent runs it for `mcp list`, `mcp get`
and every session that connects the server, without a prompt. The agent never prints a
`headersHelper` value, so the entry a web server uses cannot be read back from it.

## Options considered

- **Pass values to `mcp add-json` as typed.** Simple; leaves every secret in clear text in the
  agent's configuration.
- **Keep values in a Peroun file and point the agent at it.** Moves the clear text, does not
  remove it.
- **Keep values in the keychain and hand them over through a helper program.** Chosen.

## Decision

1. **One keychain entry per server.** Values a user enters for a server are saved under the
   service `dev.peroun.desktop`, account `mcp-` and 24 lowercase hex digits, as the JSON of the
   variable and header maps. The entry functions refuse any other id, and connection profiles,
   the profile key helper included, refuse any id that starts with `mcp-` in any case, so neither
   kind of entry can read, overwrite or delete the other.
2. **The helper `peroun-mcp-env`** ships beside `peroun-key`. `run <entry> -- <program> [args…]`
   starts a local server program with the saved environment added to its own; on Unix it replaces
   itself with the program, on Windows it waits and passes the exit code on. `headers <entry>`
   prints the saved headers for `headersHelper`. Its errors are fixed phrases and never hold a
   value, an entry id or a program path. Before a server is added, the core copies the bundled
   helper to `bin/` in Peroun's data folder, a folder only the user can reach, and the agent's
   configuration names only that copy, never a path inside a mounted image, a temporary folder or
   a translocated app, which change between launches.
3. **The agent's configuration holds references only.** A server with variables is added with the
   helper as its command and `run <entry> -- <program> …` as its arguments; a web server with
   headers gets `"headersHelper": "\"<helper>\" headers <entry>"`. The JSON Peroun sends never has
   an `env` or `headers` key, and goes to the agent on stdin, never in argv.
4. **Parsers keep names only.** Output of `mcp list` and `mcp get` and live status keep
   variable and header names; values are dropped or masked before anything crosses IPC. Values in
   pasted server JSON move to the keychain, and only their names stay in the spec.
5. **Values cross IPC once, write-only.** The webview sends a value to the core when the user
   saves it. The core never sends a value back; the UI shows names and an "in the keychain" mark.
6. **The core confirms code that will run.** Installing a plugin, adding or changing a
   local-program server and setting a health command each pass a native confirmation dialog that
   the core shows before anything starts. Removing a marketplace, which makes the agent uninstall
   its plugins in every scope, is confirmed the same way, with the full list. Declining runs
   nothing. The webview cannot answer it: the answer is the dialog's return value, read in the
   core.
7. **The core confirms a secret kept in clear.** An address or argument that looks like it holds
   a secret cannot move to the keychain, because the agent writes addresses and arguments to its
   configuration as given. Before it is stored, the core shows "This looks like a secret. It will
   be stored in clear in the agent's configuration and passed on the server's command line each
   time it starts." in a native dialog with "Cancel" first and "Add anyway". Escape cancels and
   Enter never confirms, so only an explicit click adds it.
8. **Peroun records its entries.** Because the agent never shows a `headersHelper`, Peroun writes
   to `extensions.json` which entry belongs to which server: server name, scope, folder, entry id
   and the variable and header names, never a value. Entries are removed only through that
   record.

## Consequences

- Servers added through Peroun need the helper: moving the agent's configuration to a machine
  without Peroun leaves those servers unable to start or authenticate there.
- Servers that already hold plain-text values in the agent's configuration are shown with the
  values redacted. Peroun does not move them into the keychain.
- An entry missing from the record, or a record whose entry is gone from the keychain, is reported
  to the user, not guessed at.
- The keychain may ask the user to allow access the first time the helper reads an entry.
- A local-program server on Windows runs as a child of the helper, so the helper stays alive for
  the server's lifetime. If the agent kills the helper, the server is left running until it sees
  its input close; tying the two together is a follow-up.
- Updating Peroun replaces the helper copy when its content changes; a copy in use on Windows is
  moved aside first.
