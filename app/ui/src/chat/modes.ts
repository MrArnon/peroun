export type ModeOption = { value: string; label: string };

export const MAIN_MODES: ModeOption[] = [
  { value: "auto", label: "Auto" },
  { value: "plan", label: "Plan" },
  { value: "acceptEdits", label: "Accept edits" },
  { value: "default", label: "Manual" },
];

export const MORE_MODES: ModeOption[] = [{ value: "dontAsk", label: "Don't ask" }];

export const ALL_MODES = [...MAIN_MODES, ...MORE_MODES];

export const USE_SETTINGS = "settings";

// Shown only when the agent reports it; never offered or sent.
const REPORTED_ONLY: Record<string, string> = { bypassPermissions: "Bypass permissions" };

export function modeLabel(mode: string): string {
  return (
    ALL_MODES.find((m) => m.value === mode)?.label ??
    (Object.hasOwn(REPORTED_ONLY, mode) ? REPORTED_ONLY[mode] : mode)
  );
}

export const isSelectableMode = (mode: string | null): mode is string =>
  ALL_MODES.some((m) => m.value === mode);

const DEFAULT_MODE_KEY = "peroun.defaultMode";
const START_CHOICES = [...MAIN_MODES.map((m) => m.value), USE_SETTINGS];
let unsaved: string | null = null;

/** The Settings → Sessions start mode: a mode value, or "settings" for the user's own default. */
export function defaultMode(): string {
  let stored: string | null;
  try {
    stored = localStorage.getItem(DEFAULT_MODE_KEY);
  } catch {
    stored = unsaved;
  }
  return stored && START_CHOICES.includes(stored) ? stored : "auto";
}

export function setDefaultMode(mode: string): void {
  unsaved = mode;
  try {
    localStorage.setItem(DEFAULT_MODE_KEY, mode);
  } catch {}
}

/** The `permissionMode` to start with, or undefined to leave the agent's own settings in charge. */
export function startMode(choice: string = defaultMode()): string | undefined {
  return choice === USE_SETTINGS || choice === "" ? undefined : choice;
}

type ModeFacts = { mode: string | null; modeFromSettings?: boolean; requestedMode?: string | null };

/**
 * The `permissionMode` a restart asks for: the mode the session reported, else the one it was
 * started with, else none. Never the Settings default, which could be wider than either.
 */
export function restartMode(s: ModeFacts): string | undefined {
  if (s.modeFromSettings) return undefined;
  if (isSelectableMode(s.mode)) return s.mode;
  const requested = s.requestedMode ?? null;
  return isSelectableMode(requested) ? requested : undefined;
}
