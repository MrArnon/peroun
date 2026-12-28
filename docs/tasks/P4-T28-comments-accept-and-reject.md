---
id: P4-T28
title: "Comments, accept and reject in the code viewer"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 66f368be0e67427ab5fe48599814d3a571067f82
feat_commit: 12a122d4fdb496afd00f708bc01e0aff5852b72e
---

# P4-T28: Comments, accept and reject in the code viewer

Lane J. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 1. Comments on lines in the
file view and both diffs, the review bar and text, Send into a session's message box, Accept with
its marks, Reject and Undo. Tested against mocks of `viewer/viewerApi.ts` and `editor_save`, with
changes and fingerprints from `fixtures/viewers-4b/hunks/`.

## Files

- Modify: `app/ui/src/viewer/code/**` (the gutter's buttons, the hunk headers, the keys, the
  summary line's counts; `CodeView` stays within 18 KiB), `app/ui/src/viewer/review/**` (not
  `limits.ts` or `ReviewSlot.tsx`): `ReviewParts.tsx` (the placeholder), new `CommentBox.tsx`,
  `CommentCard.tsx`, `ReviewBar.tsx`, `reviewText.ts`, `accepts.ts`, `review.css`
- Tests: new `app/ui/tests/code-review/**`
- Changelog: `changelog.d/viewers-review-comments.added.md` ("Comments on lines in the code viewer
  go into a session's message box with the lines they name.")

## Behaviour

As the spec's Section 1 says, with these exact parts:

- `reviewText(path, cwd, comments)` (pure, in `reviewText.ts`): the header `Review of <relative>:`,
  then per comment in line order a blank line, the mention (`@<relative>#L<a>-<b>`, `#L<a>` for one
  line, followed by a space and `(removed lines, as in the last commit)` for removed lines), up to
  `QUOTED_LINES_MAX` quoted lines `> <text>` (each cut at `QUOTED_LINE_MAX` characters with `…`),
  `> …` if more, then the comment's text. The relative path is from the chosen session's `cwd`
  (the file's absolute path when it is outside it); the mention is written by the message box's
  `mentionText` rule (P3-T29), imported from `chat/mentions/mentionToken.ts`, and the range follows
  it outside the quotes (`@"src/a b.ts"#L12-14`), the form P4-S2's E11 ruled (the agent's
  documentation writes `@src/auth.ts#L1-99`; the quoted form is undocumented, and the quoted lines
  carry the meaning). Over
  `REVIEW_TEXT_MAX` bytes, Send and Copy are disabled with "Too long to send at once".
- A comment holds `{ id, side: "new" | "old", from, to, text, quoted: string[] }`; `quoted` is
  taken when it is added; after a reload, a comment whose lines no longer hold `quoted` shows "The
  lines changed".
- The slot's `sendToSession` and `reviewSessions` props come from `SessionLinksContext` (P4-T21;
  `OpenFile` is unchanged), and `agentBusy` is the tab's existing prop (P4-S2 M1).
- The review bar's menu calls `reviewSessions(file.path)`; choosing one calls
  `sendToSession(key, reviewText(..))` and clears the comments. Copy writes the same text with the
  clipboard API.
- Closing a tab with comments: `guard` sets a check the tab's close awaits (P4-T21 wires it into
  the workspace's close path, as Plan 5's unsaved check is), which asks in an in-app dialog
  "Discard N comments?" with "Cancel" first and focused.
- A change is one run of the whole-file hunk, not the hunk: `Hunk.changes` (P4-T21 adds it to the
  type the core sends, filled by `peroun_git::hunks::changes`) lists the runs that `model.ts`'s
  `runs()` finds, in order, so the UI never hashes. `runs()` is exported for the check below, its
  rule unchanged. The Accept and Reject buttons sit on each run: at its first line's gutter in the
  file view, in the run's header row in the inline diff and on the run in the side-by-side diff.
- Accept: `accepts.ts` keeps `Map<repoPath + "\0" + path, Set<fingerprint>>` for the window, keyed
  on `Change.fingerprint`. Accepted runs get the class `accepted` (tints at half strength, a check
  in the gutter, hidden text "accepted"); the summary line counts them ("2 of 5 accepted" counts
  runs); "Accept all"; "Undo accept".
