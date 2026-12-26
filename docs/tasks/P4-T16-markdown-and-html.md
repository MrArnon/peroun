---
id: P4-T16
title: "Markdown and HTML"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: 82273c1efc05ba17b41cb18506ef9f1321b6ebe9
feat_commit: 63bbf11a36a4886bd9083415b4e041ae04c2d470
---

# P4-T16: Markdown and HTML

Lane J, first. Markdown renders with the chat's renderer in a readable column, with relative
images and file links working inside the root and remote ones inert; HTML renders only in a
sandboxed frame without scripts. Both switch to their source in the code viewer. `MarkdownBody`
and `SandboxFrame` are shared with the notebook view (P4-T17).

## Files

- Modify: `app/ui/src/viewer/markdown/MarkdownView.tsx`, `app/ui/src/viewer/html/HtmlView.tsx`
  (placeholders)
- Create: `app/ui/src/viewer/markdown/{MarkdownBody.tsx,RelativeImage.tsx,frontMatter.ts,
  markdown.css}`, `app/ui/src/viewer/frame/{SandboxFrame.tsx,srcdoc.ts}`,
  `app/ui/src/viewer/html/html.css`, `app/ui/lazy-chunks.d/{MarkdownView,HtmlView}.json`
  (`{ "kb": 4 }`, `{ "kb": 2 }`)
- Tests: `app/ui/tests/markdown-html-viewer/**`, with `../../src/viewer/viewerApi`
  (`viewerText`, `viewerOpenRelative`, `viewerBytes`) and `../../src/api` (`viewerClose`) mocked,
  and `CodeBlock` and `VIEWS.code` mocked
