import { lazy, Suspense } from "react";

export type PlanLimitsProps = {
  sessionKey?: string;
  connection: string;
  kind?: string;
  place: "line" | "row";
};

const PlanLimits = lazy(() => import("./PlanLimits"));

/** The plan-limits line of a session, or the last values of a connection's row. */
export function PlanLimitsSlot(props: PlanLimitsProps) {
  return (
    <Suspense>
      <PlanLimits {...props} />
    </Suspense>
  );
}
