import { lazy, Suspense } from "react";
import type { ChangesViewProps } from "./types";

const ChangesView = lazy(() => import("./ChangesView"));

export function ChangesSlot(props: ChangesViewProps) {
  return (
    <Suspense fallback={<p className="changes-loading">Loading changes…</p>}>
      <ChangesView {...props} />
    </Suspense>
  );
}
