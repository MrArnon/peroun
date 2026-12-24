# Brand

Name: **Peroun**, an old transliteration of Perun, the Slavic god of thunder.
Write it with a capital P in prose; `peroun` for the binary, crates (`peroun-*`) and packages.

Assets here are original. Anything added later must be original or under an allowlisted license,
credited in THIRD_PARTY_NOTICES.md.

## Mark

`mark.svg` is a "P" monogram whose stem is a lightning stroke. The stem is one angular zigzag: it
leans down to the left, steps right at the bowl's foot and runs on to a point at the bottom. The
bowl is a rounded stroke from the top of the stem to its middle. The figure has no radial arms and
no rotational or mirror symmetry; it is a letter, not a wheel or a star.

On the 16-unit grid the mark spans x 3.45-12.53 and y 1-15: the stem is the filled polygon
(4.56, 1), (7.94, 1), (6.98, 6.11), (9.05, 6.11), (4.38, 15), (5.49, 9), (3.45, 9), and the bowl
a 1.85-wide stroke of radius 2.56 from (7.05, 1.93) round to (7.72, 7.04). The same geometry is
the `brand` icon in `app/ui/src/ui/icons.tsx`, drawn in `currentColor`; the empty state shows it
in the accent colour. Functional icons stay plain line icons.

`app-icon.svg` is the source of `app/src-tauri/icons/*`: the mark in lightning gold (`#e2b257`) on
a storm indigo (`#3b4ea6`) rounded square, on a 1024 canvas with a 72 px safe margin. The mark is
the 16-unit geometry scaled by 45 (stem polygon from (358, 200) to the point at (350, 830), bowl
stroke 84 wide with radius 115), large enough that the bowl's counter stays open at 16 px.
Regenerate the icons with:

```sh
cargo tauri icon brand/app-icon.svg -o /tmp/peroun-icons
cp /tmp/peroun-icons/{32x32,128x128,128x128@2x,icon,Square*Logo,StoreLogo}.png \
   /tmp/peroun-icons/icon.{icns,ico} app/src-tauri/icons/
```

## Colours

Perun's sky, oak and fire: storm indigo for the accent, focus and links; lightning gold for
"Needs you"; oak green for "Finished"; fire red for "Failed"; ash (light) and stone (dark) warm
greys for surfaces, never pure black or white. Saturation stays moderate. Every state also keeps
its icon and its word, so colour is never the only signal. The tokens live in `app/ui/src/App.css`;
the dark set applies when the OS (or the user's choice) is dark.

Contrast ratios are WCAG 2 (4.5:1 for text, 3:1 for UI parts).

| Pair | Role | Light fg / bg | Light ratio | Dark fg / bg | Dark ratio |
| --- | --- | --- | --- | --- | --- |
| `--fg/--bg` | Body text | `#26231f` / `#f6f4f0` | 14.24 | `#e8e4dc` / `#1b1a18` | 13.72 |
| `--surface-1` | Sidebar, fields | `#26231f` / `#fbfaf7` | 14.99 | `#e8e4dc` / `#1b1a18` | 13.72 |
| `--surface-2` | Bars, cards | `#26231f` / `#ece9e3` | 12.91 | `#e8e4dc` / `#252320` | 12.36 |
| `--overlay` | Menus, dialogs | `#26231f` / `#fbfaf7` | 14.99 | `#e8e4dc` / `#2e2b27` | 11.11 |
| `--accent` | Storm indigo: accent, primary buttons, links, focus | `#f6f4f0` / `#3b4ea6` | 6.76 | `#161a33` / `#8e9be0` | 6.44 |
| `--warn` | Lightning gold: "Needs you" | `#1c1405` / `#a87a24` | 4.75 | `#231806` / `#e2b257` | 8.91 |
| `--ok` | Oak green: "Finished" | `#f6f4f0` / `#2e6b3c` | 5.82 | `#11200f` / `#7fb37a` | 6.98 |
| `--danger` | Fire red: "Failed", destructive | `#f6f4f0` / `#b23b2b` | 5.38 | `#2a0d07` / `#ee7f68` | 6.79 |
| `--info` | Info notices | `#1d2547` / `#dde1f2` | 11.45 | `#e3e6f5` / `#273055` | 10.31 |
| `--add` | Diff added line | `#173a20` / `#d9ead9` | 10.06 | `#d7ecd5` / `#1f3621` | 10.48 |
| `--del` | Diff removed line | `#4a1a12` / `#f6dcd5` | 11.13 | `#f6dad3` / `#47221b` | 10.50 |
| `--add-word` | Diff added word | `#0f2a16` / `#a9d3ae` | 9.26 | `#eef8ec` / `#34603a` | 6.69 |
| `--del-word` | Diff removed word | `#3d120b` / `#eeaa9c` | 8.42 | `#fff0ec` / `#823528` | 7.60 |
| `--alert` | Inline alert | `#45160f` / `#f8e4de` | 12.47 | `#f6e0da` / `#3d1f19` | 11.78 |
| `--error` | Error badge | `#f6f4f0` / `#b23b2b` | 5.38 | `#2a0d07` / `#ee7f68` | 6.79 |
| `--status-closed` | Closed badge | `#f6f4f0` / `#6a645b` | 5.33 | `#161512` / `#958e83` | 5.63 |
| `--disabled` | Disabled control | `#5d5850` / `#e6e2db` | 5.46 | `#a19b91` / `#252320` | 5.68 |
| `--muted` | Secondary text | `#5d5850` / `#f6f4f0` | 6.42 | `#a39d93` / `#1b1a18` | 6.46 |
| `--placeholder` | Placeholder | `#5d5850` / `#fbfaf7` | 6.76 | `#a39d93` / `#1b1a18` | 6.46 |

Hues of the role backgrounds (light / dark):
accent 229° / 230°, warn 39° / 39°, ok 134° / 115°, danger 7° / 10°

| Colour used as text or UI on surfaces | Light: on bg, surface-1, surface-2, overlay | Dark: on bg, surface-1, surface-2, overlay |
| --- | --- | --- |
| `--accent-bg` | 6.76, 7.12, 6.13, 7.12 | 6.55, 6.55, 5.91, 5.31 |
| `--focus` | 6.76, 7.12, 6.13, 7.12 | 6.55, 6.55, 5.91, 5.31 |
| `--ok-bg` | 5.82, 6.13, 5.28, 6.13 | 7.15, 7.15, 6.44, 5.79 |
| `--danger-bg` | 5.38, 5.66, 4.88, 5.66 | 6.52, 6.52, 5.87, 5.28 |
| `--warn-bg` | 3.49, 3.68, 3.17, 3.68 | 8.89, 8.89, 8.01, 7.20 |
| `--info-edge` | 5.16, 5.43, 4.68, 5.43 | 7.23, 7.23, 6.52, 5.86 |
| `--muted-fg` | 6.42, 6.76, 5.82, 6.76 | 6.46, 6.46, 5.82, 5.23 |
| `--placeholder-fg` | 6.42, 6.76, 5.82, 6.76 | 6.46, 6.46, 5.82, 5.23 |

Borders are `#8a847a` (light) and `#a39d93` (dark) at 27% and 40% alpha.

`--warn-bg` is used for borders and badges only, never as text on a surface; there it needs 3:1.
