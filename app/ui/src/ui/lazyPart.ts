import { type ComponentType, lazy } from "react";

/** A lazy component whose chunk can load ahead of need; a chunk that fails renders `failed`. */
export function lazyPart<P extends object>(
  load: () => Promise<ComponentType<P>>,
  failed: ComponentType<P> = () => null,
) {
  let chunk: Promise<{ default: ComponentType<P> }> | undefined;
  const preload = () =>
    (chunk ??= load().then(
      (c) => ({ default: c }),
      () => ({ default: failed }),
    ));
  return Object.assign(lazy(preload), { preload });
}

export const whenIdle = (f: () => void) => {
  if (typeof requestIdleCallback === "function") requestIdleCallback(f);
  else setTimeout(f, 1);
};
