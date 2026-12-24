---
id: P3-T09
title: "Manager entry, lazy chunk and shared parts"
plan: plan-3-plugins-and-mcp
status: done
depends_on: [P3-T06, P2-T41]
test_commit: 1e1825b523a0d981e9a4a1ca7eaea12fcd8e42a3
feat_commit: 464b9d01666b395b445a59c58d3432af297f920d
---

# P3-T09: Manager entry, lazy chunk and shared parts

The way in: an activity bar item, a sidebar view loaded only when first opened, the folder
selector and tabs, and the parts both panels share. It also gives terminal tabs a title, and makes
the bundle gate enforce the lazy chunk's size.

It waits for P2-T41, which also edits `Workspace.tsx`, `store.ts` and `TabStrip.tsx`.

**Files:** `app/ui/src/workspace/{ActivityBar.tsx,Shell.tsx,Workspace.tsx,store.ts,TabStrip.tsx}`,
`app/ui/src/workspace/{ExtensionsSlot.tsx,mcpProblems.ts}` (new), `app/ui/src/ui/icons.tsx`,
`app/ui/src/api.ts` (`PtyInfo.title`), `app/ui/src/extensions/{ExtensionsView.tsx,api.ts,
icons.tsx,extensions.css}`, `app/ui/src/extensions/parts/{StatusShape.tsx,Switch.tsx,
ActionsMenu.tsx,DetailsFrame.tsx,jobs.ts,Toasts.tsx}`, placeholder panel files
`app/ui/src/extensions/{plugins/PluginsPanel.tsx,marketplaces/MarketplacesPanel.tsx,
mcp/McpPanel.tsx}` (handed to lanes H and I when this task is done), `xtask/src/{budget.rs,check.rs}`;
Tests: `app/ui/tests/extensions/shell/*.test.tsx`, `xtask/tests/budget_lazy.rs`.

## Interfaces

```ts
// workspace/ActivityBar.tsx
export type View = "sessions" | "extensions" | "settings";
// VIEW_TITLE.extensions === "Plugins and MCP"
type Props = { active: View | null; onSelect: (view: View) => void; problems?: number };

// workspace/Shell.tsx: Props gains `extensions: ReactNode` and `problems?: number`

// workspace/mcpProblems.ts
export type LiveMcp = { name: string; status: string };
export function mcpProblems(bySession: ReadonlyMap<string, readonly LiveMcp[]>): number;

// workspace/ExtensionsSlot.tsx
export function ExtensionsSlot(props: ExtensionsViewProps): JSX.Element; // React.lazy + Suspense

// workspace/store.ts: the terminal Tab gains `title?: string`; the addTerminal action gains
// an optional `title`; tabs restored from ptyList take PtyInfo.title.

// extensions/ExtensionsView.tsx (default export)
export type ExtensionsViewProps = {
  onOpenTerminal: (ptyId: string, title: string) => void;
  onLiveStatus: (sessionKey: string, servers: McpLive[]) => void;
};
export type PanelProps = {
  folder: string | null;          // null = Everywhere
  jobs: Jobs;
  visible: boolean;               // the panel's tab is selected and the view is shown
  onOpenTerminal: (ptyId: string, title: string) => void;
};
// PluginsPanel(props: PanelProps), MarketplacesPanel(props: PanelProps),
// McpPanel(props: PanelProps & { onLiveStatus: ExtensionsViewProps["onLiveStatus"] })

// extensions/parts/jobs.ts
export type JobOutcome<T> = { ok: true; result: T } | { ok: false; error: JobError };
export type Jobs = {
  run<T>(start: () => Promise<string>): Promise<JobOutcome<T>>;
  toast(message: string, tone?: "info" | "error"): void;
};
export function useJobs(): Jobs & { toasts: Toast[] };

// extensions/parts
export function StatusShape(p: { kind: StatusKind; text: string; showText?: boolean }): JSX.Element;
export type StatusKind = "ok" | "off" | "problem" | "attention" | "busy" | "managed" | "unknown";
export function Switch(p: { checked: boolean; label: string; disabled?: boolean;
  onChange: (next: boolean) => void }): JSX.Element;
export function ActionsMenu(p: { label: string; items: { label: string; onSelect: () => void;
  disabled?: boolean }[] }): JSX.Element;
export function DetailsFrame(p: { title: string; backLabel: string; onBack: () => void;
  children: ReactNode }): JSX.Element;
export function Toasts(p: { toasts: Toast[] }): JSX.Element;
```

