---
id: P2-T42
title: "Token and context window bar"
plan: plan-2d-feedback
status: done
depends_on: [P2-T39]
test_commit: 050766649c84e17c75574c6f192089c639eee3af
feat_commit: 9563c24939a90fa4ca0e823b8bd7df778d8cb469
---

# P2-T42: Token and context window bar

Lane A, fourth task (after P2-T39). Spec: `docs/specs/2026-12-24-feedback-pass.md` (Context bar).
Plan: `docs/plans/plan-2d-feedback.md`.

## Files

- Modify: `sidecar/src/claude/map.ts`, `sidecar/src/claude/backend.ts`, `sidecar/src/protocol.ts`,
  `app/ui/src/agent-types.ts`, `app/ui/src/chat/reducer.ts`, `app/ui/src/chat/sessionStore.ts`,
  `app/ui/src/chat/ChatView.tsx`, `app/ui/src/chat/Composer.tsx`
- Create: `app/ui/src/chat/ContextBar.tsx`, `app/ui/src/chat/context-bar.css` (imported by
  `ContextBar.tsx`)
- Tests: `sidecar/tests/context-usage.test.ts`, `app/ui/tests/context-bar/context-bar.test.tsx`,
  `app/ui/tests/context-bar/context-bar-css.test.ts`
- Changelog: `changelog.d/context-bar.added.md`

## Behaviour

- Under the composer, a 3 px bar shows how much of the model's context window the conversation
  uses. Its tooltip gives the tokens. At 80 % or more the fill turns lightning gold and a short
  visible note with a warning icon appears.
- The numbers come only from usage the agent already sends with its messages and turn results; no
  request is made for them (never `getContextUsage()`).
- The bar is absent until both the tokens in use and the window size are known, which is after the
  first turn's result.

## Interfaces

New event (sidecar `protocol.ts`, mirrored in `agent-types.ts`):

```ts
| { kind: "contextUsage"; usedTokens: number; windowTokens: number | null }
```

UI state and component:

```ts
// ChatState gains:
context?: { usedTokens: number; windowTokens: number | null };
// Composer gains the prop:
context?: { usedTokens: number; windowTokens: number | null } | null;
// app/ui/src/chat/ContextBar.tsx
export const NEAR_LIMIT_PERCENT = 80;
export function contextPercent(usedTokens: number, windowTokens: number): number;
export function ContextBar(props: { usedTokens: number; windowTokens: number }): JSX.Element;
```

## Rulings

1. **Tokens in use** (sidecar map state): from an assistant message whose `parent_tool_use_id` is
   null or absent and whose `message.usage` is an object, the sum of `input_tokens`,
   `cache_creation_input_tokens`, `cache_read_input_tokens` and `output_tokens` (a missing or
   non-number field counts 0). When the sum is above 0 it becomes the tokens in use, and a
   `contextUsage` event follows that message's `assistantMessage`. Subagent messages never count.
2. **Window** (on `result`): the `contextWindow` of `modelUsage[<model of the latest init>]` when
   present; else of the `modelUsage` entry with the largest
   `inputTokens + cacheReadInputTokens + cacheCreationInputTokens`; only a number above 0 counts.
   When the window is found and the tokens in use are known, a `contextUsage` event comes right
   before the `turnEnd`.
3. **Compaction**: `system/compact_boundary` with a numeric `compact_metadata.post_tokens` sets the
   tokens in use to it and emits `contextUsage` with the current window; without it, nothing.
4. **Model change**: an init frame naming a model other than the previous init's, or a successful
   `setModel` in the backend, makes the window unknown: when tokens in use are known it emits
   `contextUsage` with `windowTokens: null`, so the bar hides until the next result.
5. **Reducer**: `contextUsage` sets `context` to `{ usedTokens, windowTokens }`. `carry` in
   `sessionStore.ts` keeps the new session's own `context`, never the old one's.
6. **Composer** renders `<ContextBar>` after the composer box, inside `.composer`, only when
   `context.windowTokens` is a number above 0. `ChatView` passes `state.context`.
7. `contextPercent` is `Math.round(usedTokens * 100 / windowTokens)`. Numbers in text use
   `toLocaleString("en-US")`.
