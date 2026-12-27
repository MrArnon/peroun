import { MAIN_MODES } from "./modes";

export const SHIFT_TAB_KEY = "peroun.shiftTabCyclesMode";

let cycles = true;
try {
  cycles = localStorage.getItem(SHIFT_TAB_KEY) !== "false";
} catch {}

// Unknown values give -1, so they and the last one all lead to the first.
export const nextIn = (values: string[], current: string | null): string =>
  values[(values.indexOf(current as string) + 1) % values.length];

export const nextMode = (mode: string | null): string =>
  nextIn(
    MAIN_MODES.map((m) => m.value),
    mode,
  );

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
