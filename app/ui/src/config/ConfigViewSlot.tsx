import { lazy, Suspense } from "react";

export type ConfigViewProps = {
  folders: { path: string; label: string }[];
  visible: boolean;
  openEditor(path: string): void;
};

const ConfigView = lazy(() => import("./ConfigView").then((m) => ({ default: m.ConfigView })));

export function ConfigViewSlot(props: ConfigViewProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ConfigView {...props} />
    </Suspense>
  );
}