- Reject: `viewerChangeRevert(id, cwd, { oldStart, newStart, fingerprint }, baseHash)` with the
  slot's `baseHash` (the `TextContent.hash` of the text the view shows, never fetched at Reject
  time); `reverted` reloads and shows "Change rejected" with "Undo" (keeping `before` and `base`
  for the tab); Undo calls `editorSave(id, before, base.hash, ends)` (Plan 5's wrapper) with the
  slot's `ends` and reloads; `moved` and `changed` show their lines and reload; `refused` shows its
  line (a read-only or lossy file answers it with the editor's fixed line, so the UI holds no
  read-only reason of its own). Reject is disabled with its reason while `agentBusy`, while
  `editing` with unsaved text, or while `baseHash` is `null`.
- Keys, on a focused line in the gutter: C comment, A accept, R reject (the change at the line);
  F7 and Shift+F7 unchanged. Every key has its button.
- `ReviewParts` (lazy) holds the box, cards, bar and text; the gutter buttons in `CodeView` load
  it on first use through `ReviewSlot`.

## Interfaces

Copied verbatim from P4-T21:

```ts
// viewer/openFile.ts (OpenFile is unchanged)
type SessionLinks = { sendToSession(sessionKey: string, text: string): void;
  reviewSessions(path: string): ReviewSession[] };
export const SessionLinksContext: React.Context<SessionLinks | null>;
type ReviewSession = { key: string; title: string; agentName: string; cwd: string };
export const viewerChangeRevert = (id: string, cwd: string, change: ChangeRef, baseHash: string) =>
  invoke<RevertOutcome>("viewer_change_revert", { id, cwd, change, baseHash });
// api.ts: TextContent gains `hash: string` (hex SHA-256 of the bytes read, as EditBase.hash)
type ReviewSlotProps = { file: ViewerFile; cwd: string | null; model: ChangeModel | null;
  lines: string[]; mode: "file" | "inline" | "side"; agentBusy: boolean; editing: boolean;
  baseHash: string | null; ends: "lf" | "crlf";
  sendToSession: SessionLinks["sendToSession"]; reviewSessions: SessionLinks["reviewSessions"];
  onReload: () => void;
  // the tab's close asks `ask` first when one is set
  guard: (ask: (() => Promise<boolean>) | null) => void };
```

Lane J's own, for `runs_match_the_core` (the rule unchanged, now exported):

```ts
// viewer/code/changes/model.ts
export type Run = { start: number; dels: Marked[]; adds: Marked[]; end: number };
export function runs(lines: Marked[]): Run[];   // Marked from changes/wordPairs.ts
```

`ChangeRef`, `RevertOutcome` and `EditBase` are the spec's and Plan 5's types; `Hunk` gains
`changes: Change[]` (P4-T21); `COMMENTS_MAX`, `COMMENT_MAX_CHARS`, `QUOTED_LINES_MAX`,
`QUOTED_LINE_MAX` and `REVIEW_TEXT_MAX` are in `viewer/review/limits.ts`.

## Tests

With mocks of `viewerChangeRevert`, `editorSave`, `sendToSession` and `reviewSessions`, and the
hunk fixtures:

- `comment_on_a_line_and_a_range`: the gutter button, Shift+click and C; Add and ⌘Enter/Ctrl+Enter;
  Cancel and Escape; the card with Edit and Delete; the gutter mark.
- `comment_on_removed_lines`: on a red row and on the old side of the side-by-side diff; the old
  line numbers.
- `comments_in_both_diffs`: inline and side by side keep one list.
- `review_text_has_its_shape`: the spec's example, byte for byte, from its comments.
- `mentions_are_written_as_the_message_box_writes_them`: a path with a space (`@"src/a b.ts"#L12-14`,
  the range outside the quotes), one starting with `-`, a file outside the session's folder
  (absolute).
- `quotes_are_capped`: 11 lines quote 10 and `> …`; a 501-character line is cut.
- `review_limits_hold`: the 50th comment is taken, the 51st not ("At most 50 comments"); 4,000
  characters taken, 4,001 not; a text over `REVIEW_TEXT_MAX` disables Send and Copy.
- `session_menu_lists_folder_sessions`: the menu shows `reviewSessions`'s answer in order.
- `send_fills_the_draft_and_sends_nothing`: `sendToSession` once with the text; the comments clear;
  no agent wrapper is called.
- `no_session_offers_copy`: the line and Copy (clipboard mock).
- `changed_lines_are_marked`: after a reload with other text at a comment's lines.
- `closing_with_comments_asks`: the guard's dialog; Cancel keeps the tab, Discard closes.
- `accept_marks_and_counts` (the fixture of three changes in one whole-file hunk: accepting the
  second marks only it, "1 of 3 accepted"), `accept_all`, `accepts_follow_fingerprints` (a change
  with a new fingerprint after a reload is not accepted; the others stay accepted).
- `runs_match_the_core`: for every fixture hunk, `runs()`'s runs (first line index, removed and
  added counts) equal the fixture's recorded `changes`.
- `reject_calls_the_core_and_reloads`: Reject on the second run sends that run's exact `ChangeRef`
  and the slot's `baseHash`; the reload; the line.
- `undo_writes_back_by_hash`: Undo calls `editorSave` with `before`, the answered base and the
  slot's `ends` (`"crlf"` for a CRLF fixture).
- `refused_shows_the_core_line`: a `refused` answer (the editor's read-only line) shows that line.
- `reject_is_off_during_a_turn_and_with_edits`: each reason as the disabled button's tooltip;
  with `baseHash` `null` Reject is disabled.
- `moved_and_changed_answers_reload`.
- `review_keys`: C, A, R on a focused line; none when a text field has focus.
- `review_controls_are_named`: "Accept change at lines 12 to 14", the form's label, the list.
- `review_parts_are_lazy`: a code view without a comment or accept loads no `ReviewParts` chunk.

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T28)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (the chunk budgets).
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
