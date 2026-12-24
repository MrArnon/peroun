---
id: P2-T39
title: "Exact values instead of Default"
plan: plan-2d-feedback
status: done
depends_on: [P2-T38]
test_commit: 9f6c20f0029da58f79dfeb55323ff92974ce4300
feat_commit: aa313341339a4465a2be31dd378900f843e46c2e
---

# P2-T39: Exact values instead of Default

Lane A, third task (after P2-T38). Spec: `docs/specs/2026-12-24-feedback-pass.md` (Exact values).
Plan: `docs/plans/plan-2d-feedback.md`. The Settings view's own wording belongs to P2-T44 (Lane C
owns `SettingsView.tsx`).

## Files

- Create: `app/ui/src/chat/values.ts`
- Modify: `app/ui/src/chat/Composer.tsx`, `app/ui/src/agent-types.ts`, `sidecar/src/protocol.ts`,
  `sidecar/src/claude/backend.ts`, `app/ui/src/workspace/NewSessionDialog.tsx`,
  `app/ui/src/profiles/ProfilesPanel.tsx`, `app/ui/src/profiles/ProfileForm.tsx`,
  `app/src-tauri/src/commands.rs`, `app/src-tauri/src/agent/commands.rs`,
  `app/src-tauri/src/agent/mod.rs`, `app/src-tauri/src/lib.rs`
- Tests: `app/ui/tests/pills/exact-values.test.tsx`, `app/ui/tests/wording/no-product.test.tsx`,
  `sidecar/tests/version-wording.test.ts`, `app/src-tauri/tests/agent_not_found.rs`
- Existing tests to update (by the test author, in this lane): `app/ui/tests/models/models.test.tsx`
  (the "Effort: Default" pill and its `/^Default\s*effort$/` text),
  `app/ui/tests/models/models-before-prompt.test.tsx` (the "Model: Default" pill),
  `sidecar/tests/claude-profile-env.test.ts` (the "Could not determine …" message)
- Changelog: `changelog.d/exact-values.changed.md`

## Behaviour

- Pills show what runs: the model's own name, "Medium effort", "Manual". "Default" is never a pill's
  visible value; the agent's default and "from your agent settings" appear only in tooltips,
  descriptions and menu notes.
- For the agent's "default" row the pill shows the model that row resolves to.
- A value the agent has not reported reads "Model" or "Effort", and says "not reported" in its
  accessible name and tooltip.
- Peroun's own in-app text names no agent product or model family (no "Claude", "Opus", "Sonnet" or
  "Haiku"); names the agent reports for its models are data and show as reported.

## Interfaces

`app/ui/src/chat/values.ts`:

```ts
export const DEFAULT_ROW = "default";
export const NOT_REPORTED = "not reported";
export function modelName(models: ModelOption[], current: string | null): string | null;
export function effortName(level: string): string;
```

`ModelOption` (sidecar and UI) gains `resolvedModel?: string`, which the sidecar now passes on from
the agent's row instead of dropping it.

Rust (`peroun_lib`, re-exported from `lib.rs`):

```rust
pub const AGENT_NOT_FOUND: &str;              // used by the agent start error
pub fn agent_not_found_in(places: &[String]) -> String; // used by the terminal resume error
```

## Rulings

1. `modelName(models, current)`: null for a null `current`; `current` itself when no row has that
   value; the row's `displayName` when its value is not `DEFAULT_ROW`. For the `DEFAULT_ROW` row: the
   `displayName` of another row with the same non-empty `resolvedModel`; else its `resolvedModel`;
   else its `displayName`.
2. `effortName`: low "Low", medium "Medium", high "High", xhigh "Extra high", max "Max"; any other
   level with its first letter upper-cased.
3. **Model pill.** Known: visible text the name; accessible name `Model: <name>`; title "Model", or
   "Model, your agent's default" when `current` is `DEFAULT_ROW`. Unknown (rows listed, no current):
   visible "Model"; name "Model: not reported"; title "The agent has not reported its model yet".
4. **Model menu.** The `DEFAULT_ROW` item is labelled `modelName(models, "default")`; its detail is
   "Your agent's default", followed by " · " and the agent's description when it has one. Other items
   as in 0.4.0.
5. **Effort pill.** Known: visible `<effortName>` then the suffix "effort"; name
   `Effort: <effortName>`; title "Effort". Unknown (the current row has levels, no effort): visible
   "Effort" with no suffix; name "Effort: not reported"; title
   "The agent has not reported its effort level yet".
6. **Mode pill.** Visible text is the mode label only (no "(from your settings)" span). The
   accessible name stays as in 0.4.0, `Mode: <label> (from your settings)` when the mode came from
   settings, so existing tests keep working. Title: the unavailability note when there is one, else
   "Permission mode, from your agent settings" when from settings, else "Permission mode". When from
   settings and without a note, `aria-describedby` points to hidden text
   "From your agent settings".
