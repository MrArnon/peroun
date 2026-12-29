// The terminals a tree drag can drop a path on, in the order they registered.

export type TerminalTarget = { el: HTMLElement; onInsert: (text: string) => void };

const targets: TerminalTarget[] = [];

export function registerTerminalTarget(
  el: HTMLElement,
  onInsert: (text: string) => void,
): () => void {
  const target = { el, onInsert };
  targets.push(target);
  return () => {
    const at = targets.indexOf(target);
    if (at >= 0) targets.splice(at, 1);
  };
}

export function terminalTargetsNow(): TerminalTarget[] {
  return [...targets];
}
