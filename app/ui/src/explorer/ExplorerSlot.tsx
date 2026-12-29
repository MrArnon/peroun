import { lazy, Suspense } from "react";
import type { OpenFile } from "../viewer/openFile";

export type ExplorerProps = {
  folder: string | null;
  folders: string[];
  onFolder: (folder: string) => void;
  openFile: OpenFile;
  // A file or folder moved from `from` to `to`; its tabs and unsaved text follow.
  onRetarget: (from: string, to: string) => void;
  epoch: number;
  visible: boolean;
};

const ExplorerPanel = lazy(() => import("./ExplorerPanel"));

const none = () => {};

export function ExplorerSlot(
  props: Omit<ExplorerProps, "onRetarget"> & Partial<Pick<ExplorerProps, "onRetarget">>,
) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ExplorerPanel {...props} onRetarget={props.onRetarget ?? none} />
    </Suspense>
  );
}
