import { lazy, Suspense } from "react";
import type { Preview } from "./types";

// outcome: a line to show after a save, such as a conflict; the caller saves.
export type ConfigDiffProps = {
  preview: Preview;
  busy: boolean;
  outcome: string | null;
  onSave(): void;
  onCancel(): void;
};

const ConfigDiff = lazy(() => import("./ConfigDiff").then((m) => ({ default: m.ConfigDiff })));

export function ConfigDiffSlot(props: ConfigDiffProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ConfigDiff {...props} />
    </Suspense>
  );
}
