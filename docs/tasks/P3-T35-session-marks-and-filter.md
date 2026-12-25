---
id: P3-T35
title: "Session marks and filter"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: d48afd79d0e3f93d4e0d62af75a6f1811cd8b60e
feat_commit: 42270396bc32cd53a8438dc157c390946722f174
---

# P3-T35: Session marks and filter

Lane H. Rename, pin, archive and mark sessions unread from a row's menu; filter the history list by
status. Marks are Peroun's own, kept in the webview's storage.

## Files

- Modify: `app/ui/src/SessionSidebar.tsx`, `app/ui/src/grouping.ts`,
  `app/ui/src/workspace/LiveSessions.tsx`
- Create: `app/ui/src/workspace/sessionMeta.ts`,
  `app/ui/src/workspace/session-menu/{SessionMenuSlot.tsx,SessionMenu.tsx,RenameDialog.tsx,
  session-menu.css}`, `app/ui/lazy-chunks.d/SessionMenu.json` (`{ "kb": 4 }`)
- Tests: `app/ui/tests/session-marks/meta-store.test.ts`,
  `app/ui/tests/session-marks/row-menu.test.tsx`, `app/ui/tests/session-marks/filter.test.tsx`
- Changelog: `changelog.d/session-marks.added.md`

## Behaviour

- **Store** (`sessionMeta.ts`): marks per agent session id under `localStorage`
  `peroun.sessionMeta`, as `{ version: 1, sessions: { <id>: { name?, pinned?, archived?, unread?,
  at } } }`; `at` is the time of the last change. An entry with no mark left is removed. Over 5,000
  entries, the oldest unpinned ones go first. Names are cleaned (control and bidi characters
  removed, whitespace collapsed, trimmed) and cut at 120 characters; an empty name removes the
  name. Storage that cannot be read gives no marks; a failed write keeps the marks in memory for
  the run. Subscribers (and other windows, through the `storage` event) see each change.
- **Row menu:** a history row, and a Live row whose session id is known, opens the menu on
  right-click, Shift+F10 or the context-menu key (lazy chunk `SessionMenu`, at the pointer or
  under the row): "Rename…", "Pin" or "Unpin", "Mark as unread" or "Mark as read", "Archive" or
  "Unarchive". It is a WAI-ARIA menu; Escape and a choice return focus to the row.
- **Rename:** "Rename…" opens a dialog "Rename session" with a field "Session name" holding the
  current name, the hint "Leave empty to use the agent's title.", and "Save" and "Cancel"; Enter
  saves, Escape cancels, focus returns to the row.
- **Names everywhere in the sidebar:** a row shows its custom name, else the agent's title; the
  Live row shows the custom name, else its folder's name. `displayName(id, fallback)` is the one
  rule, and P3-T37 uses it for tabs.
- **Pinned:** pinned sessions appear in a "Pinned" group above the repository groups (and not in
  their repository group), newest first; the group is never collapsed by default.
- **Unread:** an unread row shows the unread glyph and has "Unread" in its description, and its
  title is bold. Picking a row (opening its transcript) marks it read. `markUnread` and `markRead`
  are exported for the workspace (P3-T37).
- **Archived:** archived sessions are left out of the list and its groups, unless the filter is
  "Archived", which lists only them.
- **Filter:** a menu button "Filter: All" beside the search field, with radio items All, Needs
  you, Running, Unread, Pinned, Archived. Needs you and Running keep the rows whose id has that
  state in the `liveStates` prop (P3-T19); the others use the marks. The button names the active
  filter ("Filter: Unread"); a filter with no rows shows "No sessions match this filter." The
  choice is kept in `localStorage` `peroun.sessionFilter`.
- **Search:** besides the index's hits, loaded rows whose custom name contains the query
  (ignoring case) are shown after them, each once.
- Everything renders as text. Initial JS grows by at most 0.7 KiB; `SessionMenu` stays within
  4 KiB.

## Interfaces

