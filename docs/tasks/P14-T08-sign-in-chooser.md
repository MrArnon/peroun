---
id: P14-T08
title: "Where to sign in: the chooser and every sign-in's UI"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T08: Where to sign in: the chooser and every sign-in's UI

Lane E, branch `lane/p14-e` from `lane/p14-int` after P14-T02's merge. Spec A5 (its UI part,
taken from lane B) and, from the owner's rulings R6 and R7, O2, O4 and O5. Everything here loads
lazily: the first chunk gets 0 B from this lane.

## Files

- Modify: `app/ui/src/profiles/{AccountSignIn.tsx,SignInGuide.tsx,signInGuide.css,account.css}`
- Create: `app/ui/src/profiles/SignInChooser.tsx`, `app/ui/src/profiles/signInChooser.css`,
  `app/ui/src/demo/release131Chooser.ts` (the `p14-sign-in-chooser` and `p14-agent-guide`
  scenes' seeds, filling P14-T02's stub)
- Changelog: `changelog.d/sign-in-chooser.added.md`

## Behaviour

- **The chooser** (O4, its texts word for word): every "Sign in…" `AccountSignIn` renders (the
  "Use my settings" row, a connection's row, an own row, `place="form"`, the card) opens
  `SignInChooser`, loaded on that press. Its entries come from `profilesList()`,
  `agentsAccountRows()` and the statuses (`accountAuthStatus` per connection and for "Use my
  settings", `agentsAuthStatus(id)` without check for own rows). Focus opens on the `focus`
  entry (the component's own connection or own row when `focus` is not given) and returns to the
  pressed button; Up, Down, Home, End move between entry buttons; Escape and "Close" close.
  "New connection for `<command>`…" entries show only with `onNewConnection`; otherwise the line
  "Add a connection under Settings, Connections.".
- **Choosing**: the default agent or a default-agent connection opens today's panel for it; an
  agent connection (A5) opens its terminal at once (no choices) with the agent guide; a refusal
  ("This connection is signed in already") shows in the chooser's status line with "Sign out"
  next to it; an own row calls `agentsOwnSignIn(id)`, opens the tab and the guide's own variant;
  "New connection…" calls `onNewConnection(agent)`; any failure shows its line in the status.
- **The start card**: the inline sign-in keeps its choices and gains "Sign in somewhere else…",
  which opens the chooser focused on the session's connection.
- **The agent guide** (A5, unchanged text): no code field, no paste step; the address from
  `SignInTabState.address` with Copy; the wait ends on the status reading signed in.
- **The own guide** (`own` set, O5 word for word): the title, the steps in order (the row's
  `step` when given), the note, "Check sign-in" (`agentsAuthStatus(id, true)`), "Close" (the
  guide only); the tab's end asks the status with check.
- **An own row** (`own` prop): its status line (O2's lines, "Unknown" with "The agent shows its
  sign-in in its own screen."; "Not checked" with "Check"), "Sign in…" (the chooser on it) and
  "How to sign out" (the row's `signOut` text, or "This agent signs out in its own way; see its
  help."); no Sign out button.

## Tests

`app/ui/tests/p14-sign-in/` (`../../src/api` and `../../src/profiles/accountApi` mocked as
`tests/p13-sign-in/` does; Settings through `tests/theme/harness.ts`):

- `chooser.test.tsx`: `sign_in_opens_the_chooser`; `the_texts_are_the_spec_s`;
  `every_kind_is_named`; `not_offered_rows_are_text`; `focus_opens_where_pressed`;
  `arrows_home_and_end_move`; `escape_returns_focus`; `entries_are_described`;
  `no_agent_runs_when_it_opens` (own rows asked without check);
  `new_connection_only_with_the_form`.
- `choose.test.tsx`: `the_default_agent_opens_today_s_panel`;
  `an_agent_connection_opens_the_terminal_at_once`; `a_signed_in_refusal_offers_sign_out`;
  `an_own_row_opens_its_tab_and_guide`; `a_failure_shows_in_the_status`;
  `the_card_offers_somewhere_else`.
- `guide.test.tsx`: `the_agent_guide_has_no_code_field`; `the_address_shows_with_copy`;
  `signed_in_ends_the_wait`; `the_own_guide_reads_in_order`; `the_own_guide_has_no_address`;
  `check_asks_with_check`.
- `own-row.test.tsx`: `unknown_says_where_the_sign_in_shows`; `not_checked_offers_check`;
  `how_to_sign_out_shows_the_row_s_text`; `no_sign_out_button`.

`app/ui/tests/demo/release131-chooser.test.tsx`: both scenes render with their seeds and unmount.

## Gate

`cd app/ui && npx vitest run && npx tsc --noEmit`; `cargo xtask check --fast` (the bundle
budget: `SignInChooser` 4, `AccountSignIn` 5, `SignInGuide` 4 KiB; the first chunk unchanged).
