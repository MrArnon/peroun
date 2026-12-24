import { createContext, lazy, Suspense } from "react";
import type { ExtensionsViewProps } from "../extensions/ExtensionsView";

/** Whether the manager's view is on screen; panels pause their work while it is not. */
export const ExtensionsShown = createContext(true);

const ExtensionsView = lazy(() => import("../extensions/ExtensionsView"));

export function ExtensionsSlot(props: ExtensionsViewProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ExtensionsView {...props} />
    </Suspense>
  );
}
