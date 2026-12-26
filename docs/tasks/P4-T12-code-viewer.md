---
id: P4-T12
title: "Code viewer"
plan: plan-4-viewers
status: done
depends_on: [P4-T02]
test_commit: aa35a7482396e72ea00d06bb60e9148dfe32f929
feat_commit: 00d316b9ea2081977d1c11063865ac7f94d6ca17
---

# P4-T12: Code viewer

Lane G, first. The lazy `CodeView` shows a text file as a virtual list of numbered, highlighted
lines; a module worker tokenizes it with `prismjs`; wrap, go to line and find work over the whole
file; a link's line is centred and marked. `CodeBlock` gives Markdown and notebooks the same
colours.

## Files

- Modify: `app/ui/src/viewer/code/CodeView.tsx`, `app/ui/src/viewer/tokens/{tokenize.ts,
  languages.ts,CodeBlock.tsx}` (the placeholders)
- Create: `app/ui/src/viewer/tokens/{codeTokens.ts,prismSetup.ts,flatten.ts,tokens.css}`,
  `app/ui/src/viewer/code/{lines.tsx,FindBar.tsx,GoToLine.tsx,find.ts,code.css}`,
  `app/ui/lazy-chunks.d/{CodeView,codeTokens}.json` (`{ "kb": 14 }`, `{ "kb": 34 }`)
- Tests: `app/ui/tests/code-viewer/**`, with `../../src/viewer/viewerApi` mocked, the virtual list
  through `tests/helpers/virtuoso.tsx`, and the worker replaced by a
  fake `Worker` (except `prism_tokens_flatten`, which runs the real tokenizer in the test process)
- Changelog: `changelog.d/code-viewer.added.md` ("Code files show with syntax colours, line
  numbers, find and go to line.")

## Behaviour

- **Worker.** `codeTokens.ts` is a module worker. Its first import, `prismSetup.ts`, sets
  `globalThis.Prism = { manual: true, disableWorkerMessageHandler: true }`, so the library never
  highlights or answers messages by itself; then it imports `prismjs` and the 28 grammars in
  dependency order (markup, css, clike, javascript, typescript, jsx, tsx, python, rust, csharp,
  java, go, c, cpp, sql, bash, powershell, json, yaml, toml, markdown, scss, docker, ini, diff,
  kotlin, swift, ruby, markup-templating, php). It answers `{ id, text, language }` with `{ id,
  lines: Token[][] }` from `flatten(Prism.tokenize(text, grammar))`, or `{ id, lines: null }` for
  an unknown language.
- **Flatten.** Nested tokens become runs of `{ text, type }` where `type` is the innermost token's
  class by this map, else the nearest outer one's, else `null`: `keyword`, `builtin` → keyword;
  `string`, `char`, `template-string`, `regex`, `url` → string; `comment`, `prolog`, `doctype`,
  `cdata` → comment; `number` → number; `function`, `function-definition`, `method` → function;
  `class-name`, `namespace`, `maybe-class-name` → type; `constant`, `boolean`, `symbol` → constant;
  `tag`, `selector`, `attr-name` → tag; `punctuation`, `operator` → punctuation. Text splits into
  lines at `\n`; adjacent runs of one type merge.
- **Client.** `tokenize(text, language)`: `language` `null` or an unknown one → plain lines at
  once, no worker; else one shared worker made on first use (`new Worker(new URL("./codeTokens.ts",
  import.meta.url), { type: "module" })`), one request id per call; a worker error or a `null`
  answer → plain lines. The worker is kept for the window's life.
- **Languages.** `languageFor(hint, firstLine)` maps extensions and names to the 28 grammars (`ts`,
  `mts`, `cts` → `typescript`; `tsx`; `js`, `mjs`, `cjs` → `javascript`; `jsx`; `py`, `pyi` →
  `python`; `rs`; `cs`; `java`; `go`; `c`, `h`; `cpp`, `cc`, `cxx`, `hpp`, `hh`; `sql`; `sh`,
  `bash`, `zsh`, `ksh` → `bash`; `ps1`, `psm1` → `powershell`; `json`, `jsonc`; `yaml`, `yml`;
  `toml`; `md`, `markdown`; `html`, `htm`, `xhtml`, `xml`, `svg`, `plist`, `csproj`, `props`,
  `targets`, `xaml` → `markup`; `css`; `scss`; `dockerfile` → `docker`; `ini`, `cfg`, `conf`,
  `editorconfig` → `ini`; `diff`, `patch`; `kt`, `kts` → `kotlin`; `swift`; `rb` → `ruby`; `php`),
  the same names spelled out (`typescript`, `python`, `shell`, `console` → `bash` …) for fences, and
  else a `#!` first line (`python`, `bash`, `sh`, `zsh`, `node` → `javascript`, `ruby`, `php`,
  `pwsh`). `makefile`, `gitignore` and other hints without a grammar answer `null` (plain text).
  `languageName` gives the display name ("TypeScript", "C#", "Shell", "HTML and XML" …).
- **Text.** `viewerText(file.id)` on mount and on each `reloadKey`, keeping the first shown line.
  Lines split at `\n`; a final empty line after a trailing `\n` is not shown. A note line under
  the toolbar says "CRLF line ends" when `crlf`, and "Some characters could not be read" when
  `lossy`.
- **Lines.** The chat's `Virtuoso` list (props: `totalCount` = lines, `itemContent`,
  `initialTopMostItemIndex` to keep the first shown line on reload, and a ref whose
  `scrollToIndex` moves to lines; nothing else, so the test helper of P4-T02 drives it), one row
  per line: a line-number gutter (`aria-hidden`)
  and the code with token spans (`class="tok tok-<type>"`, colours from the `--syntax-*` tokens in
  `tokens.css`). Every token's text passes through `visibleText`, so bidi and zero-width
  characters show as `<U+202E>` marks. Tokens arrive after the first paint; until then, and for a
  file over 2 MB or 50,000 lines (note "Highlighting is off for large files"), lines are plain. A
  line over 10,000 characters is plain on its own.
