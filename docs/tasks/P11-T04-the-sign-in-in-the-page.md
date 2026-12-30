---
id: P11-T04
title: "The sign-in in the page"
plan: plan-11-release-1-1-1
status: todo
depends_on: [P11-T02]
test_commit: null
feat_commit: null
---

# P11-T04: The sign-in in the page

Lane B. Spec: Goals 1 to 6; Sections 1 to 4 (their exact text is this task's); Decisions 4 to 6,
9 to 13; the Amendments from P11-S1 (they hold over this file). The owner asked for a sign-in that
closes on its own and, where a code is needed, a guide that says where it is, how it is given and
what happens next.

## Files

- Modify: `app/ui/src/profiles/{AccountSignIn,ProfileForm,ProfilesPanel}.tsx`,
  `app/ui/src/profiles/account.css`
- Create: `app/ui/src/profiles/SignInGuide.tsx` (replacing P11-T02's stub),
  `app/ui/src/profiles/signInGuide.css`
- Tests: new `app/ui/tests/p11-sign-in/**`; 1.1.0's `app/ui/tests/{p10-account,p10-fx-ui}/**`
  updated where they pin the plain fallback notice, "Copy" and "Open again" on the waiting line,
  or the kinds' labels (each named in the report); deletes `app/ui/tests/interfaces-11/lane-b.test.ts`
- Changelog: `changelog.d/sign-in-guide.changed.md`

## Behaviour

- **The waiting panel** reads as the spec's Section 2 writes it, word for word: the status line,
  the line, "Open the page again" and "Cancel", and the disclosure "The page shows a code
  instead?", closed first, which loads `SignInGuide` (lazy) for its body.
- **"Open the page again"** calls `accountSignInCancel(loginId)` then `accountSignIn(connection,
  choiceId)` with the same choice, follows the new `loginId`, ignores the old one's events, and
  says "A new sign-in page opened; use that one." The waiting line shows no address and no
  "Copy"; `accountSignInOpen` is no longer called.
- **The code part** (`SignInGuide` with a `loginId` target): steps 1 to 4 as written; the field
  "Paste the code"; "Paste" reads `navigator.clipboard.readText()` into the field and sends; a
  refused read focuses the field and shows the spec's line; Enter in the field sends what it
  holds. The page checks the code as the core does (`ACCOUNT_CODE_MAX`; a code that fails shows
  "This does not look like a sign-in code." and sends nothing), then calls
  `accountSignInCode(loginId, code)`, empties the field, shows "Checking the code…" and disables
  the field and Paste until an answer. Step 4 shows the printed address (the event's `url`) in a
  code span with "Copy address".
- **Outcomes:** `done` closes the panel (or the card's inline flow), refreshes the row and calls
  `onSignedIn` (a waiting session starts and sends its kept message, as 1.1.0); `codeRefused`
  shows the spec's alert with "Start again" (the restart above) and "Cancel"; `failed` as 1.1.0.
- **The terminal's guide** (`SignInGuide` with a `ptyId` target): on `fallback`, and when
  `account_sign_in_terminal` opened a tab, the tab opens focused (1.1.0's `TerminalOpener`) and
  the guide shows as the spec's Section 3 writes it, a non-modal region labelled "Finish signing
  in" portalled to the top right, below the in-window notices; the plain `FALLBACK_NOTICE` goes.
  With `login: false` its first line is the `/login` line. The field types through
  `accountSignInTabCode(ptyId, code)`. It asks `accountAuthStatus(connection)` every
  `ACCOUNT_STATUS_POLL_MS` while it shows and when the tab's pty ends: `signedIn` closes it,
  refreshes the row and calls `onSignedIn`; an end other than 0 while not signed in shows the
  spec's line with "Start again" (a new terminal sign-in). "Show the terminal" focuses the tab;
  "Close" hides the guide and stops its asks.
- **Item 3's fix**: as P11-S1's E3 ruling names it, if it lands in the page.
- **The connection form** (`ProfileForm.tsx`): the kinds' labels and the hint's first sentence as
  the spec's Section 4 writes them, the command in a code span.
- **Nothing starts on its own** (`ProfilesPanel.tsx`, `AccountSignIn.tsx`): saving an account
  connection, or "Add a subscription account", calls no sign-in, choices or terminal command;
  the row shows the core's status (for a fresh connection "Not signed in", from the core with no
  run) and "Sign in…".
- No brand in any text; agent commands only in code spans.

## Tests

Vitest, `app/ui/tests/p11-sign-in/`, mocking `../../src/profiles/accountApi` and `../../src/api`
as the 1.1.0 account tests next to them do; elements by role and accessible name:

- `the_panel_reads_as_the_spec_says` (every string of Section 2's waiting part),
  `the_code_part_is_folded_first`.
- `paste_reads_the_clipboard_and_sends`, `a_refused_clipboard_focuses_the_field`,
  `enter_sends_the_typed_code`, `checking_disables_the_field`.
- `signed_in_closes_and_starts_the_waiting_session`, `a_refused_code_offers_start_again`,
  `not_a_code_sends_nothing` (513 characters, an inner space, empty).
- `open_the_page_again_restarts` (cancel then sign in with the same choice; the old id's events
  ignored), `no_copy_on_the_waiting_line`, `the_printed_address_is_named_as_the_code_page`.
- `a_fallback_shows_the_guide_not_the_notice`, `the_guide_reads_as_the_spec_says` (every string of
  Section 3), `the_guide_types_into_its_tab`, `the_guide_asks_the_status_and_closes` (fake timers
  at `ACCOUNT_STATUS_POLL_MS`), `an_ended_tab_offers_start_again`,
  `an_agent_without_login_gets_the_slash_login_line`.
- `kinds_name_the_default_agent`, `saving_an_account_starts_no_sign_in`.
- `the_code_is_never_stored`: after a send, neither `localStorage`, `sessionStorage`, the field
  nor any rendered text holds the code.
- `the_guide_is_lazy`: `AccountSignIn` imports `SignInGuide` only through `lazy()`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T04)` (deleting `lane-b.test.ts`).
- [ ] Implementer until green; `cd app/ui && npx vitest run && npx tsc --noEmit`, `cargo xtask
  check --fast`; the budgets of `AccountSignIn`, `SignInGuide` and `ProfileForm` held;
  `feat(P11-T04)`.
- [ ] Reviewer: spec compliance (word for word), the test diff empty, the code never kept, the
  gate.