7. **Wording.** New session dialog, the mode field hint: "What the agent may do without asking. Use
   my settings keeps the mode from your agent's own settings." Profiles panel, the inherit hint:
   "Uses your agent's own settings." Profile form, Advanced tier fields, labelled
   "Large tier model", "Medium tier model" and "Small tier model" (for the stored keys `opus`,
   `sonnet`, `haiku`, which do not change). Connection-type names (API key, gateway, cloud
   platforms) are out of scope here; see the plan's open question.
8. **Sidecar errors.** "Could not determine the agent CLI version; connection profiles need 2.1.327
   or newer" and "Agent CLI <x.y.z> is too old for connection profiles; update to 2.1.327 or newer",
   where `<x.y.z>` is only the numeric version the CLI printed.
9. **Rust errors.** `AGENT_NOT_FOUND` is "The agent CLI was not found; install it and make sure it is
   on your PATH". `agent_not_found_in(places)` is "The agent CLI was not found. Looked in: " plus the
   places joined with ", ". The in-source unit test `start_without_claude_is_a_clear_error` asserts
   the old text; the implementer updates that assertion (the test author cannot see it).

## Tests

UI, `pills/exact-values.test.tsx` (`ChatView` with pushed `models` events):

- `default_row_shows_the_model_it_resolves_to`: rows `default` (displayName "Default (recommended)",
  resolvedModel "m-big-1") and `big` (displayName "Big 1", resolvedModel "m-big-1"), current
  "default": the pill is named "Model: Big 1", shows "Big 1" and not "Default", title
  "Model, your agent's default"; without the `big` row it shows "m-big-1".
- `menu_names_the_default_row_by_its_model`: the open menu has two items named "Big 1"; the first's
  description starts "Your agent's default".
- `effort_pill_shows_the_level`: effort "medium" on a row with levels: name "Effort: Medium",
  visible text "Medium effort".
- `unknown_values_say_not_reported`: current null gives "Model: not reported" with the title above;
  a row with levels and effort null gives "Effort: not reported", visible "Effort".
- `mode_pill_shows_only_the_mode`: a mode from settings: the pill named
  "Mode: Manual (from your settings)" has visible text "Manual" only, title
  "Permission mode, from your agent settings", and its description includes
  "From your agent settings".
- `values_helpers`: `modelName` and `effortName` per rulings 1 and 2, including an unknown `current`
  returned as is.

UI, `wording/no-product.test.tsx`:

- `ui_text_names_no_product`: render the New session dialog, the Profiles panel with "Use my
  settings" selected, a gateway profile form with Advanced open, and a composer with mode, model and
  effort pills; no text node and no `title`, `aria-label` or `placeholder` matches
  `/Claude|Opus|Sonnet|Haiku/`; the three tier fields are labelled "Large tier model",
  "Medium tier model" and "Small tier model".

Sidecar, `version-wording.test.ts`:

- `version_errors_name_no_product`: with a version function returning null for a profile start
  that strips auth, the rejection is the ruling 8 text; with "2.1.300 (Claude Code)" it is
  "Agent CLI 2.1.300 is too old …"; neither contains "Claude".

Rust, `agent_not_found.rs`:

- `agent_not_found_names_no_product`: `AGENT_NOT_FOUND` and
  `agent_not_found_in(&["/a".into(), "/b".into()])` contain "agent CLI" and not "Claude"; the
  second ends with "Looked in: /a, /b".

## Steps

- [ ] Write the tests above and update the listed existing tests, in a sparse worktree.
- [ ] Run `npm run --workspace app/ui test:run -- tests/pills tests/wording tests/models`,
  `npm run --workspace sidecar test:run -- tests/version-wording.test.ts
  tests/claude-profile-env.test.ts` and `cargo nextest run -p peroun --test agent_not_found`; they
  fail. Commit `test(P2-T39): …`.
- [ ] Implement rulings 1–9.
- [ ] The commands pass, and so do the existing modes, models and profiles suites.
- [ ] `cargo xtask check` passes.
- [ ] Changelog fragment ("Pills show the exact model, effort and mode instead of Default; the
  app's own text names no particular agent.") and `feat(P2-T39): …`.

## Owner decision (2026-12-24, binding)

Connection-type choices and their hints name no provider or cloud ("Anthropic API key", "Amazon
Bedrock", "Google Vertex AI", "AWS configuration" go). They are labelled by what they need, for
example "API key", "Agent account sign-in", "Gateway URL", "Cloud model service (region and
credentials profile)", "Cloud model service (project and region)". The stored profile kinds and
the settings they produce are unchanged; only visible text changes. A test asserts no visible
string in the profile form or the connection list contains a provider or cloud name.
