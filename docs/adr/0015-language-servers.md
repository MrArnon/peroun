# 0015: Language servers are the owner's programs, run by a bounded client in the core

- Status: accepted
- Date: 2026-12-26

## Context and problem

The editor offers diagnostics, hover, go to definition and completion. Those come from language
servers: separate programs that read a project and answer over standard input and output. A
server is not a passive reader. To understand a project it may run its build scripts, load its
interpreter and the packages in its environment, or start plugins the project names. Starting
one on a folder runs code from that folder.

The webview asks for these features, and the webview shows text an agent wrote. The rule for
which servers run, on which folders, and what their answers may reach has to hold in the Rust
core, as the file rules do ([ADR 0013](0013-viewer-file-access.md)).

## Options considered

- **Ship servers with Peroun.** Every language would add tens of megabytes, a release train per
  server and licences to check; the owner's own toolchain would still differ from the shipped one.
- **A protocol client in the webview, talking to servers through a generic pipe command.** The
  webview would name programs and arguments, and every server message would reach it unchecked.
- **A bounded client in the core, running programs the owner already installed, after consent per
  folder.** Chosen.

## Decision

1. **The owner's programs, never shipped.** A server is the first program of its language's row
   in the core's table found on the login shell's `PATH` (relative entries skipped), or a program
   the owner picked in the core's own file dialog and the core checked is an executable file. The
   arguments are the row's only. Nothing from a file, the webview or a server becomes a program or
   an argument; the webview never passes a program path.
2. **Consent per folder.** A server starts only for a file inside a known folder that the owner
   turned language features on for: the innermost known folder holding the file, canonical,
   checked again when it is turned on. Until then the answer is `consent` and nothing starts. The
   choice is kept in `editor.json` in the app's config folder (at most 1,000 folders, written
   atomically, read only up to 1 MiB); turning a folder off stops its servers.
3. **Which files.** A document is named by an opaque 128-bit id the core made from an id the
   viewer's access rule granted. A file the dialog picked outside every known folder, a chat link
   outside them and a file a server named never start a server. Document and root URIs are built
   from canonical paths.
4. **A bounded client.** One server per language group and project root; at most 8 at once (past
   that the least recently used one without documents stops); 5 idle minutes stop a server; a
   server that ends by itself starts again at most 3 times in 5 minutes. One writer thread per
   server with a 32 MiB queue; the hub holds no lock across a server call; requests time out by
   their own clocks; messages and every list and string in them are capped as the client's types
   define. On quit every server gets `shutdown` at once, then `exit` and the kill, so all stop
   within 3 s.
5. **Read-only grants for files a server names.** A definition target is kept only when it is a
   `file:` URI of a regular text file of at most 10 MiB. One outside every known folder is granted
   for reading only, with the file itself as its root, in a list of its own; it can be viewed but
   never saved, and a relative open from it reaches nothing.
6. **What the client refuses.** `workspace/applyEdit` answers `applied: false`; commands a server
   names are never run; requests a server makes beyond configuration, registration and progress
   answer "method not found". No server message reaches the webview; it receives only the
   editor's own answer types.
7. **Consent comes through the webview.** Turning a folder on is an action in the webview, like
   every other. It adds nothing the terminal tab does not already give the webview, which can run
   any program in a known folder.

## Consequences

- Language features need the owner to install a server; the settings show the install command.
- A folder's own tools run only after the owner turned the folder on, and only through programs
  the owner installed or picked.
- A server that stops reading, floods its output or hangs costs one stopped server, not the app.
- A wrong or hostile answer can only point at files the viewer then shows read-only.
- Consent does not protect against a webview that is already compromised; the terminal tab has
  the same reach.
