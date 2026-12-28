import { lazy, Suspense } from "react";

const OtherAgentsTab = lazy(() =>
  import("./OtherAgentsTab").then((m) => ({ default: m.OtherAgentsTab })),
);

export function OtherAgentsTabSlot(props: { folder: string | null }) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <OtherAgentsTab {...props} />
    </Suspense>
  );
}
