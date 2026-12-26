import { lazy, Suspense } from "react";
import type { PlanEntry } from "../agent-types";

const AgentPlan = lazy(() => import("./AgentPlan"));

export function AgentPlanSlot(props: { entries: PlanEntry[] }) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <AgentPlan {...props} />
    </Suspense>
  );
}