`extensions/api.ts` wraps every command of P3-T06, P3-T07 and P3-T08 with the same argument names
(`extFolders`, `extPlugins(folder, available)`, `extPluginDetails(id, folder)`,
`extPluginAction(req)`, `extMarketplaces()`, `extMarketplaceAction(req)`,
`extInstallInTerminal(id, scope, folder, cols, rows)`, `extAgentTerminal(folder, cols, rows)`,
`extMcpList(folder)`,
`extMcpGet(name, folder)`, `extMcpAdd(req)`, `extMcpRemove(name, scope, folder, inKeychain)`,
`extSessionsInFolder(folder)`,
`extMcpLogin(name, folder, cols, rows)`, `extHealthSettings()`, `extHealthSetInterval(minutes)`,
`extHealthWatch(on, folder)`, `extHealthPick(server)`, `extHealthSetArgs(server, args)`,
`extHealthRemove(server)`, `extHealthRun(folder)`, `agentMcpStatus(key)`,
`agentMcpReconnect(key, name)`, `agentMcpToggle(key, name, enabled)`,
`agentReloadPlugins(key, force)`), `onExtJob(cb)` and `onExtChanged(cb)` (each returning an
unsubscribe function, like `onAgentEvent`), and TypeScript types mirroring every Rust result type
in camelCase. Terminals open at 100 × 30 and resize on attach.

```rust
// xtask
pub const LAZY_BUDGETS_KB: [(&str, u32); 1] = [("ExtensionsView", 30)];     // check.rs
pub fn check_lazy(chunks: &[Chunk], budgets: &[(&str, u32)]) -> Result<(), String>; // budget.rs
```

## Behaviour

- **Activity item.** "Plugins and MCP" sits after Sessions, before the Settings item, with the new
  `extensions` icon (the 24th in `icons.tsx`). With `problems > 0` it shows a marker dot and its
  accessible name becomes "Plugins and MCP, 1 problem" or "…, N problems". Selecting it toggles
  the sidebar view like the other items.
- **Lazy.** `ExtensionsSlot` imports `../extensions/ExtensionsView` with `React.lazy`; the module
  loads the first time the view is shown and stays mounted (hidden) afterwards, so its state
  survives a view switch. While loading: `<p role="status">Loading…</p>`.
- **Problems.** `Workspace` keeps the latest MCP rows per live session: the `ready` event's
  `mcpServers`, replaced by any `onLiveStatus` report; a closed session's rows are dropped.
  `mcpProblems` counts distinct server names whose status is `failed` or `needs-auth` in any
  session.
- **View.** A Folder select (`aria-label="Folder"`): "Everywhere" (value `null`) and every entry of
  `extFolders()`, shown by last path segment with the full path as the option's title. Below it a
  tablist (`aria-label="Plugins and MCP sections"`) with tabs Plugins, MCP servers, Marketplaces;
  Left and Right move between tabs and select them, Home and End go to the ends; each panel is a
  `tabpanel` labelled by its tab. Only the selected panel gets `visible: true`.
- **Jobs.** `useJobs` subscribes to `ext-job` once; `run` awaits the start promise (a rejected
  invoke with a `JobError` resolves `{ ok: false, error }`), then resolves on that job's `done` or
  `failed` event. `toast` adds a message to a polite live region (`role="status"`); error toasts
  stay until dismissed, others for 6 s.
