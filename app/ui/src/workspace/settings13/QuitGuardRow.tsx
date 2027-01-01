import { useState } from "react";

export const QUIT_GUARD_KEY = "peroun.quitGuard";
let unsaved: boolean | null = null;

/** Whether a quit waits while sessions work. */
export function quitGuard(): boolean {
  try {
    return localStorage.getItem(QUIT_GUARD_KEY) !== "0";
  } catch {
    return unsaved ?? true;
  }
}

function setQuitGuard(on: boolean): void {
  unsaved = on;
  try {
    localStorage.setItem(QUIT_GUARD_KEY, on ? "1" : "0");
  } catch {}
}

export function QuitGuardRow() {
  const [on, setOn] = useState(quitGuard);
  return (
    <label className="settings-check">
      <input
        type="checkbox"
        checked={on}
        onChange={(e) => {
          setOn(e.target.checked);
          setQuitGuard(e.target.checked);
        }}
      />
      Ask before quitting while sessions work
    </label>
  );
}

export default QuitGuardRow;
