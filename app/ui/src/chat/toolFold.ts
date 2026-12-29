import { createContext, useContext, useState, useSyncExternalStore } from "react";

const KEY = "peroun.tools.unfolded";

export function unfoldedByDefault(): boolean {
  try {
    return localStorage.getItem(KEY) === "true";
  } catch {
    return false;
  }
}

export function setUnfoldedByDefault(on: boolean): void {
  try {
    localStorage.setItem(KEY, String(on));
  } catch {}
}

type Turn = { open: boolean | null; n: number };

// Kept for the window's life; n counts the turn's actions, so a row's own choice yields to the next.
const turns = new Map<string, Turn>();
const calls = new Set<() => void>();
const none: Turn = { open: null, n: 0 };

const subscribe = (call: () => void) => {
  calls.add(call);
  return () => calls.delete(call);
};

function useTurn(turnKey: string): Turn {
  return useSyncExternalStore(subscribe, () => turns.get(turnKey) ?? none);
}

export function useTurnFold(turnKey: string): { open: boolean | null; toggle(): void } {
  const turn = useTurn(turnKey);
  return {
    open: turn.open,
    toggle() {
      turns.set(turnKey, { open: !turn.open, n: turn.n + 1 });
      for (const call of calls) call();
    },
  };
}

/** The turn a row belongs to; rows outside a list have none. */
export const TurnKey = createContext("");

/** A row's open state: its own toggle, until its turn's next action. */
export function useFold(): [boolean, () => void] {
  const turn = useTurn(useContext(TurnKey));
  const [own, setOwn] = useState(() => ({ open: turn.open ?? unfoldedByDefault(), n: turn.n }));
  const open = own.n === turn.n ? own.open : !!turn.open;
  return [open, () => setOwn({ open: !open, n: turn.n })];
}
