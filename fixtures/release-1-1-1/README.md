# Release 1.1.1 fixtures

Synthetic files for Plan 11's tests, made by `make-fixtures.mjs` from literals (`node
fixtures/release-1-1-1/make-fixtures.mjs` writes every file again). The literals are P11-S1's records
(`docs/spikes/s15-release-1-1-1-probe.md`, E1 to E8), run in temporary homes under the macOS sandbox
of the probe's Rule 2 and in the Linux container with no network, against local fakes only. Every
address is `https://example.invalid/…`, every state `FAKE_STATE_0000`, code `FAKE_CODE_0000`,
challenge `FAKE_CHALLENGE_0000`, client `FAKE_CLIENT_0000`, port `1`, folder `/work/…`, time
`2027-01-01T00:00:00.000Z`; the service's own name in help text reads `<service>`. Values the core
matches (`authMethod`, `subscriptionType`, the agent's own lines) are kept as the agent wrote them.
Nothing here comes from a real session, account or configuration. Every lane reads these files and
never edits them.

Each `.txt` transcript lists, after its two heading lines, one event per line: the milliseconds from
the start, a tab, then a chunk the agent wrote (a JSON string, exactly as written), `BROWSER <address>`
(what the recorder received), `<write …>`, `<signal …>`, `<hand-back answered …>` or `exit <code>`.

| Path | What it is |
| --- | --- |
| `account/help-<version>.txt` | `auth --help`, `auth login --help`, `auth status --help` and `auth logout --help` of 2.1.358, 2.1.357, 2.1.355 and 2.1.352 (the same words in all four) |
| `account/help-no-auth.txt` | what `auth --help` prints for a program without `auth`: the agent's own top-level help (first lines) and a stand-in program's help; the help check refuses both |
| `account/login-pipes.txt` | `auth login` in pipes: the plain login and each choice option, two versions, the Linux container, `BROWSER` failing or unset, an empty line, standard input closed, SIGINT |
| `account/login-pty.txt` | `auth login` in a pty: two versions, a key, an empty line, Ctrl+C, the fake hand-back with a sign-in tab's environment (H2), an account connection's tab environment (H4), the Linux container |
| `account/handback.json` | the fake hand-back to the agent's own listener and what followed: no service, a fake exchange with the credential store unreachable, waiting or storing, a refused exchange, an exchange that hangs; a stopped login then a new one; two logins waiting at once |
| `account/code-refused.txt` | a pasted code the service refuses (pipes and pty), one without its `#` part, one with no service reachable, and the agent's other answers to a pasted line from its shipped text |
| `account/status-signed-out.json`, `status-signed-out-text.json`, `status-key.json`, `status-unreadable.json` | `auth status` signed out (JSON and text), with a made-up key, and with an unreadable folder |
| `account/status-signed-in-<plan>.json` | `auth status --json` after a fake sign-in whose profile names the plan `pro`, `max`, `team` or `enterprise` |
| `account/status-beside-login.json` | `auth status --json` every 5 s beside a waiting login in the same folder: durations, files, the login unharmed, then the status after the fake sign-in |
| `mcp/help.txt` | `mcp --help`, `mcp login --help`, `mcp logout --help` |
| `mcp/login-http.txt`, `login-nobrowser.txt` | `mcp login` for a configured HTTP server in a pty, stopped at its address, with and without `--no-browser` |
| `mcp/login-plugin.txt`, `login-stdio.txt`, `login-pipes.txt` | `mcp login` for a plugin's server name, a stdio server, and in pipes (refused) or for an unknown name |
| `mcp/reconnect.json` | E8: a session whose server needs a sign-in, a reconnect before the sign-in, the sign-in by a second agent process, the status without and after a reconnect, the opener shims' record |
| `make-fixtures.mjs` | the script that writes every file above |
