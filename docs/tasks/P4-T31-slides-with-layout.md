---
id: P4-T31
title: "Slides with layout"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 59b121f37b320b4f57cc06e9c9e234108c99b636
feat_commit: 1c8f8eefc95481f7aae3aed6f58c69da38e3fdd3
---

# P4-T31: Slides with layout

Lane E. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 7. The Slides and Outline
switch in `PptxView` and the lazy `SlideView` that draws each slide to scale from the layout model.
Tested against mocks of `slidesLayout` and `slidesMedia` with the layouts P4-S2 wrote from the
spec's types beside its decks (`fixtures/viewers-4b/slides/*.layout.json`), which P4-T29's tests
also check the core's answers against.

## Files

- Modify: `app/ui/src/viewer/office/{PptxView.tsx,office.css}`, `app/ui/src/viewer/slides/**`
  (not `limits.ts` or `SlideViewSlot.tsx`): `SlideView.tsx` (the placeholder), new
  `SlideCard.tsx`, `ShapeBox.tsx`, `TextBody.tsx`, `TableShape.tsx`, `usePicture.ts`, `slides.css`
- Tests: new `app/ui/tests/slides-viewer/**`
- Changelog: none (P4-T29 carries the line)

## Behaviour

- `PptxView` calls `slidesLayout(id)` beside Plan 4's `slides_read`; with a layout it shows
  "Slides" and "Outline" as a two-button toggle group (kept per window, Slides first) and mounts
  `SlideViewSlot`; when the layout fails it shows the outline with "Slides could not be drawn;
  showing the outline".
- `SlideView`: one card per slide in a `Virtuoso` list (the chat's list, as the grid uses it), each
  a box of the deck's aspect ratio at the view's width ("Fit width", the default) or the view's
  height ("Fit slide"); the card's scale is `boxWidth / deck.width`. A card draws only while it is
  within one screen of the view; its number and "Hidden" above it; notes folded under it.
- Shapes as absolutely placed elements in z-order: a frame's `x`, `y`, `w`, `h` times the scale;
  `rotation` degrees and flips as a CSS transform on the shape (a group's children arrive in
  slide EMUs, P4-S2 E6); `box` with its geometry
  (`border-radius` for `roundRect`, `50%` for `ellipse`, a one-axis element for `line`), fill as
  `background-color`, line as `border` (`width` scaled, at least 1 px); text bodies with insets,
  anchor (flex alignment), paragraphs (`text-align`, `indent` as the left margin, the bullet as a
  leading text node), runs as spans with `font-size` (`size` pt × scale × `fontScale`), weight,
  style,
  decoration, colour and `font-family` (the run's font, then the system sans-serif); tables as
  grids with column widths and row heights, a merge's first cell spanning `span` columns and
  `rowSpan` rows and a covered cell (`span: 0`) drawing nothing; a group's children placed as any
  shape; a `null` text draws no text box; `missing` as a dashed box with its label in the middle.
  Every colour is applied only if it matches `^#[0-9a-f]{6}$`.
- Pictures: `usePicture` calls `slidesMedia(id, part)` when the shape's card is drawn, at most
  `MEDIA_AT_ONCE` at a time and `MEDIA_MAX` a deck, turns the bytes into a `blob:` URL revoked when
  the card unmounts or the deck reloads, and draws it with its crop (`object-view-box` where the
  webview has it, else a positioned inner image); a failure or the cap shows the dashed box with
  "Picture not shown".
- All text is text nodes; no `innerHTML`, no style string from the model.
- Reload keeps the scroll offset (Plan 4's rule for the outline).

## Interfaces

Copied verbatim from P4-T21:

```ts
export const slidesLayout = (id: string) => invoke<SlideLayoutDeck>("slides_layout", { id });
export const slidesMedia = (id: string, part: string) =>
  invoke<ArrayBuffer>("slides_media", { id, part });
type SlideViewSlotProps = { file: ViewerFile; deck: SlideLayoutDeck; visible: boolean };
```

`SlideLayoutDeck` and its parts are the spec's types in `api.ts`; `MEDIA_AT_ONCE` and `MEDIA_MAX`
are in `viewer/slides/limits.ts`.

## Tests

- `slides_are_the_default_when_the_layout_reads`, `outline_when_it_does_not`, `switch_is_kept`.
- `slides_scale_to_width_and_fit`: a 12,192,000 × 6,858,000 deck at 960 px wide has scale
  960 / 12,192,000; Fit slide fits the height.
- `shapes_draw_at_their_place`: left, top, width, height and transform of a rotated, flipped shape.
- `text_runs_style`: size, weight, style, decoration, colour, family; a bullet; alignment.
- `tables_and_groups`: column and row spans with covered cells, and a group's children at their
  slide positions (sigma's child rectangle at `1828800,1371600`).
- `pictures_load_lazily_four_at_a_time`: with 10 pictures on one card and deferred mocks, four
  calls at once; URLs revoked on unmount.
- `missing_shapes_are_labelled`.
- `slide_text_is_inert`: a run holding `<img src=x onerror=…>` shows the characters; a colour
  `red;background:url(x)` is not applied.
- `hidden_slides_and_notes`.
- `slide_view_is_lazy`: the outline alone loads no `SlideView` chunk.

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T31)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (the chunk budgets).
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
