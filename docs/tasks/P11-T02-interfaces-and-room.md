---
id: P11-T02
title: "Interfaces and room"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-S1]
test_commit: 0e6400cf48beee5e03e05f8012e097506656df8a
feat_commit: c54dd1e9095df7300d3d7a348f65b8f301dc3f65
---

# P11-T02: Interfaces and room

Lane 0, after P11-S1, on `lane/p11-int` made from `lane/p11-design` after P11-S1. Plan:
`docs/plans/plan-11-release-1-1-1.md`; spec `docs/specs/2027-01-12-release-1-1-1.md`
(Interfaces, Limits, Budgets, and the Amendments from P11-S1). Every entry point another lane
calls exists after this task, as a type, a constant, a registered command over a stub, a stub
module or a real prop, so the lanes start at once and the blind test authors have what they test
against. Behaviour does not change: every stub answers what 1.1.0 does, with one exception the
design review asked for (spec A4): the command that opened the code page goes, and "Open again"
becomes the restart Section 1 describes. It spends at most 100 B of the first chunk. The spec's
Amendments from the design review (A1, A3, A4, A15, A17, A19 to A21, A29, A34, A35, A37, A39,
A44, A50) are part of this file.

## Files

- Modify: `app/ui/tests/p10-account/ends.test.tsx` (its "Open again" case expects the restart,
  cancel then sign in with the same choice, and no longer mocks `accountSignInOpen`; named in the
  report, spec A44)
