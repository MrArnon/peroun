// The activity bar buttons the owner hid, kept in this window's storage.
import type { View } from "./ActivityBar";

export const ACTIVITY_HIDDEN_KEY = "peroun.activityHidden";

const NONE: readonly View[] = [];

export function useActivityHidden(): readonly View[] {
  return NONE;
}

export function setActivityHidden(_views: readonly View[]): boolean {
  return false;
}