8. **DOM.** A wrapper `div.context-bar` with `title` "Context: <used> of <window> tokens (<p>%)"
   and `data-near` when `p >= NEAR_LIMIT_PERCENT`. Inside, `div.context-track` with `role="meter"`,
   `aria-label="Context window"`, `aria-valuemin` 0, `aria-valuemax` 100, `aria-valuenow`
   `min(p, 100)` and `aria-valuetext` "<p>% used, <used> of <window> tokens", plus ", nearly full"
   when near; in it `div.context-fill` with inline `width: <min(p, 100)>%`. When near, a
   `span.context-note` holds the warning icon and the text "<p>% context".
9. **CSS** (`context-bar.css`): track 3 px high on `var(--border)`; fill `var(--accent-bg)`; near
   fill `var(--warn-bg)` (`.context-bar[data-near] .context-fill`); note in `var(--muted-fg)` at
   `var(--text-caption)`; a width transition only inside
   `@media (prefers-reduced-motion: no-preference)`. Only `var(--…)` colours.

## Tests

Sidecar, `context-usage.test.ts` (`mapMessage` with synthetic frames, and the backend for ruling 4):

- `usage_from_the_main_loop_message`: an assistant message with usage input 1000, cache creation
  200, cache read 3000, output 50 maps to `assistantMessage` then
  `{ kind: "contextUsage", usedTokens: 4250, windowTokens: null }`; the same with
  `parent_tool_use_id: "tool-1"` adds no `contextUsage`.
- `window_from_the_current_model`: init model "m-a", then a result whose `modelUsage` has "m-a"
  (window 200000) and "m-small" (window 100000, more tokens): `contextUsage` with
  `windowTokens: 200000` comes right before `turnEnd`; with no "m-a" key, the entry with the most
  input tokens wins.
- `bar_follows_compaction_and_model_change`: after a known window, `compact_boundary` with
  `post_tokens: 9000` emits `usedTokens: 9000` with the same window; an init with another model
  emits `windowTokens: null`; the next result sets the new window; through `createClaudeBackend`, a
  successful `setModel` also emits `windowTokens: null`.
- `no_usage_no_event`: an assistant message without usage, or with all zeros, adds no
  `contextUsage`.

UI, `context-bar.test.tsx` (`ChatView` with pushed events, and `ContextBar` directly):

- `bar_hidden_until_window_known`: after `contextUsage` with `windowTokens: null` there is no
  `meter`; after one with a window there is one.
- `meter_value_and_tooltip`: used 84213 of 200000: `meter` named "Context window",
  `aria-valuenow` 42, `aria-valuetext` "42% used, 84,213 of 200,000 tokens", wrapper title
  "Context: 84,213 of 200,000 tokens (42%)", fill width 42%, no visible note.
- `gold_and_visible_percentage_near_the_limit`: 170000 of 200000: `data-near` set, visible
  "85% context" with an icon, valuetext ending ", nearly full"; 250000 of 200000: `aria-valuenow`
  100, text "125% context".
- `restart_starts_without_old_usage`: after `carry` from a session with usage to a new key, the new
  session shows no bar.

UI, `context-bar-css.test.ts`:

- `fill_contrast_in_both_themes`: `context-bar.css` uses no hex colour; the fill uses
  `var(--accent-bg)` and the near fill `var(--warn-bg)`; reading the tokens from `App.css`, both
  reach 3:1 against `--bg` in the light and dark themes; any transition sits inside
  `prefers-reduced-motion: no-preference`.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace sidecar test:run -- tests/context-usage.test.ts` and
  `npm run --workspace app/ui test:run -- tests/context-bar`; they fail. Commit `test(P2-T42): …`.
- [ ] Implement rulings 1–4 in `map.ts` and `backend.ts`, 5 in `reducer.ts` and `sessionStore.ts`,
  6–9 in `ChatView.tsx`, `Composer.tsx`, `ContextBar.tsx` and `context-bar.css`.
- [ ] The commands pass, and so do the existing chat and composer suites.
- [ ] Rebase onto `main` once P2-T41 has merged (plan, merge order), then `cargo xtask check`
  passes, bundle budget included.
- [ ] Changelog fragment ("A slim bar under the composer shows how full the context window is, with
  the token count in its tooltip.") and `feat(P2-T42): …`.
