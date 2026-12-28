import { lazy, Suspense } from "react";
import type { SlideLayoutDeck, ViewerFile } from "../../api";

export type SlideViewSlotProps = { file: ViewerFile; deck: SlideLayoutDeck; visible: boolean };

const SlideView = lazy(() => import("./SlideView"));

export function SlideViewSlot(props: SlideViewSlotProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <SlideView {...props} />
    </Suspense>
  );
}

export default SlideViewSlot;
