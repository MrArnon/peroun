# Design pass — design

## Intent

Peroun works; now it should be pleasant to use for many people, not only for developers who
tolerate bare panels. The user's order of priorities is explicit: **fast and lightweight first,
polish second**. References they named: VS Code and the Claude Desktop app. They left the
direction to the builder.

## Goals

1. A coherent look in light and dark: one type scale, one spacing scale, surface levels, a single
   accent, clear status colours; everything from the existing theme tokens.
2. A familiar shell: activity bar, resizable sidebar, tab strips per pane, status bar.
3. A calm chat: a readable centred column, user messages set apart, compact tool rows, clear cards
   and a composer that shows what will happen (mode, profile).
4. Every empty or waiting state explains itself and offers the next action.
5. Keyboard first: every action reachable by keyboard, with shortcuts for the common ones.
6. Stays light: a measured bundle budget enforced by the quality gate.

## Non-goals

A custom title bar; drag-and-drop of tabs between panes; animations beyond short fades and
expands; theming beyond light and dark; any new runtime UI library.

## Anti-goals

- A slower start, a larger first bundle than the budget, or jank while streaming.
- Web fonts, icon fonts, images loaded from anywhere, or CSS frameworks.
- Copying another product's brand: no logos, product names, brand colours or icon artwork from VS
  Code or the Claude Desktop app. They are references for layout and feel only.
- Colour that carries meaning on its own (status always has text or a shape too).

## Approaches

| Approach | Trade-off |
| --- | --- |
| VS Code shell (activity bar, tab groups, status bar) | familiar and dense; reads as developer-only |
| Claude Desktop calm (one roomy column, soft sidebar) | friendly; fights side-by-side sessions |
| **Hybrid (chosen)**: VS Code structure, calm chat inside each pane | keeps the power, pleasant to read |

The user handed the choice to the builder; the hybrid was chosen because Peroun's reason to exist is
several sessions side by side, and the reading experience is where most time is spent.

## Design

### Budgets (enforced)

- Initial JavaScript ≤ 170 KB gzipped (today 156 KB); CSS ≤ 20 KB gzipped (today 3.4 KB); the
  terminal stays a lazy chunk. A new `cargo xtask check` step builds the UI and fails above budget,
  naming the chunk.
- No new runtime dependencies. Icons are an inline SVG set of at most 24 icons in one module,
  drawn on a 16 px grid with `currentColor` strokes; paths may be taken from Lucide (ISC,
  allowlisted) with attribution in `THIRD_PARTY_NOTICES.md`, or drawn by hand. Raised to 26 by
  Plans 3 to 6 and to 27 by Plan 8, spec Decision 4.
- Motion: 120 ms opacity or height transitions only; none under `prefers-reduced-motion`.
- Long lists stay virtualized; streaming re-renders only the streaming item (already true).

### Foundations

- **Type:** the system UI font stack and the system monospace stack. Scale (px): 11 caption,
  12 small, 13 UI base, 14 chat body, 16 section title, 20 empty-state title. Chat body line height
  1.55; UI 1.35. Numbers in status and counters use tabular figures.
- **Spacing:** a 4 px grid; tokens `--space-1` … `--space-6` = 4, 8, 12, 16, 24, 32.
- **Radius:** 4 (controls), 8 (cards, composer), 999 (pills, status dots).
- **Colour tokens** (extend the existing `--*-fg`/`--*-bg` pairs, both themes, AA): `--bg`
  (window), `--surface-1` (sidebar, panes), `--surface-2` (cards, composer, hover), `--overlay`
  (dialogs), `--border`, `--border-strong`, `--fg`, `--muted-fg`, `--accent` + `--accent-fg`,
  `--focus` (2 px ring), status `--ok`, `--warn`, `--danger`, `--info` with matching `-bg` tints;
  diff `--add-bg`, `--del-bg`. Light uses near-white surfaces and dark near-black, low-saturation
  neutrals with one blue accent; no pure black or pure white text on its background.
- **Elevation:** borders instead of shadows, except one soft shadow for dialogs and menus.

### Shell

- **Activity bar** (44 px, left): icon buttons with tooltips and accessible names — Sessions,
  Profiles; Settings at the bottom. Room for Plugins (Plan 3) and Configuration
  (Plan 8). The active item has an accent marker.
- **Sidebar** (resizable 220–480 px, collapsible with ⌘B / Ctrl+B, width remembered): a header with
  the view title and actions; a search field with a shortcut hint; rows with two lines (title;
  repository · relative time) and, for live sessions, a status dot plus status word.
- **Panes:** each pane has its own tab strip (icon by kind: chat, terminal, transcript; title;
  close button on hover and for the active tab; a dot for unseen activity). The focused pane has a
  subtle accent line. Split adds a pane next to the focused one.
- **Status bar** (24 px, bottom): index status, the focused session's mode, and its profile when
  not the default; quiet text, accent only for warnings. The theme switch lives only in Settings →
  Appearance, at the user's request.
- **Empty states:** no sessions open — a centred block with the app name, a one-line explanation
  and two buttons: "New session" and "Open a recent session" (the five most recent as a list). An
  empty pane says "This pane is empty" with the same two actions plus "Move the current tab here".
  An empty history says how sessions get there.

### Chat

- The message column is centred, max width 760 px, with comfortable side padding; it widens to the
  pane on narrow panes.
- **User messages:** a `--surface-2` bubble aligned to the end, max 80 % width.
  **Assistant:** plain text on the pane background, Markdown typography (headings, lists, tables,
  code blocks with a mono font and `--surface-2` background, inline code chips).
