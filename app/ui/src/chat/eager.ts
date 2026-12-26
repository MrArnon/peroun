import { type ComponentType, type LazyExoticComponent, lazy } from "react";

type Loaded<P> = { default: ComponentType<P> };

// Starts loading at once; once loaded it renders without suspending, so a part that is ready
// never shows its fallback.
export function eager<P extends object>(
  load: () => Promise<ComponentType<P>>,
): LazyExoticComponent<ComponentType<P>> {
  let ready: Loaded<P> | null = null;
  const pending = load().then((component) => {
    ready = { default: component };
    return ready;
  });
  pending.catch(() => {});
  return lazy(() => {
    const loaded = ready;
    if (!loaded) return pending;
    // biome-ignore lint/suspicious/noThenProperty: a thenable that resolves at once
    return { then: (done: (m: Loaded<P>) => void) => done(loaded) } as Promise<Loaded<P>>;
  });
}
