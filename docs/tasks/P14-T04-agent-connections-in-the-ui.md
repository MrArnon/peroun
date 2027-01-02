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
from the owner's rulings R6 and R7, O3 and O5 (item 1, P11-T10), as the design review's DR15 and
DR17 to DR21 and its Minors change them. Every sign-in's UI, the guide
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

- **The form** (A8, O5, DR19, DR20): a new connection's first field is the select "Agent"
  (before "Name"; `focusFirst` focuses it): "Default agent", then every `agentsAccountRows()` row
  that is installed, in order, each option "<command>, a folder of its own" or "<command>, its
  own sign-in, one account, in your own setup"; a row with `ready: false` is a disabled option,
  and its reason ("`<command>`: needs `<missing>`", "`<command>`: connections for this agent are
  not available on this system") is in one list under the select whose id is in the select's
  `aria-describedby`; a row that is not installed is not in the form. Under it, the chosen
  agent's kind line with its `why` (O5, in DR-U Minor 1's words). A folder agent then shows Name,
  "Connection" with one option "Subscription account", and the hint "Signs in to `<command>` with
  a sign-in of its own in a folder of its own. Starts with none of your own settings for it.";
  no Access or Models fieldset; Save sends `{ type: "agentAccount", agent }`. An own agent shows
  only Agent, the kind line, O5's line "Peroun adds no connection for this agent: its sessions
  use its own sign-in and settings." and "Sign in…" (no Name, Access, Models or Save). Editing a
  saved agent connection shows its agent as text. The form mounts `AccountSignIn` through
  `lazy()` with `place="form"`: for the default agent `{ to: "default" }`, for an own agent
  `own={id}`, for a saved folder connection `connection={id}`; an unsaved folder agent shows the
  line "Save this connection, then sign in to it." instead (DR17). With no rows the "Agent"
  select is not shown and the form is today's.
- **The connections list** (ProfilesPanel, DR15, DR18): an agent connection shows the agent's
  name after its own, its sign-in, sign-out and delete as the default agent's account has them,
  no "Make default" button, never "Default", and no plan-limits line. A stored agent connection
  on a system without the kind shows "Connections for this agent are not available on this
  system" and only Delete (which asks the second question, then removes it with no run). Every
  row's `AccountSignIn` gets its own connection and `onNewConnection` (opens the form with that
  agent). Below the connections, the group "Other agents": in O3's order, each ready own row (its
  command, then `<AccountSignIn own={id} place="row">`) and each ready folder row with no
  connection ("`<command>`: a folder of its own" with "New connection…", which opens the form
  on it); no group when there is neither. Under the list, always, "Sign in somewhere else…"
  (`<AccountSignIn place="list" onNewConnection>`).
- **New session** (A7, DR21): with another agent chosen, the "Profile" select lists "Use my
  settings" and, for a folder row on its systems, that agent's connections; for the default agent
  it lists no agent connection; the choice goes in `profileId` as today; every change of agent
  resets it to "Use my settings". The line under it, word for word, replacing today's for
  another agent: "Use my settings, or a connection of this agent's own." (a folder row with
  connections), "Add a connection for this agent under Settings, Connections." (a folder row with
  none), "This agent uses its own sign-in and settings." (an own row, a folder row off its
  systems, a custom agent).

## Tests

`app/ui/tests/p14-connections/` (`../../src/api` and `../../src/profiles/accountApi` mocked as
`tests/p13-sign-in/` does; Settings through `tests/theme/harness.ts`):

- `form.test.tsx`: `the_agent_select_is_the_first_field` (and focused first);
  `another_agent_offers_one_kind`; `the_hint_names_the_command`;
  `a_missing_companion_is_text_and_disabled`; `reasons_describe_the_select`
  (`aria-describedby`); `saving_sends_the_agent_kind`; `a_saved_agent_is_not_changed`;
  `no_rows_keeps_todays_form`; `each_option_names_its_kind`; `the_kind_line_says_why`;
  `an_own_agent_shows_no_other_fields`; `a_folder_agent_has_no_models`;
  `a_not_installed_row_is_not_in_the_form`; `the_form_mounts_sign_in_on_its_agent`;
  `an_unsaved_folder_agent_says_save_first`.
- `list.test.tsx`: `the_list_names_the_agent`; `an_agent_connection_has_no_make_default`;
  `an_agent_connection_has_no_plan_limits`;
  `a_connection_not_on_this_system_shows_the_line_and_delete`; `own_rows_form_their_group`;
  `a_folder_row_without_a_connection_is_in_the_group`; `no_other_agent_no_group`;
  `each_row_s_sign_in_is_its_own`; `sign_in_somewhere_else_is_always_there`.
- `new-session.test.tsx`: `an_agent_lists_its_connections`;
  `the_default_agent_lists_no_agent_connection`; `the_choice_is_sent_as_profile_id`;
  `an_own_agent_uses_my_settings_only`; `each_agent_s_line_is_the_spec_s`;
  `changing_the_agent_resets_the_profile`.

`app/ui/tests/demo/release131-scenes.test.tsx`: both scenes render with their seeds (`accountRows`,
`ownStatus`, spec DR13) and unmount; `p14-side-by-side` shows four live sessions, one per agent.

## Gate

`cd app/ui && npx vitest run && npx tsc --noEmit`; `cargo xtask check --fast` (the bundle
budget: `ProfileForm` 6, `NewSessionDialog` 4 KiB, `SettingsView` 7 KiB; the first chunk
unchanged).
