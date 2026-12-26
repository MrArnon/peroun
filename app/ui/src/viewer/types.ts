import type { ViewerFile } from "../api";
import type { OpenFile } from "./openFile";

export type ViewerMode = "file" | "diff";

export type ViewerTabProps = {
  path: string;
  line: number | null;
  mode: ViewerMode;
  cwd: string | null;
  visible: boolean;
  epoch: number;
  opened?: number;
  openFile: OpenFile;
};

export type KindViewProps = {
  file: ViewerFile;
  line: number | null;
  mode: ViewerMode;
  cwd: string | null;
  visible: boolean;
  reloadKey: number;
  opened?: number;
  openFile: OpenFile;
};
