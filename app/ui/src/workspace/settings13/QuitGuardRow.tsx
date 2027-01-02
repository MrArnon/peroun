import { useSyncExternalStore } from "react";
import { readSwitch, refusedSwitches, SWITCH_EVENT } from "../activityReport";

export const QUIT_GUARD_KEY = "peroun.quitGuard";

/** Whether a quit waits while sessions work. */
export const quitGuard = (): boolean => readSwitch(QUIT_GUARD_KEY);

// Written as the keep-awake switches are, so this window's report follows it.
function setQuitGuard(on: boolean): void {
  try {
    localStorage.setItem(QUIT_GUARD_KEY, on ? "1" : "0");
    delete refusedSwitches[QUIT_GUARD_KEY];
  } catch {
    refusedSwitches[QUIT_GUARD_KEY] = on;
  }
  dispatchEvent(new Event(SWITCH_EVENT));
}

const follow = (fn: () => void) => {
  addEventListener(SWITCH_EVENT, fn);
  addEventListener("storage", fn);
  return () => {
    removeEventListener(SWITCH_EVENT, fn);
    removeEventListener("storage", fn);
  };
};

export function QuitGuardRow() {
  const on = useSyncExternalStore(follow, quitGuard);
  return (
    <label className="settings-check">
      <input type="checkbox" checked={on} onChange={(e) => setQuitGuard(e.target.checked)} />
      Ask before quitting while sessions work
    </label>
  );
}

export default QuitGuardRow;