- **Toolbar** (a second row under the header): "Wrap lines" (a toggle, Alt+Z matched on
  `event.code` `KeyZ`, since Option+Z types a character on macOS, kept in
  `peroun.viewer.wrap`), "Go to line" (Ctrl+G on every system), "Find" (⌘F, Ctrl+F elsewhere).
- **Go to line.** A small field "Line (1–<n>)"; Enter scrolls the line to the middle and marks it;
  Escape closes; an out-of-range number does nothing.
- **Link line.** When `line` is set (on open and when it changes) the list scrolls it to the
  middle and marks it with a tint and a left bar (`line-target`), with no animation under reduced
  motion.
- **Find.** A bar with a text field, "Match case" (`aria-pressed`), a count ("3 of 12", "No
  matches", "10,000+ matches" past the cap), Previous and Next; Enter and Shift+Enter step; Escape
  closes and returns focus. Matches are found over the whole text; the shown lines mark them with
  `<mark data-find>`, the current one `data-current`; stepping scrolls to it.
- **CodeBlock.** A `<pre><code>` with the same spans for up to 2,000 lines (the rest plain), for
  fenced code and notebook cells; no gutter.

## Interfaces

```ts
// tokens/flatten.ts
export type PrismToken = string | { type: string; content: PrismToken | PrismToken[];
  alias?: string | string[] };
export function flatten(stream: PrismToken[]): Token[][];
export const SYNTAX_CLASSES: readonly string[];   // the nine classes
// code/find.ts
export type FindMatch = { line: number; start: number; end: number };
export function findAll(lines: string[], query: string, matchCase: boolean, cap: number)
  : { matches: FindMatch[]; capped: boolean };
export const FIND_CAP = 10_000;
export const HIGHLIGHT_MAX_BYTES = 2_000_000;
export const HIGHLIGHT_MAX_LINES = 50_000;
export const LINE_MAX_CHARS = 10_000;
```

## Tests

UI, `app/ui/tests/code-viewer/`:

- `lines_and_numbers`: `viewerText` answering `"a\nb\nc\n"` → three rows numbered 1–3.
- `tokens_render_as_spans_with_classes`: `tokenize` mocked to answer `[[{ text: "let",
  type: "keyword" }, { text: " x", type: null }]]` → a `span.tok.tok-keyword` holding `let`.
- `plain_until_tokens_arrive`: with `tokenize` pending, the text shows plain; it is replaced
  when the promise resolves; a newer `reloadKey` drops an older answer.
- `large_files_stay_plain`: 50,001 lines → `tokenize` is not called and the note shows.
- `long_lines_stay_plain`: a 10,001-character line renders without token spans; others keep them.
- `language_from_name_extension_and_shebang`: `languageFor("ts")` → `typescript`, `("tsx")` → `tsx`,
  `("dockerfile")` → `docker`, `("makefile")` → `null`, `("typescript")` → `typescript`, `(null,
  "#!/usr/bin/env python3")` → `python`, `("gitignore")` → `null`; `languageName("csharp")` → `C#`.
- `worker_message_shape`: with a fake `Worker`, `tokenize("x", "rust")` posts `{ id, text: "x",
  language: "rust" }` once and resolves with the matching `id`'s lines; a `null` answer and an
  `error` event resolve plain lines; two calls share one worker.
- `prism_tokens_flatten`: the real `prismjs` with the TypeScript grammar on `const a = "b"; //
  c` → runs typed keyword, string, comment and punctuation; a two-line template string splits into
  two lines, both `string`.
- `worker_never_listens_by_itself`: after importing `prismSetup.ts`, `globalThis.Prism` has
  `manual` and `disableWorkerMessageHandler` set before `prismjs` loads (import order checked on
  `codeTokens.ts`'s source).
- `bidi_marks_are_visible`: a line with U+202E and U+200B shows `<U+202E>` and `<U+200B>`.
- `markup_is_text`: a line `<script>alert(1)</script>` and an ANSI sequence render as text; no
  `script` element exists.
- `go_to_line` (with `mockVirtuoso()`): Ctrl+G, `40`, Enter → `scrolls()` holds `{ index: 39,
  align: "center" }` and row 40 carries `line-target`; `0` and `9999` do nothing.
- `link_line_is_centred_and_marked`: `line: 12` → index 11 centred and marked; a new `line` moves
  the mark.
- `find_counts_and_moves`: three matches → "1 of 3"; Enter → "2 of 3" and a scroll; Shift+Enter
  back; Escape closes and focus returns to the find button.
- `match_case`: `Alpha alpha` with "alpha": 2 matches, 1 with "Match case" pressed.
- `wrap_toggle_is_kept`: Alt with `code: "KeyZ"` (and `key: "Ω"`) toggles `aria-pressed` and
  stores `peroun.viewer.wrap`; a remount starts wrapped.
- `crlf_and_lossy_notes`: `crlf: true` → "CRLF line ends"; `encoding: "lossy"` → "Some characters
  could not be read".
- `code_block_highlights`: `CodeBlock` with mocked tokens shows the spans inside `pre code`.
- `code_view_is_lazy`: `kinds.ts`'s `VIEWS.code` imports `./code/CodeView` dynamically (no static
  import of it in `ViewerView`), and `codeTokens.ts` is created only through `new URL(…)` in
  `tokenize.ts`.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/code-viewer`; they fail. Commit `test(P4-T12): …`.
- [ ] The setup module, the worker, `flatten`, the client and the languages.
- [ ] `CodeView` with its toolbar, find and go to line; `CodeBlock`; the CSS; the budget files.
- [ ] The tests pass; `cargo xtask check` passes; `CodeView` within 14 KiB and `codeTokens`
  within 34 KiB.
- [ ] `feat(P4-T12): …`.
