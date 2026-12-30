---
id: P10-T25
title: "The default agent's sign-in in Settings and the start card"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T24]
test_commit: 866e8ac87397c3683f4c66a37c92cf6d5ee8ea58
feat_commit: c235c4efa6e844821a7c7f2e48d876229705a041
---

# P10-T25: The default agent's sign-in in Settings and the start card

Lane N, after P10-T24. Spec: Goal 22; A59 to A65, A68 to A71. The tests mock the core. Item 8's words
(P10-T13) are reused: "Signed in", "Not signed in", "Unknown", "Not checked", "Signing in…",
"Cancel".

## Files

- Modify: `app/ui/src/profiles/{AccountSignIn.tsx,accountApi.ts,ProfilesPanel.tsx,
  ProfileForm.tsx}`, new `app/ui/src/profiles/account.css`,
  `app/ui/src/workspace/NewSessionDialog.tsx` (the Profile field's start)
- Tests: new `app/ui/tests/p10-account/**`; deletes `app/ui/tests/interfaces-10/lane-n.test.ts`
- Changelog: `changelog.d/account-sign-in.added.md`

## Behaviour

- **The row** (`AccountSignIn` as a row, on "Use my settings" and each account connection): the
  state with the kind ("Signed in (subscription)"), asked when Connections opens and after each
  sign in or out; "Sign in…" and "Sign out". With `routed` set, A64's line and "Add a
  subscription account" (opens the form on that kind) instead of "Sign in…".
- **The panel** (`AccountSignIn` as a dialog, through `useModal`): the choices as buttons; none
  (a version not ruled) goes straight to the fallback. After a choice: "Waiting for you to finish
  in the browser…", the address with "Copy" and "Open again" once the `url` event comes,
  "Cancel"; `done` closes it and refreshes the row; `failed` shows the message with "Try again";
  `fallback` closes it and focuses the tab with its notice.
- **The card** (`AccountSignIn` as the start card's part): "Sign in…" opening the panel for the
  event's connection; a `done` restarts the session through the card's "Try again".
- **First run** (A69): for an `authRequired` of `"inherit"` whose status is `signedOut` with no
  `routed` and no connection chosen for the session or its folder, the card shows the panel's
  choices open in place of the error; `done` calls `onSignedIn` (the session restarts and its
  returned first message is sent). Anything else keeps the "Sign in…" button.
- **The default** (A70): Connections marks the stored default "Default" and offers "Make
  default" on the other rows; New session's Profile starts on it, or on the folder's choice when
  there is one.
- **The form** (`ProfileForm`): the kind "Subscription account" with its choice, subscription or
  organization (SSO); no key field; the hint "Starts with none of your own agent settings: no
  memory file, commands, skills, plugins or servers of yours. The project's own files still
  apply."; on macOS when the core refuses the kind, its message.
- **Sign out** asks in the core (A62); the row says "Signed out" after it.
- No address, account name or program output but the last line appears; nothing is kept in the
  page after the panel closes.
- Budgets: `AccountSignIn` within 4 KiB, `ProfileForm` within 4 KiB; nothing in the first chunk.

## Interfaces

```ts
// profiles/accountApi.ts (P10-T02)
export const accountAuthStatus: (connection: string) => Promise<AccountStatus>;
export const accountSignInChoices: (connection: string) => Promise<AccountChoice[]>;
export const accountSignIn: (connection: string, choiceId: string) => Promise<{ loginId: string }>;
export const accountSignInCancel: (loginId: string) => Promise<void>;
export const accountSignInTerminal: (connection: string, choiceId: string | null) =>
  Promise<TerminalOpened>;
export const profilesDefaultGet: () => Promise<string>;
export const profilesDefaultSet: (id: string) => Promise<void>;
export const accountSignOut: (connection: string) => Promise<{ supported: boolean; done: boolean }>;
export function onAccountSignIn(cb: (e: AccountSignInEvent) => void): () => void;
// profiles/AccountSignIn.tsx
export default function AccountSignIn(props: { connection: string;
  place: "row" | "card"; onSignedIn?: () => void }): JSX.Element | null;
```

## Tests

UI, `app/ui/tests/p10-account/`: `the_row_shows_state_and_kind`,
`a_routed_default_offers_an_account`,
`the_panel_lists_the_choices`, `no_choices_go_straight_to_a_terminal`,
`the_address_shows_with_copy_and_open_again`, `done_closes_and_refreshes`,
`failed_shows_the_message_and_try_again`, `cancel_stops_the_sign_in`,
`fallback_focuses_the_tab`, `the_card_signs_in_and_restarts`, `the_form_offers_the_account_kind`,
`sign_out_reads_signed_out`, `first_run_opens_the_choices_in_the_card`,
`first_run_sends_the_kept_message_after_sign_in`, `configured_sessions_keep_the_error`,
`the_default_is_marked_and_changed`, `new_session_starts_on_the_default`,
`nothing_secret_is_kept` (after the panel closes, no address or output in the page or its
storage), `the_panel_is_lazy`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T25)`.
- [ ] Implementer until green; the budgets; `cargo xtask check`; `feat(P10-T25)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **macOS (P13).** A68 holds: account connections are offered on macOS too.
