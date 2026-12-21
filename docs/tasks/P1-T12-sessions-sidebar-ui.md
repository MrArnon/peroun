---
id: P1-T12
title: "Sessions sidebar UI"
plan: plan-1-foundation
status: in-progress
depends_on: [P1-T11]
test_commit: 4207b0b
feat_commit: null
---

# P1-T12: Sessions sidebar UI

**Files:** `app/ui/src/{api.ts,SessionSidebar.tsx,StatusBar.tsx}`; Test:
`app/ui/tests/SessionSidebar.test.tsx`

**Interfaces:** `api.ts` exports `listSessions(q)`, `searchSessions(text, limit)`,
`sessionChildren(id)`, `indexStatus()`, `onIndexUpdated(cb): () => void` (types mirror P1-T11,
camelCase). `<SessionSidebar onSelect={(id: string) => void} />`, `<StatusBar />`.

**Behaviour:** groups by repo label (last segment of `cwd`; `"(no folder)"` when null), groups by
newest session, sessions newest first. Subagents collapsed with a count; expanding calls
`sessionChildren`. Search debounced 150 ms → `searchSessions(text, 50)`; subagent hits show "in
subagent". Clearing search restores the list. Re-fetch on `onIndexUpdated`. Arrow keys move, Enter
selects. Status bar: "Indexing n/N" while indexing, else "N sessions".

**Tests** (mock `../src/api`, fake timers): `groups_by_repo_newest_first`, `no_folder_label`,
`expand_subagents_calls_children`, `search_debounced_150ms`, `subagent_hit_badge`,
`clear_search_restores_list`, `refetch_on_index_updated`, `keyboard_select`,
`status_bar_indexing_and_idle`.

- [ ] Blind-test protocol → green → check → task file done.
