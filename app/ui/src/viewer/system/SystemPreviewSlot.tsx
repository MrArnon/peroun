import { lazy, Suspense } from "react";
import type { ViewerFile } from "../../api";

export type SystemPreviewSlotProps = { file: ViewerFile; reason: "other" | "undecodable" };

const SystemPreview = lazy(() => import("./SystemPreview"));

function onWindows(): boolean {
  return /Win/.test(navigator.platform || navigator.userAgent);
}

export function SystemPreviewSlot(props: SystemPreviewSlotProps) {
  if (!onWindows()) return null;
  return (
    <Suspense fallback={null}>
      <SystemPreview {...props} />
    </Suspense>
  );
}

export default SystemPreviewSlot;
