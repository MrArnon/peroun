---
id: P4-T10
title: "Viewer shell"
plan: plan-4-viewers
status: todo
depends_on: [P4-T02]
test_commit: null
feat_commit: null
---

# P4-T10: Viewer shell

Lane E. `ViewerView`, the lazy chunk behind `ViewerSlot`, opens the tab's file through the core,
shows the shared header, loads the kind's own lazy view, says every refusal in one fixed line,
and reloads the view when the file changes.

## Files

- Modify: `app/ui/src/viewer/ViewerView.tsx` (the placeholder)
- Create: `app/ui/src/viewer/{viewer.css,useStamp.ts}`, `app/ui/src/viewer/header/**`,
  `app/ui/lazy-chunks.d/ViewerView.json` (`{ "kb": 6 }`)
- Tests: `app/ui/tests/viewer-shell/**`, with `../../src/api` mocked and the kind views mocked
- Changelog: `changelog.d/viewers.added.md` ("A viewer tab shows code, tables, images, PDF,
  Markdown, HTML, notebooks, DOCX and PPTX files read-only, opened from chat links, the Changes
  view or File → Open File….")

## Behaviour

- **Open.** On mount and when `path` changes: `viewerOpen(path)` → `ViewerFile`; the previous id,
  if any, is closed (`viewerClose`). While it runs the view shows "Opening…" in a status region.
- **Header.** A toolbar labelled with the file name: the name; the location (the path relative to
  `cwd` with `/` when inside it, else the absolute path; the full path in the tooltip); the kind
  label (`Code · <languageName>` or `Code`, `Table · CSV`, `Table · Spreadsheet`, `Table ·
  Parquet`, `Image`, `PDF`, `Markdown`, `HTML`, `Notebook`, `Document`, `Slides`, `File`); the size
  (`12 KB`, `3.4 MB`, decimal units); buttons "Open in default app" (`viewerOpenDefault`), "Show in
  folder" (`viewerReveal`), "Quick preview" (`viewerQuickLook`, only when `quickLook`; ⌘Y while the
  view has focus) and "Reload". A failed button call shows its fixed line under the header for 6 s.
- **Body.** `kind` `other`, or `tooLarge`: "This file is not shown here" or "Too large to show
  here", with "Open in default app". Any other kind: `VIEWS[kind]` inside `Suspense` ("Loading…")
  and an error boundary ("This view could not be shown", with Reload), given `file`, `line`,
  `mode`, `cwd`, `visible`, `reloadKey` and `openFile`.
- **Errors.** A refused open shows its message as the body ("Peroun cannot open this file here",
  "The file could not be read", "The file was moved or deleted") with "Open in default app" only
  when an id exists.
- **Stamp.** `useStamp(id, visible)`: while `visible`, `viewerStat(id)` every 2 s and once when
  `visible` turns true; a stamp different from the last one increments `reloadKey`; `null` shows
  "The file was moved or deleted" with "Reload" (the tab closes like any other). No polling while
  hidden; one request at a time.
- **Epoch.** A new `epoch` prop increments `reloadKey` too. "Reload" increments it at once.
- **Unmount.** `viewerClose(id)`; timers cleared.
- Names, paths and messages render as text nodes.

## Interfaces

```ts
// viewer/useStamp.ts
export function useStamp(id: string | null, visible: boolean): { reloadKey: number;
  gone: boolean; bump: () => void };
export const STAMP_EVERY_MS = 2000;
// viewer/header/Header.tsx
export function Header(props: { file: ViewerFile; cwd: string | null; onReload: () => void })
  : JSX.Element;
export function formatSize(bytes: number): string;     // 999 → "999 B", 12_300 → "12 KB"
export function location(path: string, cwd: string | null): string;
```

## Tests

UI, `app/ui/tests/viewer-shell/`, with fake timers where they poll:

- `opens_the_file_and_shows_its_header`: `viewerOpen("/r/src/beta.ts")` answering a code file →
  the toolbar named `beta.ts` holds the name, `src/beta.ts`, `Code · TypeScript` (with
  `languageName` mocked), the size and the four buttons when `quickLook` is true.
- `location_is_relative_inside_the_folder`: `location` with `cwd` `/r` → `src/beta.ts`; outside it
  → the absolute path; Windows `C:\r\src\beta.ts` with `cwd` `C:\r` → `src/beta.ts`.
- `kind_view_is_lazy`: the mocked `VIEWS.table` resolves after a tick; "Loading…" shows first,
  then the view with `file`, `line`, `mode`, `cwd`, `visible`, `reloadKey` and `openFile` props.
- `other_and_too_large_offer_the_default_app`: kind `other` → "This file is not shown here";
  `tooLarge` → "Too large to show here"; both with "Open in default app", which calls
  `viewerOpenDefault(id)`.
- `errors_are_fixed_lines`: a rejected `viewerOpen` shows its message in the body without a
  default-app button; a view that throws shows "This view could not be shown" and Reload.
- `header_buttons_call_the_core`: each button calls its wrapper with the id; ⌘Y calls
  `viewerQuickLook` when offered and nothing otherwise; a rejected call shows its message, gone
  after 6 s.
- `quick_preview_only_when_offered`: `quickLook: false` → no "Quick preview" button.
- `stamp_change_reloads`: `viewerStat` answering a new stamp at the second poll → `reloadKey`
  grows by one; the same stamp → unchanged.
- `epoch_change_reloads`: a new `epoch` prop → `reloadKey` grows; Reload too.
- `gone_file_says_so`: `viewerStat` answering `null` → "The file was moved or deleted".
- `polling_stops_when_hidden`: `visible: false` → no `viewerStat` call for 10 s; turning visible
  calls it once at once.
- `closes_the_id_on_unmount`: unmount → `viewerClose(id)`; a new `path` closes the old id first.
- `names_are_inert`: a file named `<img src=x onerror=alert(1)>.md` shows as text; no `img`
  element exists.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/viewer-shell`; they fail. Commit `test(P4-T10): …`.
- [ ] `useStamp`, `Header`, `ViewerView`, the CSS, the budget file, the changelog fragment.
- [ ] The tests pass; `cargo xtask check` passes; `ViewerView` within 6 KiB.
- [ ] `feat(P4-T10): …`.