- **Thinking:** collapsed "Thinking" disclosure in muted text.
- **Tool calls:** one compact row each — tool icon, tool name, one-line summary, status (running
  spinner, done check, error mark) — expanding to input and result. Consecutive read-only tool
  calls (Read, Glob, Grep, LS) group into one row "Read 4 files" that expands to the list.
- **Diffs:** a bordered block with file path header, line gutter and `--add-bg`/`--del-bg` rows, the
  existing line cap.
- **Cards** (permission, question, plan): a bordered `--surface-2` card with a coloured left edge
  (permission `--warn`, question `--info`, plan `--accent`), a title line, the content, and buttons
  with one primary (filled accent) and the rest secondary; answered cards collapse to one muted line.
- **Hooks and notices:** muted single lines (already collapsed); warnings in `--warn` with an icon.
- **Composer:** a rounded `--surface-2` box pinned to the bottom of the pane: multi-line input that
  grows to 40 % of the pane; below it a toolbar with the permission mode as a pill menu, the profile
  name, and the send button (becomes Stop while running); slash suggestions as a popover list.
- **Header:** session title, repository and branch, profile pill; the cwd in the tooltip.

### Attention

Added at the user's request (acceptance criterion): every session shows when it needs the user.

- **States.** Each chat session carries one attention state: *needs you* (a permission, question
  or plan request is waiting), *finished* (a turn ended while the session was not shown),
  *failed* (a turn ended with an error, or the session closed unexpectedly while not shown), or
  none. *Needs you* outranks the others and lasts until the request is answered or cancelled;
  *finished* and *failed* clear when the tab is shown.
- **Where it shows.** The tab and the Live sessions row get a coloured marker with an icon and a
  text label (warn colour for *needs you*, ok for *finished*, danger for *failed*), never colour
  alone. The status bar shows "N need you" when any session waits; clicking it shows the first.
  The dock or taskbar badge shows the number of sessions that need the user where the platform
  supports a badge.
- **System notifications.** When the window is not focused and a session enters *needs you*,
  *finished* or *failed*, the app posts one local OS notification: the session title and the
  state ("needs your input", "finished", "failed"). Notifications never carry agent or user text
  (it may hold sensitive data). They are on by default and can be turned off in Settings →
  Notifications; the OS permission prompt appears only when the first notification would be sent.
  No sound of our own. Notifications are local, through the OS; nothing leaves the machine.

### Dialogs and forms

New session and Profiles become proper dialogs on `--overlay` with a title, grouped fields with
labels and help text, inline validation messages, and primary/secondary buttons; the existing focus
trap stays.

### Keyboard

⌘N / Ctrl+N new session; ⌘K / Ctrl+K focus search; ⌘\ / Ctrl+\ split; ⌘W / Ctrl+W close tab (with
the existing confirmation); ⌘1–⌘4 / Ctrl+1–4 focus pane; ⌘B / Ctrl+B toggle sidebar; Esc closes
popovers and dialogs. Shortcuts show in tooltips and menus (see call 6 below).

## Constraints

Global constraints of the project apply (licenses, no network, inert rendering of agent text,
synthetic test data). Accessible names already pinned by blind tests must keep working: change
markup freely, but keep each existing role and accessible name (add new ones beside them).

## Calls made while writing this design (check these)

1. **Views.** The activity bar has Sessions, Profiles and Settings (no separate Live item). The
   Sessions view is today's sidebar: a Live section on top, then history grouped by repository.
   Transcripts open as ordinary tabs (several may be open); the permanent transcript tab goes away.
2. **Split and empty panes.** Split adds an empty pane next to the focused one (the user liked
   starting a new session there); the empty pane shows its empty state. Closing a pane's last tab
   keeps the pane only when it is the only pane, otherwise the pane closes. Saved layouts from
   before this change load with unknown fields ignored; anything unusable falls back to one pane.
3. **Status bar and composer.** Index status comes from `indexStatus()`; the mode pill changes the
   mode live through `agentSetMode` (it exists); the profile is shown read-only. Slash suggestions
   show command names only — the agent does not supply descriptions.
4. **Data.** Rows use the existing `cwd`, `gitBranch` and `updatedMs`; a live session shows its
   branch when the index knows it. "Unseen" means new assistant output arrived in a tab that is
   not the active tab of a focused pane; it clears when the tab is shown.
5. **Budget measurement.** The gate runs the Vite production build and gzips each chunk;
   "initial" is every script `index.html` loads directly, lazy chunks are reported but not
   counted. Node is already part of the gate. If a change goes over budget, the change adapts.
6. **Shortcuts.** The app defines its own native menu, so ⌘W/Ctrl+W closes the tab (not the
   window) and ⌘Q quits; menu items show the shortcuts. Shortcuts with ⌘ or Ctrl work everywhere,
   including while typing in the composer; only bare keys (none today except Esc) are ignored in
   inputs.
7. **Tool grouping.** Two or more consecutive read-only tool calls (Read, Glob, Grep, LS) render as
   one group row in live chat and in replay alike; a running call may join a group and the count
   updates. One call alone renders as a normal row. Grouping is rendering only; the reducer's items
   do not change, so existing tests on tool items keep holding.

8. **Attention.** States come from events the UI already receives (`permissionRequest`,
   `questionRequest`, `planRequest`, `requestCancelled`, `turnEnd`, `error`, `closed`), not from
   new sidecar work. Notifications use the official Tauri notification plugin (Apache-2.0/MIT);
   the badge uses the window badge API where it exists (no Windows overlay icon in this pass).

## Left to the builder

Exact hex values (within the token rules and AA), icon drawings, the tooltip implementation (title
attribute or a small component), the order of tasks, and whether the activity bar's Profiles view
replaces the current profiles panel placement.
