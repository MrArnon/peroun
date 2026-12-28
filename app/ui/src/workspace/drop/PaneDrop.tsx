import type { ViewerFile } from "../../api";

export type PaneDropProps = {
  paneId: string;
  onOpen: (files: ViewerFile[], paneId: string) => void;
};

export function PaneDropTarget(_props: PaneDropProps) {
  return null;
}

export default PaneDropTarget;
