---
id: P14-T04
title: "Agent connections in the form, the guide and the new-session dialog"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T04: Agent connections in the form, the guide and the new-session dialog

Lane B, branch `lane/p14-b` from `lane/p14-int` after P14-T02's merge. Spec A3, A5, A7 and A8
(item 1, P11-T10). Everything here loads lazily: the first chunk gets 0 B from this lane.

## Files

- Modify: `app/ui/src/profiles/{ProfileForm.tsx,ProfilesPanel.tsx,AccountSignIn.tsx,
  SignInGuide.tsx,signInGuide.css,account.css}`, `app/ui/src/workspace/NewSessionDialog.tsx`
- Create: `app/ui/src/demo/release131.ts` (the `p14-agent-connection` and `p14-agent-guide`
  scenes' seeds, filling P14-T02's stub)
- Changelog: `changelog.d/agent-connections-form.added.md`

## Behaviour

- **The form** (A8): a new connection asks "Agent" first: a select named "Agent" with "Default
  agent" then each `agentsAccountRows()` row by its name; a row with `ready: false` is listed
  disabled with the text "needs `<missing>`" beside the select (text, not only a disabled option).
  "Connection" then offers the default agent's six kinds as today, or for another agent one
  option, "Subscription account". The hint for another agent: "Signs in to `<command>` with a
  sign-in of its own in a folder of its own. Starts with none of your own settings for it."
  Saving sends `{ type: "agentAccount", agent }`. Editing a saved agent connection shows its
  agent as text, not a select. With no rows (Windows, none installed) the "Agent" select is not
  shown and the form is today's.
- **The connections list** (ProfilesPanel): an agent connection shows the agent's name after its
  own; its sign-in, sign-out and delete buttons as the default agent's account has them; the
  default connection's select lists no agent connection. A stored agent connection on a system
  without the kind shows "Connections for this agent are not available on this system" and only
  Delete.
- **Sign-in** (A5): for an agent connection, `AccountSignIn` goes straight to the terminal (no
  choices), and `SignInGuide` gets `agent` (the command): its steps are "The agent opens a page,
  or prints its address (shown here, with Copy). Open the address and enter the code the terminal
  shows. Peroun sees the sign-in when the agent reports it."; no code field, no paste step; the
  address from `SignInTabState.address`; the wait ends on the status reading signed in, as today.
  A refused start ("signed in already") shows its line and "Sign out" next to it.
- **New session** (A7): with another agent chosen, the "Profile" select is enabled when the
  agent has connections on this system and lists "Use my settings" and them; for the default
  agent it lists no agent connection; the choice goes in `profileId` as today.

## Tests

`app/ui/tests/p14-connections/` (`../../src/api` and `../../src/profiles/accountApi` mocked as
`tests/p13-sign-in/` does; Settings through `tests/theme/harness.ts`):

- `form.test.tsx`: `the_agent_select_comes_first`; `another_agent_offers_one_kind`;
  `the_hint_names_the_command`; `a_missing_companion_is_text_and_disabled`;
  `saving_sends_the_agent_kind`; `a_saved_agent_is_not_changed`; `no_rows_keeps_todays_form`.
- `list.test.tsx`: `the_list_names_the_agent`; `the_default_select_leaves_agent_connections_out`;
  `a_connection_not_on_this_system_shows_the_line_and_delete`.
- `guide.test.tsx`: `an_agent_connection_opens_the_terminal_at_once`;
  `the_agent_guide_has_no_code_field`; `the_address_shows_with_copy`;
  `signed_in_ends_the_wait`; `a_signed_in_refusal_offers_sign_out`.
- `new-session.test.tsx`: `an_agent_lists_its_connections`;
  `the_default_agent_lists_no_agent_connection`; `the_choice_is_sent_as_profile_id`.

`app/ui/tests/demo/release131-scenes.test.tsx`: both scenes render with their seeds and unmount.

## Gate

`cd app/ui && npx vitest run && npx tsc --noEmit`; `cargo xtask check --fast` (the bundle
budget: `ProfileForm` 5, `SignInGuide` 4, `NewSessionDialog` 4 KiB; the first chunk unchanged).
