import { lazy, Suspense } from "react";
import type { ViewerFile } from "../../api";
import type { ChangeModel } from "../code/changes/model";
import type { SessionLinks } from "../openFile";

export type ReviewSlotProps = {
  file: ViewerFile;
  cwd: string | null;
  model: ChangeModel | null;
  lines: string[];
  mode: "file" | "inline" | "side";
  agentBusy: boolean;
  editing: boolean;
  // TextContent.hash of the text shown; null before the first read
  baseHash: string | null;
  ends: "lf" | "crlf";
  sendToSession: SessionLinks["sendToSession"];
  reviewSessions: SessionLinks["reviewSessions"];
  onReload: () => void;
  // the tab's close asks `ask` first when one is set
  guard: (ask: (() => Promise<boolean>) | null) => void;
};

const ReviewParts = lazy(() => import("./ReviewParts"));

export function ReviewSlot(props: ReviewSlotProps) {
  return (
    <Suspense fallback={null}>
      <ReviewParts {...props} />
    </Suspense>
  );
}

export default ReviewSlot;