```ts
// app/ui/src/workspace/sessionMeta.ts
export type SessionMarks = { name?: string; pinned?: boolean; archived?: boolean;
  unread?: boolean; at: number };
export const META_KEY = "peroun.sessionMeta";
export const MAX_MARKED = 5000;
export const MAX_NAME = 120;
export function sessionMarks(id: string): SessionMarks | undefined;
export function setSessionMarks(id: string,
  patch: Partial<Omit<SessionMarks, "at">>): void;
export function useSessionMarks(): Readonly<Record<string, SessionMarks>>;
export function displayName(id: string | null | undefined, fallback: string): string;
export function markUnread(id: string): void;
export function markRead(id: string): void;
export function cleanName(name: string): string;
export type SessionFilter = "all" | "needsYou" | "running" | "unread" | "pinned" | "archived";
// app/ui/src/grouping.ts: groupSessions gains an optional pinned id set and puts those rows
// in a first group labelled "Pinned".
```

## Tests

`app/ui/tests/session-marks/meta-store.test.ts`:

- `marks_round_trip`: `setSessionMarks("id-1", { pinned: true, name: "Alpha work" })` → stored
  under `peroun.sessionMeta` with version 1; `sessionMarks` gives both and an `at`.
- `empty_entries_are_removed`: unpinning the only mark removes the entry.
- `names_are_cleaned_and_cut`: `" a\u202Eb\n  c "` → `"ab c"`; 200 characters → 120; `""` removes
  the name.
- `oldest_unpinned_go_first`: 5,001 entries, the oldest pinned → the oldest unpinned is dropped.
- `storage_failures_keep_memory`: `setItem` throws → marks still read back in this run; a stored
  value that is not JSON reads as no marks.
- `display_name_rule`: a custom name wins; else the fallback; `null` id → the fallback.
- `subscribers_and_other_windows`: a subscriber sees a change; a `storage` event for the key
  refreshes `useSessionMarks`.

`app/ui/tests/session-marks/row-menu.test.tsx`, rendering `SessionSidebar` and `LiveSessions` with
`listSessions` mocked:

- `context_menu_opens_on_a_row`: right-click on a row → a menu (after the lazy load) with
  "Rename…", "Pin", "Mark as unread", "Archive"; Shift+F10 and the ContextMenu key on a focused
  row open it too; Escape returns focus to the row.
- `pin_moves_the_row_to_pinned`: "Pin" → a "Pinned" group first holding the row; the repository
  group no longer holds it; the menu then says "Unpin".
- `rename_shows_everywhere`: "Rename…" → a dialog "Rename session"; typing "Alpha work" and Enter
  → the row and the Live row of that session show "Alpha work"; renaming to empty restores the
  agent's title.
- `unread_is_shown_and_cleared`: "Mark as unread" → the unread glyph, bold title and "Unread" in
  the description; picking the row clears it.
- `archive_hides_the_row`: "Archive" → the row is gone from the list.
- `live_rows_without_an_id_have_no_menu`: a Live row whose `agentSessionId` is null opens no menu.
- `names_are_inert`: a name `<b>x</b>` shows as text.

`app/ui/tests/session-marks/filter.test.tsx`:

- `filter_menu_lists_choices`: "Filter: All" opens radio items All, Needs you, Running, Unread,
  Pinned, Archived.
- `filters_by_marks`: Unread, Pinned and Archived each show only the matching rows; Archived shows
  archived rows only.
- `filters_by_live_state`: `liveStates` `{ "id-2": "needsYou" }` → Needs you shows only `id-2`.
- `empty_filter_says_so`: no match → "No sessions match this filter."
- `filter_is_kept`: the choice is stored in `peroun.sessionFilter` and restored on mount.
- `search_matches_custom_names`: a query "alpha" → index hits, then the row named "Alpha work"
  that the index did not return, once.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/session-marks`; they fail. Commit
  `test(P3-T35): …`.
- [ ] `sessionMeta.ts`; the pinned group; the lazy menu and rename dialog; the rows, the filter and
  search.
- [ ] The tests pass, and the existing sidebar tests; `npm run --workspace app/ui typecheck`;
  `cargo xtask check` (record the initial size and the chunk's).
- [ ] Changelog fragment ("Rename, pin, archive and mark sessions unread from a row's menu, and
  filter the list by status.") and `feat(P3-T35): …`.
