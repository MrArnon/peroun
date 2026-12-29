// Attention from agents in terminals: marks their tabs and raises a notice. Loads after the
// first paint.
import type { Action, WorkspaceState } from "./store";

export { TerminalNotifySettings } from "./TerminalNotifySettings";

/** Listens until the answer runs; `state` reads the workspace as it is now. */
export function start(_dispatch: (a: Action) => void, _state: () => WorkspaceState): () => void {
  return () => {};
}
