import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";

export type Action =
  | "newSession"
  | "focusSearch"
  | "split"
  | "closeTab"
  | "focusPane1"
  | "focusPane2"
  | "focusPane3"
  | "focusPane4"
  | "toggleSidebar"
  | "nextSession"
  | "previousSession"
  | "nextNeedsYou"
  | "previousNeedsYou"
  | "reopenTab"
  | "focusMessage"
  | "newTerminal"
  | "openFile"
  | "save"
  | "saveAs"
  | "saveAll"
  | "quickOpen"
  | "showFiles"
  | "showSearch";

export type Platform = "mac" | "other";

type KeyInput = {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  code?: string;
  getModifierState?: (key: string) => boolean;
};

const KEYS: Record<string, Action> = {
  n: "newSession",
  k: "focusSearch",
  "\\": "split",
  w: "closeTab",
  "1": "focusPane1",
  "2": "focusPane2",
  "3": "focusPane3",
  "4": "focusPane4",
  b: "toggleSidebar",
  o: "openFile",
  s: "save",
  p: "quickOpen",
};

const DIGITS: Record<string, Action> = {
  Digit1: "focusPane1",
  Digit2: "focusPane2",
  Digit3: "focusPane3",
  Digit4: "focusPane4",
};

const LETTERS: Record<string, Action> = {
  KeyN: "newSession",
  KeyK: "focusSearch",
  Backslash: "split",
  KeyW: "closeTab",
  KeyB: "toggleSidebar",
  KeyO: "openFile",
  KeyS: "save",
  KeyP: "quickOpen",
};

// [action, Ctrl rather than the primary modifier, Shift, Alt, key]. A row with Alt is macOS
// only: Ctrl+Alt is AltGr on many layouts.
const MORE: [Action, boolean, boolean, boolean, string][] = [
  ["nextSession", true, false, false, "Tab"],
  ["previousSession", true, true, false, "Tab"],
  ["nextNeedsYou", false, true, false, "J"],
  ["previousNeedsYou", false, true, true, "J"],
  ["reopenTab", false, true, false, "T"],
  ["focusMessage", false, false, false, "L"],
  ["newTerminal", true, false, false, "`"],
  ["showFiles", false, true, false, "E"],
  ["showSearch", false, true, false, "F"],
  ["saveAs", false, true, false, "S"],
];

const ACTIONS = new Set<string>([...Object.values(KEYS), ...MORE.map((m) => m[0]), "saveAll"]);

const printableAscii = (key: string) => key.length === 1 && key >= " " && key <= "~";

export function actionFor(e: KeyInput, platform: Platform): Action | null {
  const primary = platform === "mac" ? e.metaKey : e.ctrlKey;
  const other = platform === "mac" ? e.ctrlKey : e.metaKey;
  const code = e.code ?? "";
  // AltGr reports Ctrl and Alt, and its keys type text.
  if (e.getModifierState?.("AltGraph")) return null;
  // Ctrl+Alt is AltGr on many layouts, so only macOS has a Save All key.
  if (
    platform === "mac" &&
    e.metaKey &&
    e.altKey &&
    !e.ctrlKey &&
    !e.shiftKey &&
    (printableAscii(e.key) ? e.key.toLowerCase() === "s" : code === "KeyS")
  )
    return "saveAll";
  for (const [action, ctrl, shift, alt, k] of MORE) {
    if (alt && platform !== "mac") continue;
    const mods = ctrl ? e.ctrlKey && !e.metaKey : primary && !other;
    const key =
      k === "`"
        ? code === "Backquote" || e.key === k
        : printableAscii(e.key)
          ? e.key.toUpperCase() === k
          : code === (k[1] ? k : `Key${k}`);
    if (mods && key && shift === e.shiftKey && alt === e.altKey) return action;
  }
  if (!primary || other || e.shiftKey || e.altKey) return null;
  if (DIGITS[code]) return DIGITS[code];
  // Non-Latin layouts report their own letter; a Latin one keeps its letter, so Dvorak's
  // physical W (a comma) never closes a tab.
  if (printableAscii(e.key)) return KEYS[e.key.toLowerCase()] ?? null;
  return LETTERS[code] ?? null;
}

export function currentPlatform(): Platform {
  return /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent) ? "mac" : "other";
}

export function shortcutLabel(action: Action, platform: Platform = currentPlatform()): string {
  const [, ctrl, shift, alt, more] = MORE.find((m) => m[0] === action) ?? [];
  if (alt && platform !== "mac") return "";
  const key =
    more ??
    Object.keys(KEYS)
      .find((k) => KEYS[k] === action)
      ?.toUpperCase() ??
    "";
  return platform === "mac"
    ? `${ctrl ? "⌃" : "⌘"}${alt ? "⌥" : ""}${shift ? "⇧" : ""}${key}`
    : `Ctrl+${shift ? "Shift+" : ""}${key}`;
}

// On macOS the native menu accelerator and the webview keydown can both report one press.
const SAME_PRESS_MS = 300;

/** Runs `run` once per shortcut press or menu click. */
export function useShortcuts(run: (action: Action) => void): void {
  const latest = useRef(run);
  latest.current = run;

  useEffect(() => {
    const platform = currentPlatform();
    let last: { action: Action; source: "key" | "menu"; at: number } | null = null;
    const handle = (action: Action, source: "key" | "menu") => {
      const at = performance.now();
      if (
        last &&
        last.action === action &&
        last.source !== source &&
        at - last.at < SAME_PRESS_MS
      ) {
        last = null;
        return;
      }
      last = { action, source, at };
      latest.current(action);
    };

    // A key the terminal or another control consumed arrives stopped or default-prevented.
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      const action = actionFor(e, platform);
      if (!action) return;
      e.preventDefault();
      if (!e.repeat) handle(action, "key");
    };
    window.addEventListener("keydown", onKey);

    let alive = true;
    let unlisten: (() => void) | null = null;
    listen<string>("menu-action", (e) => {
      if (alive && ACTIONS.has(e.payload)) handle(e.payload as Action, "menu");
    })
      .then((fn) => {
        if (alive) unlisten = fn;
        else fn();
      })
      .catch(() => {});

    return () => {
      alive = false;
      window.removeEventListener("keydown", onKey);
      unlisten?.();
    };
  }, []);
}
