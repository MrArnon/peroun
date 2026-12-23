---
id: P2-T26
title: "Design pass follow-ups"
plan: plan-2b-design-pass
status: todo
depends_on: [P2-T24]
test_commit: null
feat_commit: null
---

# P2-T26: Design pass follow-ups

Minor findings from the design pass reviews that were left for later. None blocks daily use; pick
them up alongside the next plan that touches the same code.

**Needs the user's decision**

- [ ] A fresh start shows a closable "Start" tab instead of the centred "No sessions open" block;
  showing the spec's empty state means changing the setup of two older tests.
- [ ] Two permission-mode controls (the chat header select and the composer pill); removing the
  select means moving three older tests to the pill.
- [ ] Narrow the `notification:default` capability to the commands the app uses; the capability
  test pins the default set.

**Structure**

- [ ] Split `Workspace.tsx` (attention side effects into a `useAttentionSignals` hook) and move
  layout persistence out of `store.ts` into `workspace/layout.ts`.
- [ ] Move the remaining legacy colour tokens (`--surface-*` legacy names, `--error-*`, `--alert-*`,
  `--status-closed-*`) to the new pairs and delete them.
- [ ] Move the notification setting helpers from `workspace/attention.ts` to `notify.ts`; rename
  `AttentionMarker`'s `hidden` prop; share the "Use my settings" name as one constant.

**Behaviour**

- [ ] History row times go stale until the next render; refresh them on a timer and reuse one
  `Intl.RelativeTimeFormat`.
- [ ] Attention: seed window focus from `document.hasFocus()`; treat a request recovered at start as
  already notified; do not ask for notification permission again after a denial; use a type
  predicate for the UI-only action filter.
- [ ] Keyboard: skip shortcuts during IME composition; replace the 300 ms menu/keydown de-dup with
  per-source counting; re-measure the composer height on width changes; add a `40vh` fallback
  before `40cqh`; show shortcuts in the tab close and Sessions tooltips.
- [ ] Tabs and panes: keep transcript tabs across a reload; open a recent session in the pane whose
  empty state was used; refresh the recent list when it opens; one Tab stop per tab strip for
  close buttons; visually hidden text for the plain unseen dot.
- [ ] Chat: keep an expanded single Read row open when a second read joins it; `--warn-edge` and a
  blue `--info-edge` with AA contrast; a clearer focus ring on filled primary buttons; branch for
  sessions restored after a restart; clear the per-session branch map on close.
- [ ] Shell: reconcile the sidebar width with narrow windows; `onLostPointerCapture` on the resize
  handle; keep the profile form across a switch away from Settings (or move it into a dialog).
- [ ] Dialogs: no error flash when Cancel blurs an empty required field; announce the Start reason
  politely.
- [ ] Budget tool: anchor attribute matching and skip inline script and style bodies; a test that a
  chunk absent from `index.html` stays lazy.
- [ ] `groupItems`: reuse the unchanged prefix while streaming.
