---
id: P3-T12
title: "Verification and 0.5.0"
plan: plan-3-plugins-and-mcp
status: planned
depends_on: [P3-T08, P3-T10, P3-T11]
test_commit: null
feat_commit: null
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
  header through `headersHelper` (skipped with a note if P3-S1 found `headersHelper` unsupported).
- `remove_deletes_the_entry`: removing either server deletes its entry from the test store.
- `no_outbound_connection_from_reads`: with a refusing logging proxy in `HTTPS_PROXY` and
  `HTTP_PROXY`, every read job records no connection attempt.

### Manual and visual checks

- Demo scenes (`app/ui/src/demo/`) for: plugins with every state, details with cost, the install
  scope menu, the reload banner, marketplaces, MCP servers with every badge, details with keychain
  and config-file values, the add form in both kinds, the problem marker.
- Screenshots of each scene in light and dark at 1280×800 and 900×700, reviewed against the spec;
  findings fixed in one wave and re-shot.
- Keyboard-only pass through all three tabs and the add form; a screen reader pass on macOS
  (VoiceOver) for the switch, the menus, the tabs and the live regions.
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

- [ ] End-to-end tests pass on macOS against the installed agent.
- [ ] Demo scenes, screenshots in both themes, review fixes.
- [ ] Keyboard and screen reader passes.
- [ ] Debug bundle check.
- [ ] Gates on all three platforms.
- [ ] Verification record, changelog, glossary, docs, version 0.5.0.
