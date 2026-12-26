import { lazy, Suspense } from "react";

const LanguageSettings = lazy(() => import("./LanguageSettings"));

export function LanguageSettingsSlot() {
  return (
    // Not a live region: the settings view announces its own results.
    <Suspense fallback={<p className="settings-hint">Loading…</p>}>
      <LanguageSettings />
    </Suspense>
  );
}
