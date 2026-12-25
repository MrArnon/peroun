# Plan 3d verification (0.6.1, mode colours)

- Date: 2026-12-25
- Machine: Apple-silicon Mac; demo build in Playwright Chromium for the visual check; Linux checks
  in Docker; Windows compile and clippy through the x86_64-pc-windows-gnu target in Docker
- Commit range: the 0.6.0 release (`25a3c4c97561f12a8becb6a4adc524b9299c1b5b` on `main`) through
  `665298789728ac44d01c306f2d658c9d4942fd96` on `lane/p3d-1`
- Plan: [plan-3d-mode-colours.md](../plans/plan-3d-mode-colours.md); tasks P3-T39 and P3-T40

## Tasks

| Task | Commits | Evidence |
| --- | --- | --- |
| P3-T39 Colour the message box and mode pill by mode | test `975ed0a7688ee7377f5f57b661ce2b85e9d557c5`, merged `a4cbf6a3dcdd704cbcf2005d2ba28cfc8f1a857e`, feat `871701a52919b1de36ca509caae89e3c89c490d4`, test contract `e8cbac2768e0bef32d8031b2b49d5b57cf11eccf`, fix `2d97e8ac5d748eb45c171187d9e65a529755986e` | One review round: a Critical (the model and effort pills were coloured, as they share the mode pill's class) and an Important (the pill lost its hover), both fixed in `2d97e8a`; re-review Ready |
| P3-T40 Verification and 0.6.1 | `998adb5441177563c4e3f70d1a282cfc830204c1` (the `modes` demo scene), `665298789728ac44d01c306f2d658c9d4942fd96` (focus outline in forced colours) | The checks below |

The test-contract change keeps the two per-mode variables (`--mode-color`, `--mode-tint`) on the
composer rules; the blind test `colour_stays_on_the_composer` covers their scope.

## Gates

Run on `6652987`.

| Check | Result |
| --- | --- |
| `cargo xtask check` on macOS | Pass (884 tests; app core 84.8 % lines) |
| `cargo xtask linux` (Debian bookworm container) | Pass (882 tests) |
| `cargo xtask windows-check` (x86_64-pc-windows-gnu) | Pass |
| CI and the release workflow | CI on `ci/p3d-7a007e7` passes on macOS, Windows and Linux. The release workflow now builds both macOS targets on one runner (`9d054ce`), since hosted capacity dropped a macOS job on two of three 0.6.0 runs. |
| Bundle, initial JavaScript (gzip -9; limit +0.3 KiB) | 173,620 B at 0.6.0, 173,743 B now: +123 B |
| Bundle, initial CSS (gzip -9; limit +0.4 KiB) | 8,872 B at 0.6.0, 9,226 B now: +354 B |
| `cargo xtask check` bundle report | 169.9 KB JS, 9.0 KB CSS |
| Product-name sweep | Pass: brand words appear only in code identifiers |

## Value check

Each formula was evaluated in the page and read back with `getComputedStyle`, then converted to
sRGB and compared with the token in the matching theme. No channel differs.

| Formula | Expected | Computed |
| --- | --- | --- |
| Plan, light: `oklab(from #005FB8 clamp(.4, l, .56) a b)` | `#005fb8` | `#005fb8` |
| Plan, dark: `oklab(from #0078D4 clamp(.64, l, .8) a b)` | `#2b8fed` | `#2b8fed` |
| Bypass, light: `oklch(from #ce2325 l c calc(h - clamp(0, h - 20, 40) * clamp(0, 61 - h, 1)))` | `#ce1f3c` | `#ce1f3c` |
| Bypass, dark: the same on `#F85149` | `#f84e5d` | `#f84e5d` |
| Auto, both themes: constant | `#c6613f` | `#c6613f` |
| Accept edits: `var(--fg)` | `--fg` | `--fg` |

## Screens and findings

`modes`, `chat`, `attention` and `mode-menu`, light and dark, at 1280×800 and 900×700, focused and
unfocused; forced colours and increased contrast once each; the bypass tab in both themes. No
console errors. Contrast, rendered with the tints composited: pill and box focus edge at least
3.3:1, pill label at least 10.7:1, all above their 3:1 and 4.5:1 limits. A scan of 138 elements
found no mode colour outside the message box and its pill. Screenshots stay outside the
repository, in `/tmp/peroun-3d-shots/`.

| Id | Finding | Outcome |
| --- | --- | --- |
| F1 | In forced colours a focused message box looked like one at rest (the system drops shadows and forces the border) | Fixed in `6652987`: a 2 px `Highlight` outline on the focused box |
| F2 | At 900×700 with four panes the pill is wider than its box and its edge is cut; the model and effort pills did the same in 0.6.0 | Accepted: not caused by the colours; truncating would hide the mode's name |
| F3 | A background tab's textarea is not re-measured, so a placeholder line can be cut | Not fixed: a behaviour change needs a blind test; follow-up |

## Clash with the attention colours

Auto's orange and the bypass red sit near the "Needs you" amber and "Failed" red. The maintainer
accepted this. They stay apart by shape (attention is a filled badge; a mode is an outline, a
light tint and a small dot or check icon), by place (attention on tabs, Live rows, the status bar
and the dock; a mode only on the message box and its pill) and by words ("Needs you" or "Failed"
against the mode's name, with the accessible name "Mode: …"). In forced colours both lose their
colour and stay apart the same way.

## Manual checks added

A "Mode colours (0.6.1)" list in
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md): switching modes with the pill and
with Shift+Tab in both themes; the box's edge under Windows high contrast and macOS increased
contrast; a screen reader announcing the mode by name only.

## Known limits

- At 900×700 with four panes, the pill and the model and effort pills overflow their box (F2).
- The textarea of a background tab is not re-measured (F3).

## Follow-ups

- Re-measure a message box's height on a width or visibility change, for background tabs
  (Plan 4 follow-up).

## Open: maintainer

Each needs a person at a real desktop; steps are in the "Mode colours (0.6.1)" list of
[P2-T16](../tasks/P2-T16-manual-checks-on-a-real-desktop.md).

1. Switch modes with the pill and Shift+Tab in light and dark: the colour follows at once.
2. High contrast (Windows) and increased contrast (macOS): the box keeps a visible edge.
3. A screen reader announces the mode by name only.
