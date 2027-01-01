export type DraftOf = { agent: string; folder: string | null; id: string | null; liveKey?: string };

/** A draft's key: the agent's session when known, else the live key for this run only. */
export function draftKeyOf({ agent, folder, id, liveKey }: DraftOf): string | null {
  if (id) return `a:${agent}|${folder ?? ""}|${id}`;
  return liveKey ? `l:${liveKey}` : null;
}

const listeners = new Set<() => void>();

export function hasDraft(_key: string): boolean {
  return false;
}

export function subscribeDrafts(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

/** Fills the message box with `text` unless a draft is kept. */
export function fillUnlessDraft(_draftKey: string, _text: string): void {}
