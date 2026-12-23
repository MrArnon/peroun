---
id: P2-T23
title: "Composer and keyboard"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T21, P2-T22]
test_commit: d922446
feat_commit: null
---

# P2-T23: Composer and keyboard

**Files:** `app/ui/src/chat/Composer.tsx`, `app/ui/src/keyboard.ts`, `app/src-tauri/src/menu.rs`,
`app/src-tauri/src/lib.rs`, `app/ui/src/App.css`; Tests: `app/ui/tests/keyboard/*.test.ts(x)`,
`app/src-tauri/tests/menu.rs`.

**Interfaces:** `keyboard.ts` exports `type Action = "newSession" | "focusSearch" | "split" |
"closeTab" | "focusPane1" | "focusPane2" | "focusPane3" | "focusPane4" | "toggleSidebar"` and
`actionFor(e: { key: string; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; altKey:
boolean }, platform: "mac" | "other"): Action | null` (⌘ on mac, Ctrl elsewhere; N, K, \\, W,
1–4, B; any other combination → null). Rust `menu::build(app) -> tauri::Result<Menu>` with items
whose ids equal the action names and accelerators `CmdOrCtrl+N` etc., plus the standard
Edit menu (cut, copy, paste, select all) and Quit; a menu click emits `menu-action` with the id.
The UI handles each action once whether it came from the menu or a keydown. Composer: the input
grows to 40 % of the pane; a mode pill button named "Mode: <mode>" opens a menu of default,
acceptEdits, plan (existing setMode call); the send button is named "Send" and becomes "Stop"
while running (calls interrupt; the existing "Interrupt" button keeps its name too or is the same
button named "Interrupt" — keep the existing test name by giving the Stop button the accessible
name "Interrupt").

**Behaviour:** Shortcuts work while typing in the composer; plain keys never trigger actions;
Esc closes the open popover or dialog. ⌘W closes the active tab (with the existing confirmation)
instead of the window.

**Tests:** keyboard — `mac_uses_meta_other_uses_ctrl`, `plain_keys_never_act`,
`all_actions_mapped`; composer — `mode_pill_menu_sets_mode`, `send_becomes_stop_while_running`,
`input_grows_with_content`; menu (Rust) — `menu_has_action_items_with_accelerators`.
