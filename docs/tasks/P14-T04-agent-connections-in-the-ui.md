---
id: P14-T04
title: "Agent connections in the form, the list and the new-session dialog"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T04: Agent connections in the form, the list and the new-session dialog

Lane B, branch `lane/p14-b` from `lane/p14-int` after P14-T02's merge. Spec A3, A7, A8 and,
from the owner's rulings R6 and R7, O3 and O5 (item 1, P11-T10). Every sign-in's UI, the guide
and the chooser are lane E's (P14-T08): this lane mounts `AccountSignIn` with its props.
Everything here loads lazily: the first chunk gets 0 B from this lane.

## Files

- Modify: `app/ui/src/profiles/{ProfileForm.tsx,ProfilesPanel.tsx}`,
  `app/ui/src/workspace/NewSessionDialog.tsx`
- Create: `app/ui/src/demo/release131.ts` (the `p14-agent-connection` and `p14-side-by-side`
  scenes' seeds, filling P14-T02's stub; the second shows four live sessions: the default agent,
  `codex-acp`, `copilot`, `gemini`)
- Changelog: `changelog.d/agent-connections-form.added.md`

## Behaviour

- **The form** (A8 as O5 changes it): a new connection asks "Agent" first: a select named "Agent"
  with "Default agent" then every `agentsAccountRows()` row in order, each option "<command>, a
  folder of its own" or "<command>, its own sign-in"; a row with `ready: false` is a disabled option
  and its reason is text under the select ("`<command>`: not installed", "needs `<missing>`", the
  system line). Under it, the chosen agent's kind line with its `why` (O5, word for word).
  "Connection" then offers the default agent's six kinds as today, or for a folder agent one option,
  "Subscription account". The hint for a folder agent: "Signs in to `<command>` with a sign-in of
  its own in a folder of its own. Starts with none of your own settings for it." Saving sends
  `{ type: "agentAccount", agent }`. Editing a saved agent connection shows its agent as text, not a
  select. An own agent has no "Connection" field and no Save, only O5's line "Peroun adds no
  connection for this agent: its sessions use its own sign-in and settings.". Under the agent line
  the form mounts `AccountSignIn` with `place="form"` and `focus` the chosen agent
  (`{ to: "default" }` or `{ to: "agent", id }`), and `onNewConnection` setting the form's agent.
  With no rows the "Agent" select is not shown and the form is today's.
- **The connections list** (ProfilesPanel): an agent connection shows the agent's name after its
  own; its sign-in, sign-out and delete buttons as the default agent's account has them; the
  default connection's select lists no agent connection. A stored agent connection on a system
  without the kind shows "Connections for this agent are not available on this system" and only
  Delete. Every row's `AccountSignIn` gets `focus` its own entry and `onNewConnection` (opens the
  form with that agent). Below the connections, the group "Other agents, their own sign-in": one
  row per ready own row (its command, then `<AccountSignIn own={id} place="row">`); no group
  when there is none.
- **New session** (A7): with another agent chosen, the "Profile" select is enabled when the
  agent has connections on this system and lists "Use my settings" and them; for the default
  agent it lists no agent connection; the choice goes in `profileId` as today. For an own row the
  select shows only "Use my settings" with the line "This agent uses its own sign-in and
  settings." (replacing today's line for it).

## Tests

`app/ui/tests/p14-connections/` (`../../src/api` and `../../src/profiles/accountApi` mocked as
`tests/p13-sign-in/` does; Settings through `tests/theme/harness.ts`):

- `form.test.tsx`: `the_agent_select_comes_first`; `another_agent_offers_one_kind`;
  `the_hint_names_the_command`; `a_missing_companion_is_text_and_disabled`;
  `saving_sends_the_agent_kind`; `a_saved_agent_is_not_changed`; `no_rows_keeps_todays_form`;
  `each_option_names_its_kind`; `the_kind_line_says_why`; `an_own_agent_has_no_save`;
  `a_not_installed_row_is_text`; `the_form_mounts_sign_in_on_its_agent`.
- `list.test.tsx`: `the_list_names_the_agent`; `the_default_select_leaves_agent_connections_out`;
  `a_connection_not_on_this_system_shows_the_line_and_delete`; `own_rows_form_their_group`;
  `no_own_row_no_group`; `each_row_s_sign_in_is_focused_on_itself`.
- `new-session.test.tsx`: `an_agent_lists_its_connections`;
  `the_default_agent_lists_no_agent_connection`; `the_choice_is_sent_as_profile_id`;
  `an_own_agent_uses_my_settings_only`.

`app/ui/tests/demo/release131-scenes.test.tsx`: both scenes render with their seeds and
unmount; `p14-side-by-side` shows four live sessions, one per agent.

## Gate

`cd app/ui && npx vitest run && npx tsc --noEmit`; `cargo xtask check --fast` (the bundle
budget: `ProfileForm` 6, `NewSessionDialog` 4 KiB, `SettingsView` 7 KiB; the first chunk
unchanged).