- Changelog: `changelog.d/markdown-and-html-viewers.added.md` ("Markdown and HTML files show
  rendered, with their source a click away; HTML never runs scripts or loads anything.")

## Behaviour

### Markdown

- `viewerText(file.id)` on mount and on each `reloadKey`. A leading front matter block
  (`---` on the first line up to the next `---` line) shows first as a `CodeBlock` in `yaml`; the
  rest renders through `MarkdownBody`.
- `MarkdownBody({ text, base })` uses `react-markdown` with the plugins the chat's
  `MarkdownText` uses (tables, task lists, footnotes, strikethrough), no raw HTML, and these
  components:
  - **Links.** `#anchor` → a button that scrolls to the heading with that slug (headings get ids
    by the common slug rule: lower case, spaces to `-`, punctuation dropped). A relative path
    (no scheme, not starting with `//`), with an optional `#…` part dropped and percent-escapes
    decoded (`my%20notes.md` → `my notes.md`; a malformed escape keeps the text as written) → a
    link-styled button: `viewerOpenRelative(base.id, path)`, then `viewerClose` of that probe id,
    then `openFile(result.path, {})`; a refusal shows "Peroun cannot open this file here" under the
    button for 6 s. Anything else → the chat's
    inert link (text with the address as its tooltip).
  - **Images.** `attachment:<name>` with `attachments` given → that data URL (notebooks); without
    a match, the alt text. A relative `src` (percent-decoded as above) → `RelativeImage`:
    `viewerOpenRelative`; an answer whose kind is not `image` is shown as the alt text; else
    `viewerBytes` → a `blob:` URL, and the probe id is closed at once (the bytes are held). The URL
    is revoked on unmount and when the image is fetched again on a reload. A refusal or an `error`
    shows the alt text in a frame. Anything else → the alt text and "Remote image not loaded".
  - **Code.** Fenced code → `CodeBlock` with `languageFor(info)`; inline code as in the chat.
- A readable column (about 80 characters wide), headings, tables and quotes styled from existing
  tokens.
- "Source" (a toggle in the view's toolbar) shows `VIEWS.code` with the same file instead.
- A reload keeps the view's scroll offset (as a fraction of its height when the length changed).

### HTML

- `viewerText(file.id)` → `SandboxFrame` with the text. "Source" switches to `VIEWS.code`.
- `SandboxFrame({ html, title, height? })`: an `<iframe sandbox="" referrerpolicy="no-referrer"
  title=…>` whose `srcdoc` is `withCsp(html)`. No `allow-*` token is ever added. Its default
  height fills the view; with `height` it is that tall and resizable vertically by CSS. Its
  background is white.
- `withCsp(html)`: inserts `<meta http-equiv="Content-Security-Policy" content="default-src
  'none'; img-src data:; style-src 'unsafe-inline'; font-src data:">` so that it is the first
  element the parser sees in the head: right after the first `<head …>` tag when only a doctype,
  comments, whitespace and an `<html …>` tag come before it; else right after a leading
  `<!doctype …>`; else at the very start. Tag matching ignores case, attributes and whitespace.

## Interfaces

```ts
// markdown/MarkdownBody.tsx
export function MarkdownBody(props: { text: string; base: ViewerFile | null;
  openFile: OpenFile; attachments?: Record<string, string> }): JSX.Element;
  // base null: relative links and images are inert; attachments: name → data URL (notebooks)
export function slug(heading: string): string;
// markdown/frontMatter.ts
export function splitFrontMatter(text: string): { front: string | null; body: string };
// frame/srcdoc.ts
export const FRAME_CSP: string;
export function withCsp(html: string): string;
// frame/SandboxFrame.tsx
export function SandboxFrame(props: { html: string; title: string; height?: number })
  : JSX.Element;
```

## Tests

UI, `app/ui/tests/markdown-html-viewer/`:

- `markdown_renders_with_tables_and_tasks`: a table, a task list and a footnote render; raw
  `<script>` in the Markdown shows as text.
- `relative_links_open_in_a_viewer`: `[b](docs/b.md#x)` → a click calls `viewerOpenRelative(id,
  "docs/b.md")`, `viewerClose` of its id, then `openFile` with the answer's path; a refusal shows
  the fixed line.
- `anchor_links_scroll`: `[x](#setup-steps)` scrolls to `## Setup steps` (`scrollIntoView`
  mocked); `slug("Setup, steps!")` is `setup-steps`.
- `other_links_are_inert`: `https://x.test`, `mailto:` and `//x.test` render as text with the
  address in `title`; no `a[href]` exists.
- `relative_images_load_through_the_core`: `![a](img/a.png)` → `viewerOpenRelative` and
  `viewerBytes` → an `img` with a `blob:` URL and `viewerClose` of the probe id; unmount revokes
  the URL; an answer of kind `code` → the alt text, no bytes read, the id closed.
- `percent_escapes_are_decoded`: `[n](my%20notes.md)` and `![i](img/a%20b.png)` ask for `my
  notes.md` and `img/a b.png`; `[x](bad%zz.md)` asks for `bad%zz.md`.
- `attachments_resolve_to_data_urls`: `MarkdownBody` with `attachments: { "alpha.png":
  "data:image/png;base64,AAAA" }` renders `![a](attachment:alpha.png)` as that `img`; an unknown
  attachment shows the alt text.
- `reload_keeps_the_scroll_offset`: scrolled to 400 px, a new `reloadKey` with the same text keeps
  400 px.
- `remote_images_are_not_loaded`: `![logo](https://x.test/l.png)` → "logo" and "Remote image not
  loaded"; no `img` element.
- `fenced_code_is_highlighted`: a `ts` fence → `CodeBlock` with `language` `typescript`.
- `front_matter_is_a_code_block`: `---\ntitle: a\n---\n# H` → a `yaml` `CodeBlock`, then the
  heading; a `---` rule later in the text is not front matter.
- `source_toggle_shows_the_code_view`: "Source" renders the mocked code view with the same file.
- `html_frame_is_sandboxed`: the `iframe` has `sandbox` equal to `""`, `referrerpolicy`
  `no-referrer`, a `title`, and a `srcdoc` attribute (no `src`).
- `csp_meta_comes_first`: `withCsp` output's first element is the CSP meta for the hostile
  fixture of P4-S1.
- `csp_meta_with_and_without_a_head`: `<!DOCTYPE html><HTML><Head lang=x>…` → the meta right after
  the head tag; `<p>x` → at the start; `<!doctype html><p>x` → right after the doctype.
- `html_source_toggle`: "Source" shows the code view.
- `views_are_lazy`: `VIEWS.markdown` and `VIEWS.html` import their views dynamically.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/markdown-html-viewer`; they fail. Commit `test(P4-T16): …`.
- [ ] `withCsp` and `SandboxFrame`; `MarkdownBody` with its links, images and code; the two views;
  the CSS and budget files.
- [ ] The tests pass; `cargo xtask check` passes; the views within their budgets.
- [ ] In the browser demo, the hostile HTML fixture makes no request to the recording server.
- [ ] `feat(P4-T16): …`.
