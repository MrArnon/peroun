import { lazy, Suspense } from "react";
import type { SessionRow } from "../api";

const ListedSession = lazy(() => import("./ListedSession"));

export function ListedSessionSlot(props: { row: SessionRow; onResume(): void }) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ListedSession {...props} />
    </Suspense>
  );
}
