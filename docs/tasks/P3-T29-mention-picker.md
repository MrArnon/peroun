---
id: P3-T29
title: "Mention picker"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T28]
test_commit: b61eff780eed61474792ca09b007fd256ab3b63c
feat_commit: 4e9638b23e76d2e8c972d1a035e0761b9e2aea41
---

# P3-T29: Mention picker

Lane E, second. Typing `@` in the message box opens a quick picker over the session's folder,
fed by the core's git-aware list (P3-T25; mocked in tests).

## Files

- Modify: `app/ui/src/chat/Composer.tsx`, `app/ui/src/chat/composer-extras.css`
- Create: `app/ui/src/chat/mentions/{mentionToken.ts,useMentions.ts,MentionList.tsx}`
- Tests: `app/ui/tests/composer/mention-token.test.ts`, `app/ui/tests/composer/mentions.test.tsx`
- Changelog: `changelog.d/mentions.added.md`

## Shapes

From P3-S2 K6 (`docs/spikes/s5-composer-probe.md`): the agent expands `@path` into the file's
content and `@folder/` into its listing. For a path with whitespace it resolves only double
quotes, `@"dir with space/gamma.txt"` and `@"dir with space/"`; single quotes, backslash escapes
and a bare path with spaces stay plain text. `@file#2-3` reads those lines, which a user may type.

## Behaviour

- **The token:** the text from an `@` to the caret, where the `@` is at the start of the text or
  right after whitespace, and nothing between them is whitespace or another `@`. Its query is what
  follows the `@`. No token, no picker.
- **Fetching:** with a `cwd`, each token change asks `workspaceFiles(cwd, query, 50)` after 60 ms
  without typing; only the newest request's answer is shown. Without a `cwd`, or when the call
  rejects, the picker stays closed and nothing is said (typing `@` in prose must not nag).
- **The list:** a listbox "Files and folders" above the box, where the slash list sits, with one
  option per match: a file or folder glyph and the path (folders end in `/`). When the answer is
  `truncated`, a last line, not an option, says "More match; keep typing." An empty answer closes
  the picker.
- **Keys:** ArrowDown and ArrowUp move (wrapping); Enter or Tab insert the active match; Escape
  closes the picker until the token changes; a pointer press inserts that match. The text area
  keeps focus throughout and carries `aria-controls`, `aria-expanded` and `aria-activedescendant`
  for the open list, as for slash commands. The slash list and the picker are never open together.
- **Inserting:** the token is replaced by `@<path>` (a folder `@<path>/`), followed by a space
  unless the next character already is whitespace; a path holding whitespace is written
  `@"<path>"` (a folder `@"<path>/"`); the caret lands after that space.
- Paths render as text. Initial JS grows by at most 0.7 KiB.

## Interfaces

```ts
// app/ui/src/chat/mentions/mentionToken.ts
export type MentionToken = { start: number; end: number; query: string };
export function mentionAt(text: string, caret: number): MentionToken | null;
export function mentionText(m: FileMatch): string;          // "@src/a.ts", "@src/", '@"a b/c"'
export function insertMention(text: string, token: MentionToken, m: FileMatch):
  { text: string; caret: number };
// app/ui/src/chat/mentions/useMentions.ts
export const MENTION_DEBOUNCE_MS = 60;
export function useMentions(cwd: string | undefined, token: MentionToken | null):
  { matches: FileMatch[]; truncated: boolean };
```

## Tests

`app/ui/tests/composer/mention-token.test.ts`:

- `token_at_start_or_after_space`: `"@sr"` caret 3 → `{ start: 0, end: 3, query: "sr" }`;
  `"see @a"` → start 4; `"mail a@b"` → `null`; `"@a b"` caret 4 → `null`; `"@a@b"` → `null`.
- `mention_text`: a file, a folder and a path with a space give `@src/a.ts`, `@src/`,
  `@"dir with space/g.txt"`.
- `insert_replaces_the_token`: `"see @sr please"` with the token at 4–7 and `src/alpha.ts` →
  `"see @src/alpha.ts please"` with the caret after that space; `"@sr"` → `"@src/alpha.ts "` with
  the caret at the end.

`app/ui/tests/composer/mentions.test.tsx`, with `workspaceFiles` mocked and fake timers:

- `typing_at_asks_the_core`: typing `@al` with `cwd="/repo"` → one call `("/repo", "al", 50)`
  after 60 ms, not one per key.
- `matches_show_as_options`: two files and a folder → three options in "Files and folders", the
  folder ending in `/`.
- `keys_move_and_insert`: ArrowDown twice wraps; Enter inserts the active path; Tab does the same.
- `escape_closes_until_the_token_changes`: Escape closes; typing another letter opens it again.
- `pointer_inserts`: pressing an option inserts it and keeps focus in the text area.
- `stale_answers_are_ignored`: the answer for `@a` arriving after the one for `@al` is not shown.
- `no_cwd_or_failure_stays_quiet`: without `cwd`, or when the call rejects, no list and no status
  text.
- `truncated_answer_says_more`: `truncated: true` → "More match; keep typing." outside the options.
- `combobox_attributes`: while open the text area has `aria-expanded="true"` and an
  `aria-activedescendant` naming the active option.
- `slash_and_mentions_never_both_open`: `/` alone shows the slash list only.
- `paths_are_inert`: a path `<i>x</i>.md` shows as text.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/composer/mention`; they fail. Commit
  `test(P3-T29): …`.
- [ ] `mentionToken.ts`, `useMentions.ts`, `MentionList.tsx`; the composer's keys and attributes.
- [ ] The tests pass, and P3-T28's; `npm run --workspace app/ui typecheck`; `cargo xtask check`.
- [ ] Changelog fragment ("Type @ in the message box to mention a file or folder of the session's
  folder.") and `feat(P3-T29): …`.
