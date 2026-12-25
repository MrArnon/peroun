import { lazy, Suspense } from "react";
import type { ViewerTabProps } from "./types";

const ViewerView = lazy(() => import("./ViewerView"));

export function ViewerSlot(props: ViewerTabProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ViewerView {...props} />
    </Suspense>
  );
}
