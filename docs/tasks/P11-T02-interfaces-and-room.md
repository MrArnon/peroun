---
id: P11-T02
title: "Interfaces and room"
plan: plan-11-release-1-1-1
status: todo
depends_on: [P11-S1]
test_commit: null
feat_commit: null
---

# P11-T02: Interfaces and room

Lane 0, after P11-S1, on `lane/p11-int` made from `lane/p11-design` after P11-S1. Plan:
`docs/plans/plan-11-release-1-1-1.md`; spec `docs/specs/2027-01-12-release-1-1-1.md`
(Interfaces, Limits, Budgets, and the Amendments from P11-S1). Every entry point another lane
calls exists after this task, as a type, a constant, a registered command over a stub, a stub
module or a real prop, so the lanes start at once and the blind test authors have what they test
against. Behaviour does not change: every stub answers what 1.1.0 does. It spends at most 100 B of
the first chunk.

## Files

- Modify: `app/src-tauri/src/agents/account.rs` (the constants; `Offers`, `offers_with`,
  `check_code` as stubs answering 1.1.0's route and refusing every code; the two code commands as
  stubs answering "Not available yet"; `SignInPhase::CodeRefused`, never sent), `app/src-tauri/src/
  agents/signin.rs` (`TerminalOpened.login`, `true`), `app/src-tauri/src/lib.rs` (the two commands
  registered), `app/src-tauri/src/extensions/mcp.rs` (`LoginVia`, `LoginTerminal.via` and
  `LoginOpened.via`, always `Login`), `app/ui/src/agent-types.ts` (`SignInPhase`,
  `TerminalOpened.login?`), `app/ui/src/extensions/api.ts` (`LoginOpened.via?`),
  `app/ui/src/profiles/accountApi.ts` (the two wrappers), `app/ui/src/releaseLimits.ts`
  (`ACCOUNT_STATUS_POLL_MS`, `ACCOUNT_CODE_MAX`, `MCP_AUTH_RETRY_MS`, `ACTIVITY_VIEWS_MAX`),
  `app/ui/src/explorer/ContextMenu.tsx` (`MenuChoice.kind`, real), the demo's mocked core
  (`app/ui/src/demo/fake*.ts`: the two code commands answer the stub's error) only if a demo test
  needs it
- Create: `app/ui/src/profiles/SignInGuide.tsx` (stub: renders nothing),
  `app/ui/src/workspace/activityPrefs.ts` (stub: nothing hidden, every write refused),
  `app/ui/src/workspace/activityMenu.tsx` (stub: renders nothing), the budget files
  `app/ui/lazy-chunks.d/{SignInGuide,activityMenu}.json` and any P11-S1 M2 amends, the tests below
- Tests: new `app/src-tauri/tests/release_1_1_1_interfaces.rs`, `app/src-tauri/tests/stubs_11_{a,c}.rs`,
  new `app/ui/tests/interfaces-11/{limits,wrappers,menu,lazy,lane-b,lane-e}.test.ts(x)`; this
  task keeps `ACCOUNT_RECOGNISE_MS` (1.1.0's `account_sign_in.rs` uses it), which lane A removes
  with the tests that pin it
- Changelog: none (no user-visible change)

## Behaviour

- The two code commands are registered and answer `Err("Not available yet")`.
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
export type MenuChoice = { label: ReactNode; key: string; checked?: boolean;
  kind?: "radio" | "checkbox"; run: () => void; hint?: string; disabled?: string };
export const ACTIVITY_HIDDEN_KEY = "peroun.activityHidden";
export function useActivityHidden(): readonly View[];
export function setActivityHidden(views: readonly View[]): boolean;
```

```rust
pub const ACCOUNT_HELP_MS: u64 = 5_000;
pub const ACCOUNT_STATUS_POLL_MS: u64 = 5_000;
pub const ACCOUNT_CODE_MAX: usize = 512;
#[tauri::command] pub fn account_sign_in_code(login_id: String, code: String) -> Result<(), String>;
#[tauri::command] pub async fn account_sign_in_tab_code(app: AppHandle, pty_id: String, code: String)
    -> Result<(), String>;
```

## Tests

- `release_1_1_1_limits_match_the_spec` (Rust over the account constants; Vitest over
  `releaseLimits.ts`'s four rows).
- `new_commands_are_registered` (the two code commands in `lib.rs`'s handler list),
  `new_wrappers_invoke_their_commands` (each with its arguments).
- `checkbox_items_are_menuitemcheckbox`, `radio_items_stay_radio` (role, `aria-checked`, the
  pick closing the menu, a disabled item saying why).
- `the_new_parts_are_lazy`: the initial code imports none of `SignInGuide`, `activityMenu`
  statically.
- Per-lane stub tests, deleted by their lanes: `app/ui/tests/interfaces-11/lane-{b,e}.test.ts`,
  `app/src-tauri/tests/stubs_11_{a,c}.rs`.

## Record

- **Room.** The first chunk by the gate's encoder before and after this task, and the room left
  under 173,610 B after the allowances (written here when done).

## Steps

- [ ] Types, constants, commands, stubs, the checkbox kind, the stub modules, budgets; measure the
  first chunk; record it here.
- [ ] `cargo xtask check`; commit `test(P11-T02)` then `feat(P11-T02)`.