- Modify: `app/src-tauri/src/agents/account.rs` (the constants of the spec's Rust block;
  `Offers`, `offers_with`, `check_code`, `SignInTabs`, `terminal_spec_with`, `tab_code_with`,
  `tab_state_with` as stubs answering 1.1.0's route, refusing every code and knowing no tab; the
  three new commands as stubs, each answering the error "Not available yet";
  `account_auth_status` takes `during: Option<bool>`, accepted and ignored; `status_during_with`
  as a stub that calls `status_with`; `AccountSignInEvent.no_browser` (`bool`, skipped when
  false, never set); `ACCOUNT_TAB_KEEP_MS`; `SignInPhase::CodeRefused`, never sent;
  `account_sign_in_open` and
  `sign_in_address` deleted), `app/src-tauri/src/agents/signin.rs` (`TerminalOpened.login`,
  `true`; `SignInTabState`, camelCase), `app/src-tauri/src/lib.rs` (the three commands registered,
  `account_sign_in_open`
  unregistered, `LoginVia` re-exported), `app/src-tauri/src/pty.rs` (`PtyHub::open_command_tapped`:
  as `open_command`, and every output chunk, attached or not, also handed to `tap`),
  `app/src-tauri/src/extensions/mod.rs` (`LoginVia` re-exported),
  `app/src-tauri/src/extensions/commands.rs` (`ext_mcp_login` takes `agent: Option<bool>`, ignored
  until lane C), `app/src-tauri/src/extensions/mcp.rs` (`LoginVia`, `LoginTerminal.via` and
  `LoginOpened.via`, always `Login`), `app/ui/src/agent-types.ts` (`SignInPhase`,
  `TerminalOpened.login?`), `app/ui/src/extensions/api.ts` (`LoginOpened.via?`),
  `app/ui/src/profiles/accountApi.ts` (the three wrappers; `accountAuthStatus`'s `during?`;
  `accountSignInOpen` removed),
  `app/ui/src/profiles/AccountSignIn.tsx` (its "Open again" calls cancel then sign in with the same
  choice, nothing else), `app/ui/src/extensions/api.ts` (`extMcpLogin`'s `agent?`),
  `app/ui/src/workspace/terminalOpener.ts` and `app/ui/src/workspace/Workspace.tsx` (`focus(ptyId)`:
  activates the tab holding that pty; the default context's does nothing),
  `app/ui/src/agent-types.ts` (`SignInTabState`, `PLAIN_CHOICE`), `app/ui/src/releaseLimits.ts`
  (`ACCOUNT_STATUS_POLL_MS`, `ACCOUNT_CODE_MIN`, `ACCOUNT_CODE_MAX`, `MCP_AUTH_RETRY_MS`,
  `MCP_AUTH_TICK_MS`, `ACTIVITY_VIEWS_MAX`),
  `app/ui/src/explorer/ContextMenu.tsx` (`MenuChoice.kind`, real), the demo's mocked core
  (`app/ui/src/demo/fake*.ts`: the two code commands answer the stub's error) only if a demo test
  needs it (P11-T09 drops the demo's `account_sign_in_open` case)
- Create: `app/ui/src/profiles/SignInGuide.tsx` (stub: renders nothing),
  `app/ui/src/workspace/activityPrefs.ts` (stub: nothing hidden, every write refused),
  `app/ui/src/workspace/activityMenu.tsx` (stub: renders nothing), the budget files
  `app/ui/lazy-chunks.d/{SignInGuide,activityMenu}.json` and any P11-S1 M2 amends, the tests below
- Tests: new `app/src-tauri/tests/release_1_1_1_interfaces.rs`,
  `app/src-tauri/tests/stubs_11_{a,c}.rs`,
  new `app/ui/tests/interfaces-11/{limits,wrappers,menu,lazy,lane-b,lane-e}.test.ts(x)`; this
  task keeps `ACCOUNT_RECOGNISE_MS` (1.1.0's `account_sign_in.rs` uses it), which lane A removes
  with the tests that pin it
- Changelog: none (no user-visible change)

## Behaviour

- The two code commands and `account_sign_in_tab_state` are registered and answer
  `Err("Not available yet")`; `account_auth_status` accepts `during` and answers as 1.1.0;
  `account_sign_in_open` is gone from the handler list and the code.
- `PtyHub::open_command_tapped` behaves as `open_command` for the page and hands the tap the same
  bytes in the same order; `open_command` is unchanged.
- `OpenTerminal.focus(ptyId)` activates the tab already holding that pty (pane and tab), and does
  nothing for an unknown pty.
- "Open again" in `AccountSignIn.tsx` cancels the running sign-in and starts one with the same
  choice, following the new `loginId`.
- `account_sign_in_terminal` answers `login: true`; `ext_mcp_login` answers `via: "login"`.
- `ContextMenu`: an item with `checked` and `kind: "checkbox"` is a `menuitemcheckbox` with
  `aria-checked`; with `checked` and no `kind` (or `kind: "radio"`) it stays the `menuitemradio`
  1.1.0 draws; picking either closes the menu and runs it, as today; `disabled` and `hint` as
  today.
- `SignInGuide` and `activityMenu` are default exports loaded only through `lazy()` by their lanes'
  files; nothing in the first chunk imports them statically.
- `activityPrefs.ts`: `useActivityHidden()` answers `[]`; `setActivityHidden()` answers `false`;
  `ACTIVITY_HIDDEN_KEY` is `"peroun.activityHidden"`.

## Interfaces

The spec's Interfaces section, which this file matches; copied for the stub tests:

```ts
export const accountSignInCode = (loginId: string, code: string) =>
  invoke<void>("account_sign_in_code", { loginId, code });
export const accountSignInTabCode = (ptyId: string, code: string) =>
  invoke<void>("account_sign_in_tab_code", { ptyId, code });
export const accountSignInTabState = (ptyId: string) =>
  invoke<SignInTabState>("account_sign_in_tab_state", { ptyId });
export const accountAuthStatus = (connection: string, during?: boolean) =>
  invoke<AccountStatus>("account_auth_status", { connection, during });
export const extMcpLogin = (name: string, folder: string | null, cols: number, rows: number,
  agent?: boolean) => invoke<LoginOpened>("ext_mcp_login", { name, folder, cols, rows, agent });
export type OpenTerminal = { open(ptyId: string, title: string): void; focus(ptyId: string): void };
export type MenuChoice = { label: ReactNode; key: string; checked?: boolean;
  kind?: "radio" | "checkbox"; run: () => void; hint?: string; disabled?: string };
export const ACTIVITY_HIDDEN_KEY = "peroun.activityHidden";
export function useActivityHidden(): readonly View[];
export function setActivityHidden(views: readonly View[]): boolean;
```

```rust
// The spec's Rust block, constants and seams included; and:
#[tauri::command] pub fn account_sign_in_code(login_id: String, code: String) -> Result<(), String>;
#[tauri::command] pub async fn account_sign_in_tab_code(app: AppHandle, pty_id: String, code: String)
    -> Result<(), String>;
#[tauri::command] pub async fn account_sign_in_tab_state(app: AppHandle, pty_id: String)
    -> Result<SignInTabState, String>;
```

## Tests

- `release_1_1_1_limits_match_the_spec` (Rust over the account constants; the UI's tests over
  `releaseLimits.ts`'s six rows).
- `new_commands_are_registered` (the three commands in `lib.rs`'s handler list;
  `account_sign_in_open` not in it), `new_wrappers_invoke_their_commands` covering `during` and
  `agent`,
  `new_wrappers_invoke_their_commands` (each with its arguments).
- `checkbox_items_are_menuitemcheckbox`, `radio_items_stay_radio` (role, `aria-checked`, the
  pick closing the menu, a disabled item saying why).
- `the_tap_sees_what_the_page_sees` (Rust, a `PtyHub` as the `pty_hub` tests build it: the same
  bytes, attached and not), `focus_activates_an_open_tab` (UI, through `Workspace.tsx`'s provider).
- `the_new_parts_are_lazy`: the initial code imports none of `SignInGuide`, `activityMenu`
  statically.
- Per-lane stub tests, deleted by their lanes: `app/ui/tests/interfaces-11/lane-{b,e}.test.ts`,
  `app/src-tauri/tests/stubs_11_{a,c}.rs`.

## Record

- **Room.** The first chunk by the gate's encoder (`xtask::budget::measure`, from a scratch
  program): **169,600 B** before (the task's base, as P11-S1 M1) and **169,607 B** after (+7 B of
  its 100 B: `focus` on the workspace's opener and the lazy chunks' names). Room under 173,610 B:
  4,003 B, so **3,703 B** after lane E's 300 B allowance. Lazy chunks after: `AccountSignIn`
  2,313 B, `ContextMenu` 735 B, `accountApi` 428 B, `mcpRecheck` 1,465 B; `SignInGuide` and
  `activityMenu` not built yet (nothing loads them until their lanes).

## Amendments from P11-S1

The spec's Amendments from P11-S1 (record `docs/spikes/s15-release-1-1-1-probe.md`, fixtures
`fixtures/release-1-1-1/`) hold over this file where they differ:

- **P2.** `ACCOUNT_HELP_MS` is `21_000`; `release_1_1_1_limits_match_the_spec` pins it.
- **P6.** `ACCOUNT_CODE_MIN` and `ACCOUNT_CODE_MAX` stay; the stub `check_code` keeps refusing
  every code; no state argument is needed for a binding (the lane may keep the parameter unused).
- **P12.** `AUTO_AUTH_RECONNECT` is `true` in `mcpRecheck.ts`'s stub as in lane D's real module;
  the limits test pins it.
- **P14.** The room: 169,600 B at `5eec7046` by the gate's encoder, so the reserve after the 400 B
  of allowances is 3,610 B; P11-T02's own parts measured −13 B (name churn only). Record the
  figure after this task here as before.

## Steps

- [x] Types, constants, commands, stubs, the checkbox kind, the stub modules, budgets; measure the
  first chunk; record it here.
- [ ] `cargo xtask check`; commit `test(P11-T02)` then `feat(P11-T02)`.
