import { lazy, Suspense } from "react";

const SettingsView = lazy(() =>
  import("./SettingsView").then((m) => ({ default: m.SettingsView })),
);

export function SettingsSlot(props: { onProfilesChanged?: () => void }) {
  return (
    <Suspense fallback={<p role="status">Loading settings…</p>}>
      <SettingsView {...props} />
    </Suspense>
  );
}
