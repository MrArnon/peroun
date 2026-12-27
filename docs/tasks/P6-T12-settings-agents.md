---
id: P6-T12
title: "Settings → Agents"
plan: plan-6-other-providers
status: done
depends_on: [P6-T10]
test_commit: 4f3bf33affcc3bba5887904cafd54de0a50a9046
feat_commit: cf13b4b871d943be02da4ebc5d5a2f15f6543715
---

# P6-T12: Settings → Agents

Lane D, after P6-T10. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 1, 2, 8 and 9.
The lazy view where the owner sees which agent programs Peroun found, chooses or adds programs,
checks what an agent offers, drops a consent and reads an agent's sessions.

## Files

- Modify: `app/ui/src/agents/AgentSettings.tsx` (the placeholder), `app/ui/src/agents/agents.css`
- Tests: new `app/ui/tests/agent-settings/**`
- Changelog: `changelog.d/agent-settings.added.md` ("Settings → Agents lists the agent programs
  Peroun found, with the tool that installs each, and adds your own.")

## Behaviour

- **The list.** A section "Agents" after Language servers, loaded with `agentsList()`. First
  "Default agent" with the line "Runs through its own backend, with connection profiles." Then,
  per row: its command as `AgentBadge`, its licence as text ("Licence: MIT"), the found path as
  text or "Not found; install it with" and the hint (the installing tool, such as `npm`) in code
  style; "Choose
  program…" (`agentsPickProgram`), and when a program was chosen its path and "Use the default"
  (`agentsClearProgram`); "Check" (`agentsDescribe`), which shows the name and version, the
  protocol version, "Loads sessions", "Lists sessions", "Resumes sessions", "Takes images" as
  yes or no, and the sign-in methods' names; "Forget" when `consented` (`agentsForget`); "Read
  sessions" when found (`agentsRefreshHistory`), which shows "N sessions" or "This agent does not
  list its sessions". A notice from `AgentList.notice` shows once at the top.
- **Custom agents.** "Add agent…" opens a form (a dialog with the WAI-ARIA dialog pattern): "Name"
  and "Arguments", one per line, both checked as the core checks them (a name of 1 to 100
  characters; at most 32 lines of at most 1,024 characters; no control or hidden formatting
  character in either, as the UI's visible-marks helper finds them), each failure next to its
  field; "Choose program and add" calls `agentsAddCustom(name, args)` (the core then shows its
  file dialog and its confirmation); a `null` answer closes the form and changes nothing; an
  `AgentInfo` adds the row. Each custom row shows its name, its full command in code style,
  "Edit" (the same form, `agentsUpdateCustom`) and "Remove" (`agentsRemoveCustom`, after an
  in-view "Remove <name>?" with "Remove" and "Cancel").
- **States.** Every call disables its button until it answers; an error shows inline under the
  row; the list reloads after each change. All names, paths, hints, descriptions and errors are
  text nodes with visible marks.

## Interfaces

From P6-T02 and P6-T10: the wrappers of `agents/agentsApi.ts` and `agentsList` and
`agentsRefreshHistory` of `api.ts`, `AgentInfo`, `AgentList`,
`AgentDescription`, `HistoryReport`, `AgentBadge`. `AgentSettings` is the default export of
`agents/AgentSettings.tsx`, with no props.

## Tests

`app/ui/tests/agent-settings/`, against mocks of `agents/agentsApi.ts` and `api.ts`:

- `lists_the_default_agent_then_rows_and_custom`: the order and each row's parts.
- `found_paths_and_not_found_hints`: a found path as text; "Not found; install it with" and the
  hint in code style; no package name is ever shown (the mock's hints are tools only).
- `choose_program_and_use_the_default`: the calls and the reload; a `null` pick changes nothing.
- `check_shows_the_description`: every field of a mocked `AgentDescription`.
- `forget_drops_consent`: shown only when consented; calls `agentsForget`.
- `add_custom_sends_name_and_args`: two argument lines become two arguments; empty lines are
  left out; a `null` answer closes the form without a row.
- `custom_args_are_validated_before_sending`: a name of 101 characters, 33 lines, a line of 1,025
  characters, and U+202E in the name or a line: each shows its line and nothing is sent.
- `edit_and_remove_custom`: edit sends the id, name and arguments; remove asks in the view first.
- `read_sessions_reports_the_count`: "N sessions" and the not-listing line.
- `errors_show_inline`: a failed call shows its message under its row and enables its button.
- `commands_are_code_text`: commands, paths and names with `<img>` and U+202E render as text.
- `agent_settings_is_lazy`: the module loads only when Settings shows.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check` (the `AgentSettings` budget).
- [ ] Changelog fragment; commit `feat(P6-T12): …`; review; set this task `done`.
