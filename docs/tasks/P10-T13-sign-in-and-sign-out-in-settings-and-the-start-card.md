---
id: P10-T13
title: "Sign-in and sign-out in Settings and the start card"
plan: plan-10-release-1-1
status: todo
depends_on: [P10-T02]
test_commit: null
feat_commit: null
---

# P10-T13: Sign-in and sign-out in Settings and the start card

Lane G. Spec: Goal 8, Section 8, Decisions 16 to 20. The tests mock `agents/agentsApi.ts` and
`api.ts`.

## Files

- Modify: `app/ui/src/agents/{AgentSettings,SignInCard,SignInSlot}.tsx`, `app/ui/src/agents/
  {authSeen.ts,agent-settings.css,chat.css}`
- Tests: new `app/ui/tests/p10-sign-in/**`; delete `app/ui/tests/interfaces-10/lane-g.test.ts`
- Changelog: P10-T12's fragment

## Behaviour

- **What Peroun saw** (`authSeen.ts`, fed by P10-T02's wire): a session of the agent that sends
  `ready` makes it "signedIn"; one that sends `authRequired`, "notSignedIn"; a sign out from
  Settings, "signedOut". The newest wins; nothing is stored beyond the window's life.
- **Settings → Agents**, per agent row: a state line. When the description says `authStatus`, the
  tab asks `agentsAuthStatus(id)` when it opens and after each sign in or out, and shows "Signed in"
  (with the account when given), "Not signed in", "No sign-in needed" or "Unknown"; otherwise the
  seen state, "Signed in", "Not signed in", "Signed out" or "Not checked". A failed ask shows "Could
  not check" and keeps the button.
- **"Sign in…"** opens the agent's methods (from `agentsDescribe`): an agent's own method calls
  `agentsSignIn(id, methodId)`, showing "Signing in…" with "Cancel" (which stops waiting; the core
  ends the short-lived process when its call ends); a terminal method calls
  `agentsSignInTerminal(id, methodId)`; `null` (the owner's Cancel in the native question) does
  nothing; a tab opens focused through `TerminalOpener`'s `open(ptyId, title)`, and its
  `pty-exit` with code 0 asks the state again, any other shows "Signing in did not finish (exit
  code N)".
- **"Sign out"** when the description says `logout`: a confirmation in the row ("Sign out of
  `<command>`? Its open sessions may stop working until you sign in again." with "Sign out" and
  "Cancel"), then `agentsSignOut(id)` and "Signed out". Without `logout` the button reads "How to
  sign out" and shows "This agent does not sign out through Peroun; use its own command".
- **The start card** keeps "Sign in" for the agent's own methods and "Try again", and adds "Sign in
  in a terminal" for each terminal method: its `onSignInTerminal(methodId)`, the tab opened
  focused, exit 0 runs the card's "Try again" (the session starts again), another exit shows
  "Signing in did not finish (exit code N)" with "Try again". The line "Or sign in with the agent's
  own command in a terminal, then try again" stays for agents that offer no terminal method.
- Budgets: `AgentSettings` within 6 KiB, `SignInCard` within 3 KiB.

**Accessibility:** the state line is text, never colour alone; each button names its agent
("Sign in to `<command>`"); the progress line is a status region; focus moves to the opened
terminal tab and back to the row after a confirmation closes. No product name in any text.

## Interfaces

Copied from P10-T02:

```ts
export const agentsAuthStatus: (id: string) => Promise<AuthStatus>;
export const agentsSignIn: (id: string, methodId: string) => Promise<void>;
export const agentsSignInTerminal: (id: string, methodId: string) => Promise<TerminalOpened | null>;
export const agentsSignOut: (id: string) => Promise<{ supported: boolean }>;
export const agentSignInTerminal: (key: string, methodId: string) =>
  Promise<TerminalOpened | null>;                              // api.ts
type TerminalOpened = { ptyId: string; title: string };
export function noteAuth(agentId: string, event: AgentEvent): void;     // authSeen.ts
export function seenState(agentId: string): "signedIn" | "notSignedIn" | "signedOut" | "notChecked";
export const TerminalOpener: Context<{ open(ptyId: string, title: string): void }>;
                                         // workspace/terminalOpener.ts (P10-T02)
// SignInSlot's props gain onSignInTerminal(methodId): Promise<TerminalOpened | null> (P10-T02)
```

## Tests

UI, `app/ui/tests/p10-sign-in/`: `settings_shows_each_agent_s_state`,
`declared_status_is_asked_on_open`, `seen_outcomes_fill_the_rest`, `sign_in_lists_the_methods`,
`own_method_signs_in_with_progress_and_cancel`, `terminal_method_opens_a_focused_tab`,
`exit_zero_restarts_the_session`, `another_exit_offers_try_again`,
`card_offers_sign_in_in_a_terminal`, `sign_out_confirms_then_signs_out`,
`undeclared_sign_out_explains`, `texts_name_no_brand`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T13)`.
- [ ] Implementer until green; the budgets; `cargo xtask check`; `feat(P10-T13)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
