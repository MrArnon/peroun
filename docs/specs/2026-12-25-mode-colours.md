# Mode colours (Plan 3d)

Status: decided on 2026-12-25 by the coordinator under the owner's delegation. The owner asked
for the mode colours of the agent's editor extension, copied exactly, and accepted that they
clash with Peroun's attention colours. Calls are listed in [Decisions](#decisions).

## Intent

Today the mode pill is neutral, so a session in Auto looks like one in Manual. The owner wants the
mode obvious at a glance, in the same colours the agent's editor extension uses, and never
mistaken for "needs you", "running" or "failed".

## What the extension does

Read from the extension's shipped style sheets (version 2.1.358, its current "new look"), on
`.inputContainer[data-permission-mode=…]`:

| Mode | Mode colour | Tint behind the box | On focus |
| --- | --- | --- | --- |
| Plan | the theme accent: the editor's focus border with OKLab lightness clamped to 0.40–0.56 (light) or 0.64–0.80 (dark) | mode colour 18% | border and ring in the mode colour |
| Accept edits | the text colour | text colour 7% (light) or 10% (dark) | border and ring in the text colour |
| Auto | clay orange `#c6613f` (send button and mode icon) | none | ring in the mode colour |
| Bypass permissions | the error mark with its OKLCH hue moved by `-clamp(0, h-20, 40) × clamp(0, 61-h, 1)` | mode colour 16% | border and ring in the mode colour |
| Manual | none | none | the usual focus colour |

At rest the box edge is the mode colour mixed 30% into the raised surface. The mode icon takes the
mode colour; the label text stays the normal text colour.

The editor's themes feed those formulas. Peroun has no editor theme, so it takes the inputs from
the editor's default modern themes: focus border `#005FB8` (light) and `#0078D4` (dark); error
foreground `#F85149` in both. Evaluated with the extension's formulas:

| Mode | Light | Dark |
| --- | --- | --- |
| Plan | `#005fb8` (L 0.49, inside the clamp) | `#2b8fed` (L raised from 0.57 to 0.64) |
| Auto | `#c6613f` | `#c6613f` |
| Bypass permissions | `#ce1f3c` (error mark `#ce2325`, hue 27° → 20°) | `#f84e5d` (dark error hue already at 20°) |
| Accept edits | `var(--fg)` | `var(--fg)` |

The values were computed with an OKLab conversion script; P3-T40 checks them in the browser with
the relative colour syntax the extension uses and records any difference above one step per channel.

## Design

New tokens in `app/ui/src/App.css`, light and dark:

```css
--mode-plan: #005fb8;     /* dark: #2b8fed */
--mode-auto: #c6613f;     /* dark: #c6613f */
--mode-bypass: #ce1f3c;   /* dark: #f84e5d */
```

- The composer root gets `data-mode="<mode>"` from the mode the agent reports (none while it is
  unknown). CSS sets `--mode-color` and `--mode-tint` per mode: Plan `var(--mode-plan)` with an 18%
  tint, Accept edits `var(--fg)` with a 7% tint (light) or 10% (dark), Auto `var(--mode-auto)` with
  no tint, Bypass `var(--mode-bypass)` with a 16% tint; Manual and Don't ask set nothing.
- **Message box:** at rest its border is `color-mix(in srgb, var(--mode-color) 30%,
  var(--surface-2-bg))` and its background takes the tint over `--surface-2-bg`; on focus the
  border and the 1 px ring are `var(--mode-color)`.
- **Mode pill:** border `var(--mode-color)`, background the tint over `--surface-1-bg`, and a mode
  icon before the label in `var(--mode-color)` (a filled circle for Plan, Auto and Bypass; a check
  for Accept edits). The label stays `--surface-1-fg`.
- Colour appears only there: never on tabs, the Live list, status dots, the status bar or the
  sidebar. Attention marks keep their filled badge, icon and word; a mode never uses a badge.
- `prefers-contrast: more` swaps the 30% resting edge for the full mode colour.

## Contrast

Against Peroun's surfaces (light box `#ece9e3`, pill `#fbfaf7`; dark box `#252320`, pill
`#1b1a18`). Mode colours are graphics (border, ring, icon), so 3:1 applies; the label stays text
colour on the tint, so 4.5:1 applies to it.

| Mode | Light: colour vs box / pill | Light: label on tint | Dark: colour vs box / pill | Dark: label on tint |
| --- | --- | --- | --- | --- |
| Plan | 5.21 / 6.04 | 9.94 | 4.67 / 5.18 | 9.77 |
| Auto | 3.34 / 3.88 | 12.91 (no tint) | 3.87 / 4.29 | 12.36 (no tint) |
| Bypass | 4.46 / 5.18 | 9.82 | 4.66 / 5.17 | 9.86 |
| Accept edits | 12.91 / 14.99 | 11.32 | 12.36 / 13.72 | 9.47 |

Every pair passes. The resting edge (30% mix) is decorative: the box keeps its shape from its
background, and the pill carries the mode's name, so the edge never carries meaning alone.

## Kept apart from attention

The owner accepted the clash: Auto's clay orange sits next to "needs you" amber (`#a87a24` light,
`#e2b257` dark; contrast 1.06 and 2.07 between them), and Bypass's red next to "failed" red. They
stay told apart by shape, place and words:

- Attention is a filled badge with an icon and a word ("Needs you", "Failed") on tabs, Live rows,
  the status bar and the dock badge.
- A mode is an outline, a tint and a small icon on the message box and its pill, with the mode's
  name as the label.
- Neither ever appears in the other's place.

## Accessibility

- The pill's accessible name is unchanged ("Mode: Plan"); colour adds nothing a screen reader
  needs.
- `forced-colors: active` drops the mode colours and keeps the system's border and focus colours.
- Light and dark follow the existing theme switch (`data-theme`).

## Budget

CSS only, plus one attribute and an icon in `Composer.tsx`: at most 0.3 KiB of initial JS and
0.4 KiB of CSS.

## Tests

- CSS text tests: the three tokens exist in light and dark with the values above; each
  `data-mode` rule sets the documented colour and tint; no rule outside `.composer` and
  `.mode-pill` uses a `--mode-*` token; `forced-colors` and `prefers-contrast` rules exist.
- Component tests: the composer root carries `data-mode` for the reported mode and none when it is
  unknown; the pill shows the mode icon; tabs and Live rows carry no `data-mode`.
- A contrast test recomputes every pair in the table from the tokens and fails under 3:1 (colour)
  or 4.5:1 (label).

## Decisions

1. **The extension's new look, not its classic look.** It is the current one, and it gives Auto
   and Bypass different colours; the classic look paints both red.
2. **Inputs from the editor's default modern themes.** Peroun has no editor theme; these are the
   themes the extension looks like by default.
3. **Colours computed once and stored as tokens**, not with relative colour syntax at run time:
   older system webviews do not support it, and fixed tokens can be checked for contrast.
4. **The label keeps the text colour; the colour goes on border, ring, icon and tint**, as in the
   extension; the label then passes 4.5:1 on every tint.
5. **Auto's clay orange also colours the box edge and ring.** The extension puts it on the send
   button and the mode icon; the owner asked for the colour on the pill, the edge and the ring, so
   every coloured mode behaves the same way.
6. **Don't ask has no colour.** The extension has no rule for it; it stays neutral like Manual.
7. **Bypass is coloured only when the agent reports it.** Peroun still never offers or sends it.
8. **The clash with attention colours is accepted (owner, 2026-12-25)** and handled by shape,
   place and words.
9. **Version 0.6.1 after verification.**
