---
id: P3-T28
title: "Attachments in the message box"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: 23508c8d3384e642cb58ba8994036305e4032002
feat_commit: 80363120e21adc32dfe40cb6173be2b4f9d84975
---

# P3-T28: Attachments in the message box

Lane E, first. Paste, drop or pick images and files; each shows as a chip; images open a preview.
The UI works against the API of P3-T19 (mocked in tests; the core lands in P3-T23).

## Files

- Modify: `app/ui/src/chat/Composer.tsx`
- Create: `app/ui/src/chat/attachments/{pending.ts,AttachmentChips.tsx,useFileDrop.ts,
  readImage.ts,PreviewSlot.tsx,ImagePreview.tsx}`, `app/ui/src/chat/composer-extras.css`,
  `app/ui/lazy-chunks.d/ImagePreview.json` (`{ "kb": 3 }`)
- Tests: `app/ui/tests/composer/attachments.test.tsx`, `app/ui/tests/composer/drop.test.tsx`,
  `app/ui/tests/composer/preview.test.tsx`
- Changelog: `changelog.d/attachments.added.md`

## Behaviour

- **Pending attachments** are kept per session key in `pending.ts`, outside React, so a remounted
  composer (a tab moved to another pane) shows the same chips. They clear on send and when the
  composer turns `disabled` (the session closed).
- **Attach button:** "Attach files" (paperclip glyph, `title` "Attach files"), before the mode
  pill. It calls `attachmentPick(sessionKey)` and adds what comes back.
- **Paste:** when the paste's `clipboardData.files` holds files, the default paste is prevented and
  each file is read as base64 (no `data:` prefix) and sent with `attachmentAddImage(sessionKey,
  file.type, data, file.name)`; text in the same paste is not inserted. A paste without files is a
  normal text paste.
- **Drop:** the composer listens to the webview's native drag-and-drop events
  (`getCurrentWebview().onDragDropEvent`). Positions are physical pixels, divided by
  `window.devicePixelRatio` before they are compared with the message box's rectangle. While files
  are over the box it carries `data-dropping="true"` (an outline in the focus colour); a drop inside
  calls `attachmentAddPaths(sessionKey, paths)`; a drop outside does nothing; `leave` and `drop`
  clear the outline. Each composer handles only drops on its own box.
- **Ten a message:** when an add would pass 10 pending attachments, the first ones that fit are kept,
  the rest are removed with `attachmentRemove`, and the status line says "Up to 10 attachments a
  message."
- **Chips:** a list labelled "Attachments" above the text area. An image chip: a 32 px thumbnail
  (`previewDataUrl`, `alt=""`), its name as a button "Preview <name>", and its size ("830 KB",
  "2.4 MB"). A file or folder chip: the file or folder glyph and its name. Each chip has an icon
  button "Remove <name>", which calls `attachmentRemove` and drops the chip at once. Long names are
  cut with an ellipsis and keep a `title`.
- **Preview:** "Preview <name>" opens a modal dialog (lazy chunk `ImagePreview`, loaded on first
  use) labelled "Image preview": the image fitted to 80% of the window (`alt` its name), its name,
  size and "W × H pixels", and a Close button. Escape and Close return focus to the chip's button;
  Tab stays inside the dialog.
- **Refusals:** a rejected call whose message is one of the core's phrases (P3-T23's table) shows
  that phrase in a polite status line under the box (mounted empty); any other rejection shows
  "Could not attach that." The next successful add or a send clears the line.
- **Send:** enabled when the text or the chips are not empty. `onSend({ text, attachments })` with
  the pending attachments in their order; the chips clear.
- All names render as text. New styles use existing tokens only; reduced motion means no
  transition on the outline.
- Initial JS grows by at most 0.8 KiB; `ImagePreview` stays within 3 KiB.

## Interfaces

