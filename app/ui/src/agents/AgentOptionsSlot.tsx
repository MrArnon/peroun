import { lazy, Suspense } from "react";
import type { ConfigOption } from "../agent-types";

const AgentOptions = lazy(() => import("./AgentOptions"));

export function AgentOptionsSlot(props: {
  options: ConfigOption[];
  onChange(configId: string, value: string | boolean): void;
  disabled?: boolean;
}) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <AgentOptions {...props} />
    </Suspense>
  );
}
