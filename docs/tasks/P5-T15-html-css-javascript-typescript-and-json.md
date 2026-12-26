---
id: P5-T15
title: "HTML, CSS, JavaScript, TypeScript and JSON"
plan: plan-5-editor
status: done
depends_on: [P5-T14]
test_commit: 6d9cb7dd73ff252f11a2669bdf21fdee6ba2eccc
feat_commit: 071659e0fc12c69765fea82de025fbecf3f5a77d
---

# P5-T15: HTML, CSS, JavaScript, TypeScript and JSON

Lane L, second, in P5-T14's shape: four rows (`typescript`, `html`, `css`, `json`), their pinned
installs, sample projects and integration tests. The frontend group is one step of the owner's
priority list: if the TypeScript row fails the cheap rule, this task stops as P5-T14 says; if
only one of the HTML, CSS and JSON servers fails it, that row is left out and recorded, and the
others land.

## Files

- Modify: `crates/peroun-lsp/src/languages/mod.rs`, `xtask/src/lsp.rs` (the install table)
- Create: `crates/peroun-lsp/src/languages/{typescript,html,css,json}.rs`
- Tests: `crates/peroun-lsp/tests/{lang_typescript,lang_html,lang_css,lang_json}.rs`, and
  `fixtures/editor/lsp/{typescript,html,css,json}/` the test author writes
- Changelog: none

## Behaviour

- **Rows**, after Python's in `rows()`:
  - `typescript`: name "JavaScript and TypeScript"; files `ts`, `mts`, `cts` (`typescript`), `tsx`
    (`typescriptreact`), `js`, `mjs`, `cjs` (`javascript`), `jsx` (`javascriptreact`); program
    `typescript-language-server`, args `--stdio`; markers `tsconfig.json`, `jsconfig.json`,
    `package.json`; hint `npm install -g typescript-language-server typescript@6` (`typescript`
    7, the `latest` tag, is the native port and ships no `tsserver.js`); init options `{
    "preferences": { "includeCompletionsForModuleExports": true },
    "disableAutomaticTypingAcquisition": true }` (automatic type acquisition would install
    `@types` packages over the network; the controller's ruling) and no `plugins` (a project's
    tsserver plugins load only as the server itself decides from the project). P5-S1's E7: with a
    project's own `node_modules/typescript` at 7.1.2 (no `tsserver.js`) the server shows a warning,
    runs the `typescript` 6.0.3 beside it and works as usual; it also sends its own
    `$/typescriptVersion` notification, which the client ignores.
  - `html`: name "HTML"; files `html`, `htm` (`html`); program `vscode-html-language-server`, args
    `--stdio`; marker `package.json`; hint `npm install -g vscode-langservers-extracted`; init
    options `{ "provideFormatter": false }`.
  - `css`: name "CSS"; files `css` (`css`), `scss` (`scss`), `less` (`less`); program
    `vscode-css-language-server --stdio`; the same marker and hint; init options `{}`.
  - `json`: name "JSON"; files `json` (`json`), `jsonc` (`jsonc`); program
    `vscode-json-language-server --stdio`; the same marker and hint; settings `{ "json": {
    "schemas": [], "validate": { "enable": true } } }` and init options `{ "provideFormatter":
    false, "handledSchemaProtocols": ["file"] }`: no schema associations, and the server itself
    handles only `file:` schemas, so a remote `$schema` reaches the client as a `vscode/content`
    request, which the client answers "method not found" (spec, Decision 30; the controller's
    ruling).
- **Installs:** `npm` with `typescript-language-server` 6.1.0 and `typescript` 6.0.3 (one folder)
  and `vscode-langservers-extracted` 4.10.0 (P5-S1's E7: each the newest at least 14 days old;
  first diagnostics on the probe's samples in 0.36 s for TypeScript and about 0.5 s for CSS, JSON
  and HTML).
- **Samples:** `typescript/` (`tsconfig.json` with `strict`, `lib.ts` exporting `greet(name:
  string)`, `main.ts` importing it and calling `greet(42)`: an error on the call's line, and the
  definition in `lib.ts`); `css/` (`style.scss` with `$tone: red;`, a rule using `$tone`, and an
  unknown property `colr: red;`: a warning on that line, and the definition of `$tone` at its
  declaration); `html/` (`index.html` whose `<style>` holds the same unknown property: the
  embedded style's warning; no definition asked, `call` `None`); `json/` (`data.json` with a
  trailing comma: an error on its line; no definition, which the server does not offer; and a
  second check: the test opens a TCP listener on a free local port, writes a copy of the sample
  with `remote.json` whose `$schema` is `http://127.0.0.1:<that port>/s.json`, opens it, and after
  its diagnostics arrive the listener has had no connection).

## Interfaces

`languages::{typescript,html,css,json}::row()`, each a `Row` as P5-T02 froze it; the install table
of P5-T14 gains their entries.

## Tests

Rust, one file per group, in P5-T14's shape:

- `typescript_row`, `html_row`, `css_row`, `json_row`: the fields above; in `rows()` after
  `python`, in the order `typescript`, `html`, `css`, `json`; `row_for` finds `.tsx` as
  `typescriptreact` and `.scss` as `scss`; the JSON row's settings hold an empty `schemas` list and
  its init options `handledSchemaProtocols: ["file"]`; the TypeScript row's init options set
  `disableAutomaticTypingAcquisition` and its hint names `typescript@6`.
- `typescript_sample`, `html_sample`, `css_sample`, `json_sample` (each `#[ignore]` with the
  `cargo xtask lsp <group>` reason): the diagnostics and definitions above.
- `lsp_installs_are_pinned` (P5-T14's test) now covers the new groups.

## Steps

- [ ] Write the tests and samples in a sparse worktree; they fail. Commit `test(P5-T15): …`.
- [ ] The four rows and installs.
- [ ] `cargo xtask lsp --install typescript html css json` and `cargo xtask lsp typescript html css
  json` on macOS and in the Linux container; the cheap rule's record per group in the commit
  message.
- [ ] `cargo xtask check` passes.
- [ ] `feat(P5-T15): …`.