```ts
// app/ui/src/chat/attachments/pending.ts
export function pendingAttachments(key: string): Attachment[];
export function setPendingAttachments(key: string, list: Attachment[]): void;
export function clearPendingAttachments(key: string): void;
export function usePendingAttachments(key: string): [Attachment[], (l: Attachment[]) => void];
export const MAX_ATTACHMENTS = 10;
// readImage.ts
export function readAsBase64(file: Blob): Promise<string>;
export function formatBytes(n: number): string;   // "830 KB", "2.4 MB", "12 B"
// useFileDrop.ts
export function useFileDrop(box: RefObject<HTMLElement | null>,
  onDrop: (paths: string[]) => void): boolean;    // true while files are over the box
```

## Tests

UI, with `../../src/api` mocked (`attachmentPick`, `attachmentAddImage`, `attachmentAddPaths`,
`attachmentRemove`) and `@tauri-apps/api/webview` mocked so the test holds the drag-and-drop
callback. `Composer` is rendered alone with `sessionKey="s-1"`.

`app/ui/tests/composer/attachments.test.tsx`:

- `attach_button_adds_picked_files`: "Attach files" → `attachmentPick("s-1")`; the two returned
  attachments show as chips.
- `paste_of_an_image_attaches_it`: a paste with one PNG file `alpha.png` → `attachmentAddImage("s-1",
  "image/png", <base64 of its bytes>, "alpha.png")`; the text area's value is unchanged.
- `paste_of_text_stays_text`: a paste without files is not prevented.
- `chips_show_names_thumbnails_and_remove`: an image chip has an `img` with the preview URL and the
  button "Preview alpha.png" and "830 KB"; a folder chip has its name; "Remove alpha.png" calls
  `attachmentRemove("s-1", <id>)` and the chip goes.
- `refusals_are_announced`: `attachmentAddImage` rejects "Images up to 5 MB." → the status line
  says it; a rejection "boom /secret/path" → "Could not attach that."; the next success clears it.
- `ten_attachments_a_message`: 9 pending, a pick returns 3 → 10 chips; `attachmentRemove` for the
  2 extra; the status line says "Up to 10 attachments a message."
- `send_carries_attachments_and_clears`: with chips and empty text, Send is enabled; pressing it
  calls `onSend({ text: "", attachments: [<both>] })` and the chips go.
- `chips_survive_a_remount`: unmount and render again with the same key → the chips are back; a
  different key shows none.
- `closed_session_clears_chips`: re-rendering with `disabled` clears the chips.
- `names_are_inert`: a chip named `<b>x</b>` shows that text and no `b` element.
- `helpers`: `formatBytes(12)` "12 B", `(849_920)` "830 KB", `(2_516_582)` "2.4 MB";
  `readAsBase64` of a 3-byte blob gives its base64.

`app/ui/tests/composer/drop.test.tsx`:

- `drop_inside_the_box_attaches`: with the box at (100, 100)–(500, 200) and a device pixel ratio
  of 2, a drop at physical (600, 300) → `attachmentAddPaths("s-1", paths)`.
- `drop_outside_does_nothing`: physical (100, 100) → no call.
- `outline_while_files_are_over`: `over` inside → `data-dropping="true"`; `leave` → gone.
- `only_the_box_under_the_drop_takes_it`: two composers for `s-1` and `s-2` → only the one under
  the point calls.
- `listener_is_removed_on_unmount`: the unlisten function is called.

`app/ui/tests/composer/preview.test.tsx`:

- `preview_opens_and_returns_focus`: "Preview alpha.png" → a dialog "Image preview" (found after
  the lazy load) with the image, its name, size and "4 × 5 pixels"; Escape closes it and focus is
  on the button again.
- `focus_stays_in_the_preview`: Tab and Shift+Tab from Close stay in the dialog.
- `preview_is_lazy`: `Composer.tsx` and `AttachmentChips.tsx` do not import `ImagePreview`
  statically (read as text).

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/composer`; they fail. Commit
  `test(P3-T28): …`.
- [ ] `pending.ts`, `readImage.ts`, `useFileDrop.ts`; the chips; the attach button, paste and drop
  in the composer; the lazy preview and its budget file.
- [ ] The tests pass; `npm run --workspace app/ui typecheck`; `cargo xtask check` (bundle gate:
  record the initial size before and after).
- [ ] Changelog fragment ("Paste, drop or attach images and files in the message box. Each shows
  as a chip; images open a preview.") and `feat(P3-T28): …`.
