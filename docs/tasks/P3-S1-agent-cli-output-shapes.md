---
id: P3-S1
title: "Agent CLI output shapes"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P2-T14]
test_commit: null
feat_commit: 6855feb
---

# P3-S1: Agent CLI output shapes

Spike S2 saved the command shapes only on the maintainer's machine. This probe records them in the
repository, against a scratch configuration, so the parsers of Plan 3 can be written blind.

**Files:** `docs/spikes/s4-cli-shapes.md`; `fixtures/cli/**` (synthetic, including the marketplace
and the two test servers, which P3-T12 reuses); `fixtures/cli/EXPECTED.md`; throwaway scripts
under `spike/p3/` (ignored by git); the "Shapes" sections of P3-T03, P3-T04, P3-T05, P3-T07 and
P3-T08; with the rulings, the spec, the plan and P3-T02 to P3-T12.

## Rules

1. Never run the agent CLI against the user's real configuration. Every command runs with
   `CLAUDE_CONFIG_DIR` set to a new empty temporary folder, `HOME` pointed at a scratch folder too
   (stricter than first planned, so nothing under the real home can be read), and a scratch git
   folder as the working folder for project and local scopes. Delete them afterwards.
2. Use only synthetic content: a local directory marketplace under `fixtures/cli/market/` with two
   plugins (one with a skill, an agent and a hook; one that depends on the first), one plugin whose
   marketplace entry is a `command` source, a hand-written stdio MCP server (Node, about 40 lines,
   answering `initialize` and `tools/list`), and a local HTTP endpoint that answers 401 with a
   `WWW-Authenticate` header. No public marketplace, no network.
3. Run every read command with `HTTPS_PROXY` and `HTTP_PROXY` pointing at a local logging proxy that
   refuses every connection, and record any connection attempt.
4. Fixtures are rewritten by hand with the recorded shapes and invented names, versions and paths.
   Values that look like secrets in fixtures are obviously fake (`fake-token-1234`).
5. Record the CLI and SDK versions. Machine-wide managed settings, if any, are noted as present,
   never copied.

## Checklist

Each line is a row in the spike's results table: command, exit code, stdout shape, stderr shape,
time, notes.

- [x] C1 `plugin list --json` with nothing installed, then with plugins at user, project and local
  scope, one disabled, one failing to load.
- [x] C2 `plugin list --json --available`: top-level shape, fields per item, size, whether any
  context-cost figures appear, whether it touches the network.
- [x] C3 `plugin details <id>` for an installed plugin and for one not installed: text or JSON,
  the always-on token line, component rows.
- [x] C4 `plugin install <id> --scope user|project|local` with stdin closed: output, exit code;
  the `command`-source plugin: exit code and stderr when confirmation is needed and stdin is
  closed (no `--yes`).
- [x] C5 `plugin enable|disable <id> [--scope]`, `plugin update <id>`, `plugin uninstall <id>
  --scope …`: output and exit codes, including a disable refused because of a dependent plugin.
- [x] C6 `plugin marketplace list`: text shape; whether `--json` exists (`--help` only).
- [x] C7 `plugin marketplace add <dir>`, `update [name]`, `remove <name>`: output, exit codes,
  what remove does to installed plugins.
- [x] C8 `mcp list` with: a working stdio server, a failing one, the 401 endpoint, a project
  `.mcp.json` server in an untrusted folder, a plugin's server; timing; whether `--json` exists.
- [x] C9 `mcp get <name>` for a stdio server with env values and for an HTTP server with headers.
  Note exactly where values appear.
- [x] C10 `mcp add-json --scope <s> <name> <json>`: with a `headersHelper` for an HTTP server
  (does the CLI accept it, does a session call it, what does `mcp get` show), and with a stdio
  `command` pointing at a wrapper script with `run <id> -- node server.js`.
- [x] C11 `mcp remove --scope <s> <name>`; name collisions across scopes.
- [x] C12 Whether `mcp login <name>` exists (`mcp --help`); otherwise how sign-in is reached.
- [x] C13 Whether any persistent on or off for one MCP server exists on the command line, and
  whether the SDK's `toggleMcpServer` persists across sessions.
- [x] C14 With `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`: C1, C2, C7 update and C4 still behave
  the same.
- [x] C15 With `NO_COLOR=1` and `TERM=dumb` and no TTY: any ANSI left in stdout or stderr.
- [x] C16 Exit codes and stderr for an unknown plugin id, an unknown server and a bad scope.
- [x] C17 Whether positional arguments accept a leading `--` separator for each subcommand.

## Output

- `docs/spikes/s4-cli-shapes.md`: the table, findings, and a decision line per open point: C10
  (`headersHelper` usable or not), C12 (login mode), C13 (persistent switch or not), C6 and C8
  (`--json` or text).
- `fixtures/cli/`: `plugin-list-installed.json`, `plugin-list-available.json`,
  `plugin-details.txt`, `plugin-details-not-installed.txt`, `plugin-results.jsonl`,
  `marketplace-list.json` (with `marketplace-list.txt` kept as the text fallback), `mcp-list.txt`,
  `mcp-list-empty.txt`, `mcp-list-redaction.txt`, `mcp-get-stdio.txt`, `mcp-get-http.txt`,
  `mcp-get-wrapper.txt`, `mcp-get-helper.txt`, `mcp-get-plugin.txt`, `mcp-get-project.txt`,
  `mcp-get-args-spaces.txt`, `mcp-get-args-quotes.txt`, `errors/install-needs-confirmation.txt`
  and `.stdout.txt`, `errors/unknown-plugin.txt` and `.stdout.txt`, `errors/unknown-server.txt`.
  When a command has a `--json` form, the `.json` fixture is the primary one and the task's Shapes
  section says so.
- `fixtures/cli/market/` (the synthetic marketplace) and `fixtures/cli/servers/` (the stdio server,
  which logs the names and values of `FAKE_*` variables it receives to a file named by
  `FAKE_LOG`, and the HTTP server, which logs the `Authorization` header it receives the same way;
  both Node, no dependencies).
- `fixtures/cli/EXPECTED.md`: for each fixture, the values a correct parser returns (counts, every
  name, status, scope, version, token figure). Parser tests assert against this file.
- Amendments: each "Shapes" section in P3-T03, P3-T04, P3-T05, P3-T07 and P3-T08 is updated to the
  recorded shapes before that task moves to `todo`. Interfaces outside the Shapes sections change
  only with the owner's agreement; the owner delegated those decisions, recorded as the spike's
  rulings.

## Result

Recorded in `docs/spikes/s4-cli-shapes.md` (agent CLI 2.1.358, SDK 0.3.353); fixtures and
`EXPECTED.md` in `fixtures/cli/`; the Shapes sections of P3-T03, P3-T04, P3-T05, P3-T07 and P3-T08
replaced. The spike's Rulings section holds every decision on its open points and on the review
of the probe, each with its reason; they are applied to the spec (its "Amendments from P3-S1"),
the plan and P3-T02 to P3-T12. `feat_commit` names the last commit before the review of the
probe; the review's changes follow it in `docs(P3-S1): apply the review of the CLI probe`.
