import { MAIN_MODES } from "./modes";

export const SHIFT_TAB_KEY = "peroun.shiftTabCyclesMode";

let cycles: boolean;
try {
  cycles = localStorage.getItem(SHIFT_TAB_KEY) !== "false";
} catch {
  cycles = true;
}

// Unknown modes give -1, so they and the last main mode all lead to the first.
export const nextMode = (mode: string | null): string =>
  MAIN_MODES[(MAIN_MODES.findIndex((m) => m.value === mode) + 1) % MAIN_MODES.length].value;

export const shiftTabCycles = (): boolean => cycles;

export function setShiftTabCycles(on: boolean): void {
  cycles = on;
  try {
    localStorage.setItem(SHIFT_TAB_KEY, String(on));
  } catch {}
  dispatchEvent(new Event(SHIFT_TAB_KEY));
}

export function onShiftTabCyclesChange(listener: () => void): () => void {
  addEventListener(SHIFT_TAB_KEY, listener);
  return () => removeEventListener(SHIFT_TAB_KEY, listener);
}
