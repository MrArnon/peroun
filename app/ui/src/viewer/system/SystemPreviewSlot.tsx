import { lazy, Suspense } from "react";
import type { ViewerFile } from "../../api";

export type SystemPreviewSlotProps = { file: ViewerFile; reason: "other" | "undecodable" };

const SystemPreview = lazy(() => import("./SystemPreview"));

export function SystemPreviewSlot(props: SystemPreviewSlotProps) {
  return (
    <Suspense fallback={null}>
      <SystemPreview {...props} />
    </Suspense>
  );
}

export default SystemPreviewSlot;
