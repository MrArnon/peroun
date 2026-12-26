import { lazy, Suspense } from "react";
import type { OpenFile } from "../viewer/openFile";

export type QuickOpenProps = {
  open: boolean;
  folder: string | null;
  // The paths quick open opened in this window, newest first.
  recent: string[];
  openFile: OpenFile;
  onClose: () => void;
};

const QuickOpen = lazy(() => import("./QuickOpen"));

export function QuickOpenSlot(props: QuickOpenProps) {
  if (!props.open) return null;
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <QuickOpen {...props} />
    </Suspense>
  );
}
