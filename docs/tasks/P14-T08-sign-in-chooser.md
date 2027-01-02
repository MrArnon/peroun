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
taken from lane B) and, from the owner's rulings R6 and R7, O2, O4 and O5, as the design
review's DR3, DR6, DR15 to DR17, DR22 to DR25 and DR28 and its Minors change them. Everything
here loads lazily: the first chunk gets 0 B from this lane.

## Files

- Modify: `app/ui/src/profiles/{AccountSignIn.tsx,SignInGuide.tsx,signInGuide.css,account.css}`
- Create: `app/ui/src/profiles/SignInChooser.tsx`, `app/ui/src/profiles/signInChooser.css`,
  `app/ui/src/demo/release131Chooser.ts` (the `p14-sign-in-chooser` and `p14-agent-guide`
  scenes' seeds, filling P14-T02's stub)
- Changelog: `changelog.d/sign-in-chooser.added.md`

## Behaviour

- **The chooser** (O4, its texts word for word): every "Sign in…" `AccountSignIn` renders (the
  "Use my settings" row, a connection's row, an own row, `place="form"`, `place="list"`, the
  card) opens `SignInChooser`, loaded on that press (the button `aria-busy` while it loads; a
  failed load `role="alert"` "The sign-in choices could not load." with focus kept). Its entries
  come from `profilesList()`, `agentsAccountRows()` and the statuses: `accountAuthStatus` per
  connection (every default-agent account connection, subscription or organization, and each
  agent connection) and for "Use my settings"; `agentsAuthStatus(id)` without check for own
  rows; no agent program starts when it opens, and an unconsented one reads "Not checked" with
  "Check" (`accountAuthStatus(connection, false, true)` for an agent connection,
  `agentsAuthStatus(id, true)` for an own row, DR3). Kind lines: "A folder of its own",
  "Its own sign-in, one account, in your own setup" (own rows and "Use my settings"); default
  entries reuse `stateLine`. A routed "Use my settings" is focusable, `aria-disabled`, described
  by "Sends every run to <routed>; a sign-in here would not be used" (DR24). Focus opens as DR17
  says (the component's own connection or own row when `focus` is not given; the first entry for
  `place="list"`); Up and Down move without wrapping, Home and End to the ends; Escape and
  "Close" close; focus returns to the pressed button, or to the row's name button when it is
  gone. "New connection for `<command>`…" entries show only with `onNewConnection`; otherwise
  the line "Add a connection under Settings, Connections.".
- **Choosing** (DR16, DR28): a choice that opens a panel (the default agent or a default-agent
  connection) closes the chooser first, then opens today's panel with the original "Sign in…" as
  its opener (one dialog at a time). A choice that opens a tab calls first with the chooser open
  and the chosen entry `aria-busy="true"`: an agent connection (A5) its terminal (no choices) with
  the agent guide, an own row `agentsOwnSignIn(id)` with the own guide; once the tab opened, the
  chooser closes with no focus return, the tab keeping focus. A refusal or failure keeps the
  chooser open, its line in the chooser's `role="status"` line and focus on the chosen entry; for
  "This connection is signed in already" a "Sign out" sits next to it. "New connection…" calls
  `onNewConnection(agent)`.
- **The card on a connection** (DR6, DR-F re-review Minor 2): `SignInCard` already mounts
  `<AccountSignIn connection={account} place="card">` when the event names a connection; for an
  agent connection it opens the chooser focused on it (no protocol method buttons), then the tab
  and the agent guide; when that connection's status reads signed in (the guide's wait ends),
  `AccountSignIn` calls the card's `onSignedIn`, so the chat starts again.
- **The start card**: the inline sign-in keeps its choices and gains "Sign in somewhere else…",
  which opens the chooser focused on the session's connection.
- **The agent guide** (DR22, word for word; `agent` set): heading "Finish signing in in the
  terminal"; steps "Open the address and enter the code the terminal shows." (the address from
  `SignInTabState.address` with Copy), then "Peroun sees the sign-in when the agent reports it.";
  buttons "Show the terminal", "Start again", "Close"; none of the default agent's prompts, no
  `/login` step, no code field, no paste step; the wait ends on the status reading signed in.
