// Attention from agents in terminals: marks their tabs and raises a notice. Loads after the
// first paint.
import type { Action } from "./store";

export { TerminalNotifySettings } from "./TerminalNotifySettings";

export type TerminalNotifyDeps = {
  dispatch: (a: Action) => void;
  // The tab of pty `ptyId`: its title and whether a pane shows it; null when no tab holds it.
  tabOf: (ptyId: string) => { title: string; visible: boolean } | null;
};

export function start(_deps: TerminalNotifyDeps): () => void {
  return () => {};
}