- **Parts.** `StatusShape` draws a distinct shape per kind (filled circle, ring, cross, triangle,
  spinner ring, square, question mark) with `currentColor`, and renders `text` visibly or, with
  `showText: false`, as visually hidden text. `Switch` is a `button` with `role="switch"` and
  `aria-checked`. `ActionsMenu` follows the menu button pattern: `aria-haspopup="menu"`,
  `aria-expanded`; Down, Up, Home, End move; Enter and Space select; Esc closes and returns focus
  to the button. `DetailsFrame` renders a Back button labelled `backLabel` and an `h3` that
  receives focus on mount; the caller restores focus to the opening row on back.
- **Terminal titles.** A terminal tab with a `title` shows it as its label and its close button is
  "Close <title>"; without one, the current labels stay.
- **Style.** `extensions.css` is imported by `ExtensionsView`, so it lands in the lazy chunk. It uses
  only existing tokens (`--ok-fg`, `--danger-fg`, `--warn-fg`, `--muted-fg`, surfaces, spacing,
  radii) and works in both themes.
- **Budget.** The gate runs `check_lazy(chunks, &LAZY_BUDGETS_KB)` after the initial check. A
  budget entry matches a JavaScript chunk whose file name starts with `<name>-` and ends in `.js`.
  Errors: "lazy chunk ExtensionsView not found", "ExtensionsView must load lazily" (the chunk is
  initial), and "ExtensionsView is N KB, over its 30 KB budget".
- **Placeholders.** The three panel files render `<p>Not available yet.</p>` with the `PanelProps`
  signature; lanes H and I replace them.

## Tests

`app/ui/tests/extensions/shell/`:

- `activity_item_named_and_toggles_view`: the button named "Plugins and MCP" is between "Sessions"
  and "Settings"; pressing it shows the view titled "Plugins and MCP"; pressing it again hides
  the sidebar.
- `view_loads_lazily`: rendering the shell does not import `ExtensionsView` (a module mock records
  the import); opening the view does, once, and a second open does not import again.
- `problem_marker_counts`: two sessions report the same failed server and one needs-auth server →
  the name is "Plugins and MCP, 2 problems"; all connected → "Plugins and MCP".
- `folder_selector_lists_known_folders`: `extFolders` returns two paths → "Everywhere" plus their
  last segments; choosing one passes its full path as `folder` to the visible panel.
- `tabs_follow_aria_pattern`: roles and `aria-selected`; Right from the last tab wraps to the
  first; Home and End; only the selected panel is visible.
- `status_shape_has_text`: every kind renders its text (visible or visually hidden) and an
  `aria-hidden` SVG; no two kinds share a shape.
- `switch_is_a_switch`: `role="switch"`, `aria-checked` flips through `onChange`; disabled does
  nothing.
- `actions_menu_keyboard`: open with Enter, move with Down, select with Enter, Esc returns focus.
- `details_moves_focus_and_back`: the heading has focus on mount; Back calls `onBack`.
- `job_toast_announces_result`: a `failed` event for a run job resolves `{ ok: false }` and an error
  toast appears in the `status` region; a synchronous `JobError` rejection resolves the same way.
- `terminal_tab_shows_title`: `addTerminal` with title "Sign in: tracker" → tab label and "Close
  Sign in: tracker"; a resume terminal keeps its old labels.

`xtask/tests/budget_lazy.rs`:

- `lazy_chunk_budget_enforced`: a non-initial `assets/ExtensionsView-a1.js` of 31 KiB → error naming
  `ExtensionsView`; 29 KiB → `Ok`.
- `missing_lazy_chunk_fails`: no such chunk → "lazy chunk ExtensionsView not found".
- `initial_lazy_chunk_fails`: the chunk marked initial → "ExtensionsView must load lazily".

## Rulings

- Existing roles and accessible names stay; P2-T41's drag behaviour is untouched.
- Initial JavaScript grows by at most 1 KiB gzip (measured before and after in the task report).
- No product name in any label.

## Steps

- [ ] Tests written blind and failing.
- [ ] Entry, slot, view, parts, API module, placeholders, terminal titles, lazy budget.
- [ ] `cargo xtask check` passes; initial bundle growth reported.
