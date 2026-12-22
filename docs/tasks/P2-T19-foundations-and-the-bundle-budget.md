---
id: P2-T19
title: "Foundations and the bundle budget"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T18]
test_commit: 0c0d495
feat_commit: null
---

# P2-T19: Foundations and the bundle budget

**Files:** `app/ui/src/App.css` (tokens), `app/ui/src/ui/icons.tsx`, `xtask/src/budget.rs`,
`xtask/src/check.rs`; Tests: `app/ui/tests/design/foundations.test.ts`,
`app/ui/tests/design/icons.test.tsx`, `xtask/tests/budget.rs`.

**Interfaces (Produces):**

- CSS tokens on `:root` and `:root[data-theme="dark"]`: `--space-1`…`--space-6` (4, 8, 12, 16,
  24, 32 px), `--radius-control` 4px, `--radius-card` 8px, `--radius-pill` 999px, `--text-caption`
  11px, `--text-small` 12px, `--text-ui` 13px, `--text-body` 14px, `--text-title` 16px,
  `--text-display` 20px, `--font-ui` (system UI stack), `--font-mono` (system mono stack); colour
  pairs `--surface-1-fg/-bg`, `--surface-2-fg/-bg`, `--overlay-fg/-bg`, `--accent-fg/-bg`,
  `--ok-fg/-bg`, `--warn-fg/-bg`, `--danger-fg/-bg`, `--info-fg/-bg`, `--add-fg/-bg`,
  `--del-fg/-bg`, plus `--focus` (hex) — all hex, as the existing token tests require.
- `icons.tsx` exports `Icon({ name, title? })` and `type IconName` = `"sessions" | "settings" |
  "chat" | "terminal" | "transcript" | "close" | "split" | "plus" | "search" | "send" | "stop" |
  "check" | "error" | "spinner" | "file" | "folder" | "branch" | "chevron-right" | "chevron-down" |
  "warning" | "info" | "dot"` (22 icons): an inline `<svg>` 16×16, `viewBox="0 0 16 16"`,
  `stroke="currentColor"`, `fill="none"`, `aria-hidden="true"` unless `title` is given (then
  `role="img"` and a `<title>`).
- `xtask::budget::{Chunk, measure(dist: &Path) -> Result<Vec<Chunk>, String>,
  check(chunks: &[Chunk], js_kb: u32, css_kb: u32) -> Result<(), String>}`; `Chunk { path:
  String, gzip_bytes: u64, initial: bool }`; initial = referenced by a `<script src>` or
  `<link rel="stylesheet">` in `dist/index.html`. Gate step "bundle budget" runs `vite build` into
  `target/ui-dist` and checks 170 / 20 KB; the error names each chunk over budget.

**Behaviour:** Body text, controls and chat use the type and spacing tokens; no literal pixel font
sizes outside the token blocks. `prefers-reduced-motion: reduce` sets every transition to none.

**Tests:** foundations — `spacing_and_type_tokens_defined`, `all_pairs_meet_aa_in_both_themes`
(extends to the new pairs), `no_literal_font_sizes_outside_tokens`,
`reduced_motion_disables_transitions`; icons — `every_icon_renders_svg_current_color`,
`icon_decorative_by_default_and_titled_when_named`; budget — `measure_marks_initial_chunks`,
`check_names_chunk_over_budget`, `lazy_chunks_not_counted`.
