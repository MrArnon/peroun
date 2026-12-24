# Feedback pass (Plan 2d)

Status: directions agreed with the user on 2026-12-24 (feedback on 0.4.0, recorded in
[plan-2d-feedback.md](../plans/plan-2d-feedback.md)); the calls marked below are the planner's.

## Intent

Daily use of 0.4.0 showed eight rough edges: the composer hides the model, effort and mode until
the first message; pills say "Default" instead of what runs; replies appear only when a whole
message is done; tabs cannot be dragged between splits; nothing shows how full the context window
is; every repository group starts open; the hidden-repositories list looks like information when
it is empty; and a "(NO FOLDER)" group sits among the repositories, full of sessions that never
got a message. This pass fixes them and releases 0.4.2. Fast and lightweight stays the first goal.

## Goals

1. A session shows its real mode, model and effort as soon as it opens, and each can be changed
   before the first message.
2. Pills and settings show the effective value ("Medium", the model's own name); "default" appears
   only in a tooltip or a menu note.
3. Replies stream as they are written, thinking included.
4. Tabs can be dragged within a pane, to another pane, or onto a pane's edge to split; the keyboard
   can do the same.
5. A slim bar under the composer shows the share of the context window in use.
6. Repository groups start collapsed (a setting, on by default); a group the user opens stays open.
7. Settings shows a one-line hint when nothing is hidden, and the list only when something is.
8. Sessions without a folder sit in an "Other sessions" group, last and collapsed; sessions with
   no messages leave the list but stay searchable.

## Non-goals

Plugins and MCP (Plan 3), viewers (Plans 4 and 5), other providers (Plan 6). Dragging Live rows or
history rows into panes. Splitting a pane top and bottom (panes are columns). A per-category
context breakdown. Screenshots or browser checks for this release.

## Anti-goals

- Any model call, token or extra network request to learn models, effort, mode or context use.
- Sending or offering `bypassPermissions`.
- "Default" as the visible value of a pill.
- A brand or product name in in-app text (Peroun is for any agent and model).
- A heavier start: initial JavaScript stays at or under 170 KiB gzip -9, CSS at or under 20 KiB.
- A drag-and-drop library or any new runtime dependency beyond the two parse-only GFM packages that
  replace `remark-gfm`.

## Design

### Values at session open (P2-T38)

The agent answers its model list at open (Plan 2c), but its init frame, which carries the model,
mode and effort, arrives only with the first turn. Until then the sidecar makes the best local
guess and the agent's own report replaces it when it comes:

- **Mode.** A requested mode shows at once. With "Use my agent settings" the sidecar reads the
  agent's settings files locally (`resolveSettings` with the trust filter
  `filterEscalatingDefaultMode`, the SDK's own merge engine) and reports that mode; with no
  `defaultMode` set it is Manual.
- **Model.** A pick, else the profile's default model, else the settings files' `model`, else the
  agent's "default" row.
- **Effort.** A pick, else the init frame's effort, else the agent's applied effort
  (`getSettings().applied.effort`, asked over the control channel), else the profile's and then the
  settings files' `effortLevel`; clamped to the levels the model offers.

All three reads are local, bounded by a 3-second timeout, and never block the session; a failed
read leaves the value unknown.

### Exact values (P2-T39)

The model pill shows the model's own name; for the agent's "default" row, the name of the row it
resolves to (or the resolved id). The effort pill shows "Medium effort". The mode pill shows only
the mode; "from your agent settings" moves to the tooltip and the description. A value the agent
has not reported reads "Model" or "Effort" with "not reported" in the name and tooltip. The same
rule sweeps product names out of in-app text: settings, dialogs, profile tiers, sidecar and host
errors.

### Streaming (P2-T40)

Root cause, from the SDK's own typings: while streaming, the agent sends one assistant message per
content block, all sharing the API message id ("content typically holds the single block this
message delivers"). The chat reducer replaces the reply with each of these, which drops the blocks
before it and marks the reply finished, and then ignores every later text delta for that id. So text
shows only when each block completes, and thinking is never streamed (its deltas are not mapped).

Fix: the sidecar merges the per-block messages of one id and says how many blocks it has seen;
deltas carry their block index, thinking deltas are mapped, subagent stream events are kept out of
the main reply, and deltas are coalesced to at most one event per block every 50 ms. The reducer
accepts a delta for a later block after a finished one. While thinking streams, its collapsed
disclosure shows a one-line live preview.

### Drag tabs (P2-T41)

A tab moves with the mouse once dragged 4 px: over a tab strip a marker shows the insertion point;
over a pane's body its outer quarters (left, right) show a split marker and the middle a "move here"
outline. Escape cancels. Alt+Shift+Left and Right move the focused tab one place, across to the
neighbouring pane at a strip's end. "Move here" in an empty pane stays. Room in the bundle comes
from parsing GFM without its stringify half.

### Context bar (P2-T42)

From usage the agent already sends: the latest main-loop assistant message's input, cache and
output tokens, against the context window the turn's result reports for the model. A 3 px bar
under the composer, hidden until both are known; tooltip "Context: 84,213 of 200,000 tokens
(42%)"; at 80 % or more the fill turns lightning gold and a visible "85% context" with a warning
icon appears. The bar is a `meter` for assistive technology.

### Sidebar groups (P2-T43, P2-T45) and the hidden list (P2-T44)

Settings → Sessions gets "Collapse repository groups by default", on. With it on, a group is
collapsed unless the user opened it; with it off, as in 0.4.0. Sessions with no folder form "Other
sessions", always last and collapsed until opened, without a hide menu. Sessions with no user
message are left out of the list, not out of search. When nothing is hidden, Settings shows one
hint line instead of a heading and an empty-list sentence.

## Constraints

Global constraints of earlier plans apply (licenses, no network or telemetry, inert agent text,
synthetic test data, secrets in the keychain). Light and dark follow the OS; AA contrast for text,
3:1 for meaningful graphics; colour never the only signal; motion only without
`prefers-reduced-motion`. Existing roles and accessible names stay unless a task changes them.

## Calls made while writing this design (check these)

1. Open-time mode and model come from the SDK's local settings merge; effort from the agent's
   `getSettings()`, a method the SDK ships but leaves out of its public typings, used only when
   present.
2. On Windows the display-only settings read skips the registry policy (reg.exe can block the
   sidecar for seconds); the agent's own report corrects it at the first turn.
3. The mode pill's accessible name keeps "(from your settings)"; only the visible text drops it.
4. Unknown values read "Model" or "Effort", named "… not reported".
5. Profile tier labels become "Large tier model", "Medium tier model" and "Small tier model".
6. Deltas are coalesced every 50 ms; thinking shows a one-line preview while it streams and its
   disclosure stays closed until opened.
7. The drag uses mouse events, not HTML5 drag and drop (consistent across the three webviews, no
   window setting); only tabs drag; edges are left and right; edge zones are a quarter of the pane.
8. The keyboard move is Alt+Shift+Left/Right on a focused tab.
9. The context bar is hidden until the window size is known (after the first turn) and turns gold
   at 80 %.
10. "Other sessions" stays collapsed until opened even with the setting off, and cannot be hidden.
11. A session with no user message counts as empty.
12. The bundle room comes from a parse-only GFM plugin (about 6.7 KiB), done in P2-T41.

## Owner decisions (2026-12-24)

- Connection types use generic labels, with no provider or cloud names: they are named by what
  they need (for example "API key", "Agent account sign-in", "Gateway URL", "Cloud model service
  (region and credentials profile)", "Cloud model service (project and region)"). Field labels and
  hints carry the details. Swept in P2-T39 (owner decision: "11 generic").
- The no-brand rule also covers the contributor docs (`AGENTS.md`, `CONTEXT.md`); they are swept in
  P2-T46.
- This pass ships as 0.4.2; Plan 3 (plugins and MCP) ships as 0.5.0.
