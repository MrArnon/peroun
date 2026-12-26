---
id: P4-T17
title: "Notebooks"
plan: plan-4-viewers
status: done
depends_on: [P4-T16]
test_commit: 1708a5f023ed47505576d4a0369e14e049d8a1e8
feat_commit: bc4bdd96401ca51c1e6536d06cd0233e0708e1e5
---

# P4-T17: Notebooks

Lane J, second. The lazy `NotebookView` shows the core's notebook model: cells in order with their
labels, Markdown with attachments, code highlighted in the notebook's language, and every output
kind, HTML only in the sandboxed frame.

## Files

- Modify: `app/ui/src/viewer/notebook/NotebookView.tsx` (the placeholder)
- Create: `app/ui/src/viewer/notebook/{Cell.tsx,Output.tsx,notebook.css}`,
  `app/ui/lazy-chunks.d/NotebookView.json` (`{ "kb": 6 }`)
- Uses (unchanged): `app/ui/src/viewer/markdown/MarkdownBody.tsx` with its `attachments` prop and
  `app/ui/src/viewer/frame/SandboxFrame.tsx` (P4-T16)
- Tests: `app/ui/tests/notebook-viewer/**`, with `../../src/viewer/viewerApi` and `CodeBlock`
  mocked and the virtual list through `tests/helpers/virtuoso.tsx`
- Changelog: `changelog.d/notebook-viewer.added.md` ("Notebooks show their cells and outputs,
  without running anything.")

## Behaviour

- `notebookRead(file.id)` on mount and on each `reloadKey`; a refusal shows its message.
- Cells in the chat's `Virtuoso` list (variable heights; props `totalCount`, `itemContent` and
  `initialTopMostItemIndex`, which keeps the first shown cell across a reload), each an article
  labelled by its kind and number ("Code cell 3").
- **Markdown cells** through `MarkdownBody` with `base` the notebook's file and `attachments`
  mapped to `data:<mediaType>;base64,<data>` URLs (`attachment:name` sources resolve to them).
- **Code cells**: the label `In [3]` (`In [ ]` without a count) and `CodeBlock` with
  `languageFor(notebook.language)`; then the outputs:
  - `text`: preformatted text; `stderr` carries the error tint with the hidden text "stderr".
  - `image`: `<img src="data:<mediaType>;base64,…" alt="Output image">` (SVG too, as an image).
  - `html`: `SandboxFrame` with `height` 320 (resizable), titled "HTML output".
  - `markdown`: `MarkdownBody` with `base` null.
  - `error`: the name and value on one line, then the traceback lines as preformatted text, in the
    error tint.
  - `omitted`: "Output not shown: <media types joined by ", ">".
- **Raw cells**: preformatted text.
- "Collapse outputs" (a toggle in the toolbar) hides every output, leaving "n outputs hidden" per
  cell.
- `truncated` → a note at the top: "Parts of this notebook are too large to show here".
- All text renders as text nodes; the only HTML parsed is inside the sandboxed frames.

## Tests

UI, `app/ui/tests/notebook-viewer/`:

- `cells_in_order_with_labels`: a markdown, a code (count 3) and a raw cell render in order;
  `In [3]` and `In [ ]` labels.
- `markdown_cells_with_attachments`: `![a](attachment:alpha.png)` with an attachment → an `img`
  with its `data:image/png;base64,…` URL.
- `code_is_highlighted_in_the_notebook_language`: `language: "python"` → `CodeBlock` with
  `python`; `null` → `null`.
- `text_and_stream_outputs`: stdout and stderr outputs render; stderr has the tint class and the
  hidden text.
- `image_outputs`: PNG and SVG outputs render as `img` with `data:` URLs; no `svg` element.
- `html_outputs_are_sandboxed`: an HTML output renders `SandboxFrame` (an `iframe` with `sandbox`
  `""` and height 320); its markup is not in the page's DOM.
- `error_outputs`: name, value and two traceback lines.
- `omitted_outputs_say_their_type`: "Output not shown: application/vnd.custom+json".
- `collapse_outputs`: the toggle hides the outputs and shows "2 outputs hidden".
- `truncated_notebook_says_so`: the note shows.
- `output_text_is_inert`: a text output `<img src=x onerror=alert(1)>` renders as text.
- `reload_keeps_the_first_cell`: with cell 12 the first shown, a new `reloadKey` gives the new
  list `initialTopMostItemIndex` 12.
- `notebook_view_is_lazy`: `VIEWS.notebook` imports the view dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/notebook-viewer`; they fail. Commit `test(P4-T17): …`.
- [ ] `NotebookView`, `Cell`, `Output`, the CSS and the budget file.
- [ ] The tests pass; `cargo xtask check` passes; `NotebookView` within 6 KiB.
- [ ] `feat(P4-T17): …`.
