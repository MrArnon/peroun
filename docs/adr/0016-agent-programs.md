# 0016: Other agents' programs

- Status: accepted
- Date: 2026-12-27

## Context and problem

Peroun can chat with agents other than the default one through an open agent protocol: a program
the owner installed speaks JSON-RPC over its standard input and output. Such a program
is not a passive tool. It runs as the owner, with the owner's environment and keys, reads and
changes files in the folder it works in, starts shells and tools of its own and talks to its own
service. Its output is untrusted: it may be broken, flood, hang or quote a secret back.

Which programs may start, after what consent, and how their processes and output are bounded has
to hold outside the webview, which shows text an agent wrote, as the rules for language servers do
([ADR 0015](0015-language-servers.md)).

## Options considered

- **The protocol library in the sidecar.** It needs a peer dependency and follows a fast release
  train; Peroun would still have to add its own process rules around it.
- **A client in the webview, talking to programs through a generic pipe command.** The webview
  would name programs and arguments, and every agent message would reach it unchecked.
- **An own bounded client in the sidecar, one process per session, running programs the owner
  installed after consent per program path.** Chosen.

## Decision

1. **The owner's programs, never shipped.** A program is a row of the core's agent table found on
   the login shell's `PATH`, a program the owner picked in the core's own file dialog, or a custom
   agent whose whole command line the owner confirmed in a native dialog. The core resolves the
   agent id to a program and its arguments; nothing from the webview, a file or an agent becomes
   a program or an argument.
2. **Consent once per program path, in a native dialog.** The first start of a program, by a
   session, a check or a history refresh, asks the owner, showing the canonical path it records.
   Another path asks again; an update installed in place at the same path keeps the consent (a
   known limit). The webview cannot answer the dialog.
3. **How a program runs.** As an argument list with `shell: false`, in the session's folder, with
   the sidecar's environment (the login shell's, without Peroun's own session variables, profiles
   or secrets) and the loader variables moved back for it, standard input and output as pipes,
   standard error into a 262,144 B ring, `windowsHide` everywhere. Peroun declares no client
   capabilities: no file access, no terminal. Only protocol version 1 is spoken.
4. **Windows.** A path starting with `\\` or `//` is refused. `.exe` and `.com` start directly.
   `.cmd` and `.bat` run through `<system root>\System32\cmd.exe /d /s /c ""<program>" <args>"`
   with verbatim arguments, and only when the path and every argument hold none of
   `" & | < > ^ % ! ( )`, no line break and no trailing backslash. Every other extension is
   refused with a line that asks for the `.exe`. The system root is `SystemRoot` when it is a
   drive path, else `C:\Windows`.
5. **Processes.** At most 16 agent programs run at once, sessions, listings and checks together,
   through one counter in the sidecar. On Unix each program leads its own process group. A stop
   closes the program's input, then after 1 s ends the group with `SIGTERM` (on Windows the tree
   with `taskkill /T /F`), then after another 1 s with `SIGKILL`. Every start and end is reported
   to the core with the pid and start time; the core ends each recorded tree when the sidecar
   ends and at quit, and only a pid above 1 that is not its own and that no process has, or whose
   process started within 2 s of the recorded time.
6. **Bounded output.** One partial line of at most 8,388,608 B is kept; the byte that would pass
   it stops the program. A line that is not UTF-8, not a JSON object or not JSON-RPC 2.0 is
   dropped and counted; the hundredth stops the program. More than 16,777,216 B waiting in the
   program's input stops it ("The agent stopped reading"); no caller waits on the pipe. Every
   request has its own time limit. Requests from the agent that Peroun does not serve answer
   "method not found".
7. **Nothing an agent prints is logged.** Standard error and malformed lines stay in the
   connection; logs carry counts and reasons only. Every agent text that leaves the connection,
   the standard error tail and error messages included, first has each environment value of 8 or
   more characters and each token shape replaced with `…`; the tail is masked over the whole ring
   before it is cut.

## Consequences

- Another agent needs the owner to install its program; the table shows the install command.
- A program runs only after the owner consented to its path, and only with the arguments the
  core holds.
- A program that floods, stops reading, sends garbage or hangs costs one stopped session, not
  the sidecar; its children end with its group.
- A process an agent starts in a new group of its own outlives a stop on Unix (a known limit).
- A secret held in no variable and of no known shape can still show in an agent's error text.
- An agent shipped only as a script of another kind needs an `.exe` that runs it on Windows.
