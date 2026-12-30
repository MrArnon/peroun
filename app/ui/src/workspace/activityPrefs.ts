// The activity bar buttons the owner hid, kept in this window's storage.
import { useSyncExternalStore } from "react";
import { ACTIVITY_VIEWS_MAX } from "../releaseLimits";
import type { View } from "./ActivityBar";

export const ACTIVITY_HIDDEN_KEY = "peroun.activityHidden";

export const HIDEABLE: readonly View[] = ["sessions", "files", "search", "extensions", "config"];

const load = (): readonly View[] => {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(ACTIVITY_HIDDEN_KEY) as string);
    if (Array.isArray(v))
      return [...new Set(v.slice(0, ACTIVITY_VIEWS_MAX))].filter((x) => HIDEABLE.includes(x));
  } catch {}
  return [];
};

let hidden = load();

// Registered first, so every subscriber below reads the list this event left.
addEventListener("storage", (e) => {
  if (e.key === ACTIVITY_HIDDEN_KEY || e.key === null) hidden = load();
});

const subscribe = (fn: () => void) => {
  addEventListener("storage", fn);
  return () => removeEventListener("storage", fn);
};

export function useActivityHidden(): readonly View[] {
  return useSyncExternalStore(subscribe, () => hidden);
}

export function setActivityHidden(views: readonly View[]): boolean {
  try {
    localStorage.setItem(ACTIVITY_HIDDEN_KEY, JSON.stringify(views));
  } catch {
    return false;
  }
  dispatchEvent(new StorageEvent("storage", { key: ACTIVITY_HIDDEN_KEY }));
  return true;
}
