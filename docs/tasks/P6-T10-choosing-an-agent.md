---
id: P6-T10
title: "Choosing an agent"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T02]
test_commit: null
feat_commit: null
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
  configuration". `NewSessionValues` gains `agentId: string | null`.
- **Starting.** The workspace's start path sends `agentId` in `AgentStartRequest` (and no
  `profileId` for an agent); every restart path that starts a session again for an existing tab
  (the model and effort carry-over, a resume after the sidecar restarted) sends the tab's
  `agentId` from its `LiveSession`, so an ACP session never restarts as the default agent.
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
  `initGit: false`) in a chat tab, as the transcript's resume does. A failed start shows its line
  in the panel.
- **Refreshing.** The sidebar's menu gains "Refresh agent sessions…", a submenu of the agents
  from `agentsList()` that are found and consented; picking one calls
  `agentsRefreshHistory(id)` and shows "N sessions" or the error in the sidebar's status line.

## Interfaces

From P6-T02: `agentsList`, `agentsRefreshHistory` (`agents/agentsApi.ts`), `agentStart` with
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

`app/ui/tests/agents-choice/`, against mocks of `api.ts` and `agents/agentsApi.ts`:

- `dialog_lists_default_found_custom_and_missing_agents`: the order and labels of the options.
- `missing_agents_are_disabled`: a row without `found` is a disabled option with "(not found)".
- `choice_is_remembered`: a started choice is preselected next time; a choice no longer found is
  not; storage that throws changes nothing.
- `other_agents_disable_the_connection`: the connection select is disabled with its line, and
  enabled again for the default agent.
- `start_sends_the_agent_id`: `agentStart` receives `agentId` and no `profileId`; the default
  agent sends no `agentId`.
- `restart_keeps_the_agent`: the model carry-over restart of an ACP tab sends its `agentId`.
- `status_names_the_agent`: the focused ACP chat shows the badge; a default chat does not.
- `tab_tooltip_names_the_agent`: "<folder> · <name>".
- `sidebar_rows_show_the_badge`: a row of another agent has the badge; a default row has none.
- `listed_rows_open_the_resume_panel`: a listed row opens the panel, never `getTranscript`.
- `resume_starts_the_agent_with_its_session_id`: "Resume" calls `agentStart` with `cwd`, the
  agent session id as `resumeId` and the agent.
- `refresh_agent_sessions_from_the_menu`: only found and consented agents are listed; picking one
  calls `agentsRefreshHistory` and shows the count.
- `badges_are_code_text`: a name with `<img>` and U+202E renders as text with the visible mark.
- `listed_session_is_lazy`: the panel's module loads only when a listed row opens.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check` (the bundle gate within the plan cap).
- [ ] Changelog fragment; commit `feat(P6-T10): …`; review; set this task `done`.
