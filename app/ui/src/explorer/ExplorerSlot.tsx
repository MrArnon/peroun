import { lazy, Suspense } from "react";
import type { OpenFile } from "../viewer/openFile";

export type ExplorerProps = {
  folder: string | null;
  folders: string[];
  onFolder: (folder: string) => void;
  openFile: OpenFile;
  epoch: number;
  visible: boolean;
};

const ExplorerPanel = lazy(() => import("./ExplorerPanel"));

export function ExplorerSlot(props: ExplorerProps) {
  return (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <ExplorerPanel {...props} />
    </Suspense>
  );
}