- **The own guide** (`own` set, O5 and DR23 word for word): the title, the steps in order (the
  first as DR23 reads it; the row's `step` when given), the note with "Type a key only where the
  agent asks for one.", "Check sign-in" (`agentsAuthStatus(id, true)`), "Show the terminal",
  "Close" (the guide only); the tab's end (`onPtyExit`) asks the status with check; a
  `role="status"` line shows the answer; signed in keeps the guide open with "Close" focused;
  "Unknown" adds "The agent shows its sign-in in its own screen."; never `accountAuthStatus` or
  `accountSignInTabState`.
- **Tokens** (DR25): the three CSS files use the theme's tokens only (`--muted-fg` for kind,
  state and "Not offered" lines, `--focus` for the entries' ring).
- **An own row** (`own` prop): its status line (O2's lines, "Unknown" with "The agent shows its
  sign-in in its own screen."; "Not checked" with "Check", which calls `agentsAuthStatus(id,
  true)`), "Sign in…" (the chooser on it) and
  "How to sign out" (the row's `signOut` text, or "This agent signs out in its own way; see its
  help."); no Sign out button.

## Tests

`app/ui/tests/p14-sign-in/` (`../../src/api` and `../../src/profiles/accountApi` mocked as
`tests/p13-sign-in/` does; Settings through `tests/theme/harness.ts`):

- `chooser.test.tsx`: `sign_in_opens_the_chooser`; `the_texts_are_the_spec_s`;
  `every_kind_is_named`; `not_offered_rows_are_text`; `focus_opens_where_pressed` (DR17's order for
  an agent); `arrows_home_and_end_move` (no wrap); `escape_returns_focus`;
  `focus_falls_back_to_the_row_name`; `entries_are_described`; `no_agent_runs_when_it_opens` (own
  rows asked without check); `an_unconsented_program_reads_not_checked`;
  `new_connection_only_with_the_form`; `a_routed_default_is_described_and_inert`;
  `every_account_connection_is_listed` (subscription and organization);
  `loading_is_busy_and_a_failure_alerts`; `windows_offers_codex_acp_as_its_own_sign_in` (a row with
  `kind: "own"`).
- `choose.test.tsx`: `the_default_agent_opens_today_s_panel`; `choosing_a_panel_leaves_one_dialog`;
  `escape_in_the_panel_keeps_nothing_else_closed`; `a_tab_keeps_focus_after_choosing`;
  `an_agent_connection_opens_the_terminal_at_once`; `a_signed_in_refusal_offers_sign_out`;
  `an_own_row_opens_its_tab_and_guide`; `a_failure_shows_in_the_status`;
  `the_card_offers_somewhere_else`; `an_agent_connection_session_card_opens_the_chooser`;
  `the_card_s_sign_in_starts_the_chat_again` (`onSignedIn` once the connection reads signed in);
  `a_tab_choice_waits_busy_in_the_chooser` (the entry `aria-busy` until the tab opens);
  `the_list_button_opens_on_the_first_entry`.
- `guide.test.tsx`: `the_agent_guide_has_no_code_field`;
  `the_agent_guide_shows_no_default_agent_text`; `the_address_shows_with_copy`;
  `signed_in_ends_the_wait`; `the_own_guide_reads_in_order`; `the_own_guide_has_no_address`;
  `check_asks_with_check`; `the_own_guide_never_polls`; `the_own_guide_shows_its_answer`
  (signed in keeps it open, "Close" focused); `the_own_guide_shows_the_terminal`.
- `own-row.test.tsx`: `unknown_says_where_the_sign_in_shows`; `not_checked_offers_check` (it calls
  `agentsAuthStatus(id, true)`);
  `how_to_sign_out_shows_the_row_s_text`; `no_sign_out_button`.
- `css.test.ts`: `the_new_css_uses_tokens_only` (as `tests/p10-scm/scm-css.test.ts`);
  `the_chooser_uses_tokens_in_both_themes` (`tests/theme/harness.ts`).

`app/ui/tests/demo/release131-chooser.test.tsx`: both scenes render with their seeds and unmount.

## Gate

`cd app/ui && npx vitest run && npx tsc --noEmit`; `cargo xtask check --fast` (the bundle
budget: `SignInChooser` 4, `AccountSignIn` 5, `SignInGuide` 4 KiB; the first chunk unchanged).

## Record

- **First chunk** by the gate's encoder (`xtask::budget::measure`'s `Compression::best()`, from a
  scratch program): 173,181 B at the base `d4211709`, 173,201 B after. The built file is the
  same byte for byte once the lazy chunks' hashed names are masked: 0 B from this lane; the
  +20 B are the new hashes. Room under 173,610 B: 409 B.
- **Lazy chunks**, base then after: `AccountSignIn` 3,649 / **5,057 B** of 5 KiB (63 B left),
  `SignInGuide` 2,518 / 3,095 B of 4 KiB, `SignInChooser` new, 2,419 B of 4 KiB (its CSS
  313 B).
- **Harness fix**: `tests/p14-sign-in/harness.tsx` imports the mocked `src/api` when it loads, so
  the mock's factory (which resets its answers) runs before `resetAll` sets the world; without it
  the first mount of each file read the default profile list. No assertion changed.
- **Fix round 1** (gate encoder): first chunk 173,193 B, the same 550,327 raw bytes as before
  the round (0 B from this lane). `AccountSignIn` 5,070 B of 5 KiB (50 B left), `SignInGuide`
  3,093 B, `SignInChooser` 2,487 B. Lane tests for the round: `tests/p14-sign-in-fix/`.
- **Fix round 2**: the earlier sign-in tests press "Sign in…" and then pick the chooser's focused
  entry (`tests/helpers/chooser.ts`: `chooseWhere`, `offer` for the pressed connection, `SIGN_IN`
  without "Sign in somewhere else…"); the shared account mock answers no agent rows when a case
  sets none; the 1.1 and 1.1.1 demo sign-in steps pass through the chooser (`pickWhere`). No
  expectation changed. First chunk 173,196 B (hash names only); `SignInChooser` 2,507 B.
