---
id: P6-T10
title: "Choosing an agent"
plan: plan-6-other-providers
status: done
depends_on: [P6-T02]
test_commit: 5769709a916fe0e262e470b0cb3d6fc41f6b163b
feat_commit: 7ad98fa08929a3d63574f570d85767e0de1bb1de
---

# P6-T10: Choosing an agent

Lane D, first. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 9 and 11. The owner
picks the agent when starting a session, sees which agent each session runs, finds an agent's
listed sessions in the sidebar and resumes them.

## Files

- Modify: `app/ui/src/workspace/{NewSessionDialog,TabStrip,Workspace}.tsx`,
  `app/ui/src/workspace/useFocusedStatus.ts`, `app/ui/src/{StatusBar,SessionSidebar}.tsx`,
  `app/ui/src/workspace/session-menu/SessionMenu.tsx`, `app/ui/src/agents/ListedSession.tsx` (the
  placeholder)
- Create: `app/ui/src/agents/AgentBadge.tsx`, `app/ui/src/agents/agents.css`
- Tests: new `app/ui/tests/agents-choice/**`
- Changelog: `changelog.d/other-agents.added.md` ("Sessions can run any installed agent program
  that speaks the Agent Client Protocol: choose it in the new session dialog; its listed sessions
  appear in the sidebar and resume.")

## Behaviour

- **The dialog.** `NewSessionDialog` loads `agentsList()` with the profiles and shows "Agent"
  above "Connection" as a select: "Default agent" (value `""`), then each `AgentInfo` with
  `found` (rows) or a custom agent, labelled by `name` (a row's command, a custom agent's name),
  then rows without `found`, disabled, labelled "<command> (not found)". The help line: "The
  program this session runs. Settings → Agents lists them." The choice is kept in local storage
  under `peroun.agent` (guarded as `peroun.recentFolders` is) and used next time when it is still
  listed and found. With an agent chosen, "Connection" is disabled, shows "Use my settings" and
  the line "Only the default agent uses connection profiles; this agent uses its own
  configuration", and the permission mode select is disabled, shows the default, with the line
  "This agent offers its own modes in the chat"; a remembered permission mode is kept for the
  default agent. `NewSessionValues` gains `agentId: string | null`; with an agent, its
  `permissionMode` is `""` and its `profileId` `"inherit"`.
- **Starting.** The workspace's start path sends `agentId` in `AgentStartRequest`, and for an agent
  neither `profileId` nor `permissionMode`; every restart path that starts a session again for an
  existing tab (the model and effort carry-over, a resume after the sidecar restarted) sends the
  tab's `agentId` from its `LiveSession`, so an ACP session never restarts as the default agent.
- **Which agent.** `AgentBadge({ agentId, name })` renders the agent's command (or a custom
  agent's name) in code style as text, with `title` "Agent". The status strip shows the badge for
  the focused chat's agent (beside the profile, from `useFocusedStatus`, which gains `agent`); the
  tab's tooltip becomes "<folder> · <agent name>"; the session menu's header names it. The default
  agent shows nothing new. Names come from `agentsList()` (loaded once per window and on Settings
  changes) by `LiveSession.agentId`; an id no longer listed shows the id.
- **The sidebar.** A row whose `agent` is not "claude-code" shows the badge after its title; a
  listed row (`listed: true`) opens the `ListedSessionSlot` in the main pane instead of the
  transcript. `ListedSession({ row, onResume })` shows the title, the folder, the last activity,
  the badge, the line "This agent's history opens by resuming the session" and "Resume", which
  starts a session with `{ cwd: row.cwd, resumeId: row.agentSessionId, agentId: row.agent }` (and
  `initGit: false`) in a chat tab, as the transcript's resume does; when a live session of the
  same agent already has that `agentSessionId` (from `agentList()`), "Resume" focuses its tab
  instead and starts nothing. A failed start shows its line in the panel.
- **No renaming.** The session menu offers "Rename…" neither for a listed row nor for a live ACP
  session (renaming an agent's sessions is not in Plan 6).
- **Refreshing.** The sidebar's menu gains "Refresh agent sessions…", a submenu of the agents
  from `agentsList()` (initial, in `api.ts`) that are found and consented; picking one calls
  `agentsRefreshHistory(id)` and shows "N sessions" or the error in the sidebar's status line.

## Interfaces

From P6-T02: `agentsList`, `agentsRefreshHistory` (both in `api.ts`, initial), `agentStart` with
`agentId`, `LiveSession.agentId`, `SessionRow.{agent,agentSessionId,listed}`, `AgentInfo`,
`AgentList`, the `ListedSessionSlot` props. New:

```ts
// app/ui/src/agents/AgentBadge.tsx
export function AgentBadge(props: { agentId: string; name: string | null }): JSX.Element;
// app/ui/src/workspace/NewSessionDialog.tsx
export type NewSessionValues = { repo: string; permissionMode: string; profileId: string;
  agentId: string | null; worktree: { description: string; ticket: string } | null };
// app/ui/src/workspace/useFocusedStatus.ts
export function useFocusedStatus(…): { profile: string | undefined; agent: string | undefined };
```

## Tests

`app/ui/tests/agents-choice/`, against a mock of `api.ts`:

- `dialog_lists_default_found_custom_and_missing_agents`: the order and labels of the options.
- `missing_agents_are_disabled`: a row without `found` is a disabled option with "(not found)".
- `choice_is_remembered`: a started choice is preselected next time; a choice no longer found is
  not; storage that throws changes nothing.
- `other_agents_disable_the_connection`: the connection select is disabled with its line, and
  enabled again for the default agent.
- `other_agents_disable_the_permission_mode`: with an agent chosen and a remembered mode of
  `plan`, the mode select is disabled with its line; back on the default agent it shows `plan`
  again.
- `start_sends_the_agent_id`: `agentStart` receives `agentId` and neither `profileId` nor
  `permissionMode`, even with a remembered mode; the default agent sends no `agentId`.
- `restart_keeps_the_agent`: the model carry-over restart of an ACP tab sends its `agentId`.
- `status_names_the_agent`: the focused ACP chat shows the badge; a default chat does not.
- `tab_tooltip_names_the_agent`: "<folder> · <name>".
- `sidebar_rows_show_the_badge`: a row of another agent has the badge; a default row has none.
- `listed_rows_open_the_resume_panel`: a listed row opens the panel, never `getTranscript`.
- `resume_starts_the_agent_with_its_session_id`: "Resume" calls `agentStart` with `cwd`, the
  agent session id as `resumeId` and the agent.
- `resume_focuses_an_open_session`: with a live session of that agent and `agentSessionId`,
  "Resume" focuses its tab and `agentStart` is not called.
- `listed_and_acp_sessions_offer_no_rename`: the session menu of a listed row and of a live ACP
  session has no "Rename…"; a default session's still does.
- `refresh_agent_sessions_from_the_menu`: only found and consented agents are listed; picking one
  calls `agentsRefreshHistory` and shows the count.
- `badges_are_code_text`: a name with `<img>` and U+202E renders as text with the visible mark.
- `listed_session_is_lazy`: the panel's module loads only when a listed row opens.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check` (the bundle gate within the plan cap).
- [ ] Changelog fragment; commit `feat(P6-T10): …`; review; set this task `done`.
