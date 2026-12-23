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
  | "toggleSidebar";

export type Platform = "mac" | "other";

type KeyInput = {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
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
};

const ACTIONS = new Set<string>(Object.values(KEYS));

export function actionFor(e: KeyInput, platform: Platform): Action | null {
  const primary = platform === "mac" ? e.metaKey : e.ctrlKey;
  const other = platform === "mac" ? e.ctrlKey : e.metaKey;
  if (!primary || other || e.shiftKey || e.altKey) return null;
  return KEYS[e.key.toLowerCase()] ?? null;
}

export function currentPlatform(): Platform {
  return /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent) ? "mac" : "other";
}

export function shortcutLabel(action: Action, platform: Platform = currentPlatform()): string {
  const key = Object.keys(KEYS).find((k) => KEYS[k] === action) ?? "";
  return platform === "mac" ? `⌘${key.toUpperCase()}` : `Ctrl+${key.toUpperCase()}`;
}

// The native menu accelerator and the webview keydown can both report one press.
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

    const onKey = (e: KeyboardEvent) => {
      const action = actionFor(e, platform);
      if (!action) return;
      e.preventDefault();
      if (!e.repeat) handle(action, "key");
    };
    window.addEventListener("keydown", onKey);

    let alive = true;
    let unlisten: (() => void) | null = null;
    try {
      listen<string>("menu-action", (e) => {
        if (alive && ACTIONS.has(e.payload)) handle(e.payload as Action, "menu");
      })
        .then((fn) => {
          if (alive) unlisten = fn;
          else fn();
        })
        .catch(() => {});
    } catch {}

    return () => {
      alive = false;
      window.removeEventListener("keydown", onKey);
      unlisten?.();
    };
  }, []);
}
