import { getCurrentWindow } from "@tauri-apps/api/window";

export type ThemeChoice = "system" | "light" | "dark";
export type Resolved = "light" | "dark";

const KEY = "peroun.theme";
const QUERY = "(prefers-color-scheme: dark)";

const listeners = new Set<(t: Resolved) => void>();
let watching = false;
let last: Resolved | undefined;

function osDark(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia(QUERY).matches;
}

export function getThemeChoice(): ThemeChoice {
  try {
    const v = localStorage.getItem(KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

export function resolvedTheme(): Resolved {
  const c = getThemeChoice();
  if (c !== "system") return c;
  return osDark() ? "dark" : "light";
}

function applyResolved(): void {
  const r = resolvedTheme();
  document.documentElement.dataset.theme = r;
  document.documentElement.style.colorScheme = r;
  if (r === last) return;
  last = r;
  for (const cb of [...listeners]) cb(r);
}

function watchOs(): void {
  if (watching || typeof window.matchMedia !== "function") return;
  watching = true;
  last = resolvedTheme();
  window.matchMedia(QUERY).addEventListener("change", () => {
    if (getThemeChoice() === "system") applyResolved();
  });
}

function syncWindow(choice: ThemeChoice): void {
  try {
    const p = getCurrentWindow().setTheme(choice === "system" ? null : choice);
    Promise.resolve(p).catch(() => {});
  } catch {
    // outside a Tauri window there is no chrome to sync
  }
}

export function setThemeChoice(c: ThemeChoice): void {
  try {
    localStorage.setItem(KEY, c);
  } catch {
    // an unavailable store only loses persistence
  }
  watchOs();
  applyResolved();
  syncWindow(c);
}

export function onResolvedThemeChange(cb: (t: Resolved) => void): () => void {
  watchOs();
  listeners.add(cb);
  return () => {
    listeners.delete(cb);
  };
}

export function initTheme(): void {
  watchOs();
  applyResolved();
  syncWindow(getThemeChoice());
}

const TERMINAL = {
  light: {
    background: "#ffffff",
    foreground: "#1f2328",
    cursor: "#1d5fc4",
    selectionBackground: "#b6d4fb",
  },
  dark: {
    background: "#16181d",
    foreground: "#e6e8ec",
    cursor: "#58a6ff",
    selectionBackground: "#264f78",
  },
};

export function terminalTheme(t: Resolved) {
  return { ...TERMINAL[t] };
}
