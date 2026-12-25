---
id: P3-T12
title: "Verification and 0.5.0"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T08, P3-T10, P3-T11]
test_commit: c959b5084b96b1aae479221db08fd9b66dd805e4
feat_commit: 981f20798f561f38b89900d1f98675212a5fdc9b
---

# P3-T12: Verification and 0.5.0

Checks the whole manager on real agents and real desktops without touching the user's
configuration, captures the screens in both themes, and releases 0.5.0.

**Files:** `app/ui/src/demo/**` (manager scenes), `app/src-tauri/tests/e2e_extensions.rs`,
`docs/verification/plan-3.md`, `changelog.d/**`, version files (as P2-T35 changed them),
`CONTEXT.md`, `docs/architecture.md`, `README.md`.

## Behaviour

### End-to-end (`e2e_extensions.rs`)

Every test is `#[ignore = "drives the installed agent"]`, like `e2e_agent.rs`, and runs with
`cargo nextest run -p peroun --run-ignored only --test e2e_extensions`. Each test makes a new
temporary `CLAUDE_CONFIG_DIR`, a scratch git folder, a copy of the synthetic marketplace and MCP
servers from P3-S1, and removes them afterwards. They use `ExtensionsCore` with the real
`CliRunner`, a file-backed `SecretStore` written by the test in the format `PEROUN_KEY_TEST_STORE`
reads (so the debug `peroun-mcp-env` finds the entries), and a consent that answers yes.

- `lists_installs_and_uninstalls_from_a_local_marketplace`: add the local marketplace, list the
  available plugins, install one at user scope, see it installed and enabled, disable, enable,
  uninstall; every job `done`.
- `stdio_server_receives_keychain_env`: add a stdio server through `mcp_add` with
  `FAKE_SECRET=fake-token-1234`; the config folder's files contain no `fake-token-1234`; a session
  started in the scratch folder (the existing e2e harness) lists the server as connected, and the
  server's own log shows it received the value.
- `http_server_receives_keychain_header`: the same for a local HTTP server and an `Authorization`
  header through `headersHelper` (P3-S1 confirmed the agent CLI runs it).
- `remove_deletes_the_entry`: removing either server deletes its entry from the test store.
- The two keychain tests above add their servers through `mcp add-json -` with the JSON piped on
  stdin. P3-S1 recorded that form only with stdin closed, so a failure there is first read as a
  question about the agent CLI's stdin shape.
- `no_outbound_connection_from_reads`: with a refusing logging proxy in `HTTPS_PROXY` and
  `HTTP_PROXY`, and `NO_PROXY=127.0.0.1,localhost`, every read job except the `--available`
  plugin list records no connection attempt. `mcp list` and `mcp get` reach the local test
  servers directly through `NO_PROXY`; those connections are not proxy attempts.
- `available_read_attempts_recorded`: the same proxy and the traffic flag; the `--available`
  plugin list makes exactly the number of attempts P3-S1 recorded (2 with agent CLI 2.1.358). A
  different count fails the test, so the spike's record and the "Show available plugins" note are
  revisited.
- `enable_and_disable_relisted`: disable and enable an installed plugin; each job's second list
  shows the new state; enabling an id that is not installed fails with "This plugin is not
  installed here".
- `turn_off_for_me_disables_a_project_plugin_locally`: install a plugin at project scope, disable
  it with scope local; the job is `done` and the folder's effective state is off (this case was
  not probed in P3-S1).
- `marketplace_remove_lists_every_scope`: install plugins from the local marketplace at user,
  project and local scope; the consent of a marketplace remove lists all three; afterwards none is
  installed.

### Manual and visual checks

- Demo scenes (`app/ui/src/demo/`) for: plugins with every state, details with cost, the install
  scope menu, the reload banner, marketplaces, MCP servers with every badge, details with keychain
  and config-file values, the add form in both kinds, the problem marker.
- Screenshots of each scene in light and dark at 1280×800 and 900×700, reviewed against the spec;
  findings fixed in one wave and re-shot.
- The "store in clear" consent on macOS, Windows and Linux is the native dialog with "Cancel"
  first: on each OS, record what Enter does (it must never choose "Add anyway"), check that Escape
  cancels, and that only a click on "Add anyway" adds the server.
- Keyboard-only pass through all three tabs and the add form; a screen reader pass on macOS
  (VoiceOver) for the switch, the menus, the tabs and the live regions.
- The two keychain end-to-end tests also run on Linux and Windows, since P3-S1 probed the
  `headersHelper` quoting and the `run` wrapper on macOS only.
- A debug bundle (`cargo tauri build --debug`) on macOS: `peroun-mcp-env` sits beside the app
  binary, and a stdio server added through the app starts in a terminal session.

### Release

- Gates: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`.
- `docs/verification/plan-3.md` with each check, its result and evidence.
- Changelog fragments for the manager, the keychain helper and ADR 0012; version 0.5.0 everywhere
  P2-T35 changed it.
- `CONTEXT.md` gains: Plugin, Marketplace, MCP server, Scope (user, project, local, managed),
  Health command, Keychain helper. `docs/architecture.md` and `README.md` mention the manager in
  brand-free words.

## Tests

The end-to-end tests above; the rest is the checklist.

## Steps

- [x] End-to-end tests pass on macOS against the installed agent.
- [x] Demo scenes, screenshots in both themes, review fixes.
- [x] Keyboard and screen reader passes.
- [x] Debug bundle check.
- [x] Gates on all three platforms.
- [x] Verification record, changelog, glossary, docs, version 0.5.0.
