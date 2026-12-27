import { lazy, Suspense } from "react";

const AgentSettings = lazy(() => import("./AgentSettings"));

export function AgentSettingsSlot() {
  return (
    // Not a live region: the settings view announces its own results.
    <Suspense fallback={<p className="settings-hint">Loading…</p>}>
      <AgentSettings />
    </Suspense>
  );
}
