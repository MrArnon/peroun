---
id: P13-T07
title: "jsdom 31, TypeScript 7 and the PDF view"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T02]
test_commit: 51b9826455281f5d8a22f63776179055e14ed4c9
feat_commit: b91dba9784f44ba4fb743a4d93d9f412f7ad07e0
---

# P13-T07: jsdom 31, TypeScript 7 and the PDF view

Lane E, branch `lane/p13-e` from `lane/p13-int` after P13-T02's merge (T02 gave the elements the
11 name tests read an explicit `aria-label`). It merges right after T02, before the other UI
lanes branch. It starts by merging the bot's branch `origin/dependabot/npm_and_yarn/npm-9b670a06a7`
(TypeScript 7.1.2, jsdom 31.3.0, react-virtuoso) with its commits, then adapts. Spec D1–D3. The
1.2.0 dependency report lists the
failures: 19 UI tests in 14 files and one sidecar test.

## Files

- Modify: `package.json` (TypeScript 7.x), `app/ui/package.json` (jsdom `^31`, TypeScript
  `~7.x`), `sidecar/package.json` (TypeScript `~7.x`), `package-lock.json` (jsdom at the root
  placement, as `2b4002a5` kept it; `npm ci` clean), `app/ui/src/viewer/pdf/PdfView.tsx`
- Tests changed by the test author, mechanics only, assertions' meaning kept:
  `tests/interfaces-9/layout.test.tsx` (`minmax(0, 3fr)` read through `sameCss`),
  `tests/models/models.test.tsx` (`translate`), `tests/notebook-widgets/colour.test.tsx` (the
  resolved token), and any of the 11 name tests still failing after T02 (named in the report);
  new helper `app/ui/tests/helpers/sameCss.ts`; `sidecar/tests/plan-events.test.ts`
- New tests: `app/ui/tests/p13-pdf/**`
- Changelog: `changelog.d/deps-jsdom-typescript.changed.md`

## Behaviour

- **jsdom 31.** All 743 UI test files pass; no production change beyond T02's names and D3.
  `sameCss(a, b)` treats `0` and `0px` inside functions as equal and a trailing zero of a
  two-value `translate` as absent; nothing else.
- **TypeScript 7.** `tsc --noEmit` in the UI and the sidecar green; the sidecar's
  `plan_events_are_typed` writes its probe file to a temporary folder, runs the compiler: the folder
  of
  `require.resolve("typescript/package.json")`, its `bin/tsc`, run with `process.execPath`
  (`execFileSync`; TypeScript 7 exports no compiler API and no `getExePath`; the same `strict`,
  `noEmit`, target and module options as
  before, a 60 s time-out) and asserts exit 0 for the good probe and a non-zero exit naming
  `TS2322` (or the error code the probe's bad line gives) for the bad one.
- **D3.** `PdfView`'s last spacer height is `max(0, SPAN - laidOut)` so the total never passes
  `SPAN`; the windowing maths is otherwise unchanged.
- The bot's npm pull request for these majors, if open, is named in the report for P13-T11.

## Tests

`app/ui/tests/p13-pdf/`:

- `the_layout_never_passes_the_span`: the failing case of `viewer-fixes/pdf.test.tsx` (3 pages
  of 1,024 px measured as jsdom 31 measures them, a layout that summed to
  16,000,020 px): the sum of the pages' and spacers' heights is at most 16,000,000.
- `a_short_document_has_no_negative_spacer`: 2 pages: every spacer's height is at least 0.
- `scrolling_to_the_last_page_still_shows_it`: after a scroll to the end, the last page's
  element is rendered.

`app/ui/tests/helpers/sameCss.test.ts`: `minmax(0, 3fr)` = `minmax(0px, 3fr)`; `-158px 0` =
`-158px`; `1px` ≠ `2px`.
`sidecar/tests/plan-events.test.ts` `plan_events_are_typed` as above.

## Gate

`npm ci --no-audit --no-fund` clean; `cd app/ui && npx vitest run && npx tsc --noEmit`; `cd
sidecar && npx vitest run && npx tsc --noEmit && npm run build`; `cd app/ui && npm run build`;
`cargo xtask check --fast`. The full UI suite passes twice in a row.
