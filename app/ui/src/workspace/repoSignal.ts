// Tells every view of a repository that something changed it, for roots inside or holding it.

const listeners = new Map<string, Set<() => void>>();

const within = (inner: string, outer: string) =>
  inner === outer ||
  ["/", "\\"].some((sep) => inner.startsWith(outer.endsWith(sep) ? outer : outer + sep));

export function repoChanged(root: string): void {
  for (const [at, set] of [...listeners]) {
    if (within(at, root) || within(root, at)) for (const cb of [...set]) cb();
  }
}

export function onRepoChanged(root: string, cb: () => void): () => void {
  const set = listeners.get(root) ?? new Set();
  set.add(cb);
  listeners.set(root, set);
  return () => {
    set.delete(cb);
    if (set.size === 0 && listeners.get(root) === set) listeners.delete(root);
  };
}
