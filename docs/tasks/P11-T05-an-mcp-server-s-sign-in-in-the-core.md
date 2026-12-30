---
id: P11-T05
title: "An MCP server's sign-in in the core"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T02]
test_commit: 10561e7b5acfdae12c47bbf1b97d3e0583d8d5e4
feat_commit: eb97f8adde51bf9ef77573bba2d92516545f7f15
---

# P11-T05: An MCP server's sign-in in the core

Lane C, first. Spec: Goal 7; Section 5; Decision 14; the Amendments from P11-S1 (E7's ruling holds
over this file). A server that needed sign-in could only be reconnected from its problem row, which
cannot sign in (spec, R4).

## Files

- Modify: `app/src-tauri/src/extensions/{core,mcp,commands}.rs` (the login's spec and answer
  only: `login_spec`, `LoginTerminal`, `LoginOpened`, `ext_mcp_login`)
- Tests: new `app/src-tauri/tests/mcp_sign_in.rs`, with a fake `Runner` and fake consent as
  `app/src-tauri/tests/ext_login.rs` has; 1.1.0's `ext_login.rs` updated where it pins the one
  route (named in the report); deletes `app/src-tauri/tests/stubs_11_c.rs`
- Changelog: none here (P11-T06's covers the change)

## Behaviour

The spec's Amendments from the design review (A14, A21, A29) are part of this file.

- **The route.** Once per agent program (path and modification time), `<agent> mcp --help`
  through the core's `Runner` (5 s, output capped as the core's other runs), matched by P11-S1
  E7's words: whether `mcp login` exists. With it, and for a name of a form E7 rules it takes
  (configured, plugin `plugin:<plugin>:<server>`, stdio), `login_spec` answers the login,
  `<agent> mcp login <name>`, in the folder, titled "Sign in: `<name>`", `via: Login`, as 1.1.0.
  Otherwise it answers the agent itself, `<agent>` with no arguments, in the same folder and title,
  `via: Agent`, and `hint` the spec's text. With `agent: true` (P11-T02's new argument) the answer
  is the agent's route whatever the help says. The hint, as the spec writes it: "In the terminal,
  type `/mcp`, pick `<name>` and choose
  its sign-in. Peroun reconnects it in your open sessions when you come back."
- **The name** is checked by `Name::parse`, which already takes the plugin form when its parts are
  letters, digits, `.`, `_` and `-`. Any widening E7 asks for is a check in `extensions/core.rs`,
  never a change to `crates/**`, and keeps an alphanumeric first character (never read as an
  option), no `/`, `\`, space, control or format character, and the 128-character cap; any other
  name is refused with 1.1.0's error.
- **The folder** is the one the page passes (the problem row's first session's), resolved as
  today; a folder Peroun does not know is refused as today.
- Nothing else of the extensions core changes.

## Interfaces

The spec's Interfaces (Rust): `LoginVia { Login, Agent }`, `LoginTerminal.via`, `LoginOpened.via`
(serialised `"login"` or `"agent"`).

## Tests

Rust, `app/src-tauri/tests/mcp_sign_in.rs`, with the fake `Runner` answering E7's recorded help
(`fixtures/release-1-1-1/mcp/`):

- `the_login_route_when_the_agent_has_it`: the login's arguments, folder, title, `via: "login"`.
- `plugin_names_follow_the_ruling`, `stdio_servers_follow_the_ruling`: each route as E7 rules it.
- `no_mcp_login_opens_the_agent`: a help without `login`: the agent with no arguments,
  `via: "agent"`.
- `the_agent_route_has_the_slash_mcp_hint`: the hint word for word, the name in it.
- `the_tab_runs_in_the_session_folder`.
- `names_are_still_checked`: a name with a space, a control or format character, a `/` or `\`, a
  leading dash or 129 characters is refused on both routes; the plugin form passes.
- `the_agent_route_on_request`: `agent: true` answers the agent's route over a help that has
  `login`.
- `the_help_is_asked_once`: two sign-ins, one help run; a new modification time asks again.

## Amendments from P11-S1

The spec's Amendments from P11-S1 hold over this file where they differ (`fixtures/release-1-1-1/
mcp/`):

- **P11.** `mcp login` exists in every version probed (`mcp --help` lists `login [options]
  <name>`), refuses pipes, and refuses every form of a plugin's server name and a stdio server.
  So: `via: Login` for a configured name whose help lists `login` and that does not begin
  `plugin:`; `via: Agent` for a name beginning `plugin:` and wherever the help lacks it. The tab
  stays a pty, as 1.1.0. `Name::parse` needs no widening (A14). Tests: `a_plugin_server_goes_to_the_agent`,
  `a_configured_server_runs_the_login`, `a_help_without_login_goes_to_the_agent`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T05)` (deleting `stubs_11_c.rs`).
- [ ] Implementer until green; `cargo xtask check --fast`, clippy, `cargo xtask windows-check`;
  `feat(P11-T05)`.
- [ ] Reviewer: spec compliance, the test diff empty, names checked on every route, the gate.
