import type { ViewerFile } from "../api";
import type { OpenFile, ReviewSession } from "./openFile";

export type ViewerMode = "file" | "diff" | "edit";

export type ViewerTabProps = {
  path: string;
  line: number | null;
  mode: ViewerMode;
  cwd: string | null;
  visible: boolean;
  epoch: number;
  opened?: number;
  openFile: OpenFile;
  column?: number | null;
  agentBusy?: boolean;
  // Opened by the configuration view as a config file.
  config?: boolean;
  // line: where edit mode starts
  onMode?: (mode: ViewerMode, line?: number) => void;
  // Save As moved this tab's file to `to`.
  onRetargetTab?: (from: string, to: string) => void;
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
  column?: number | null;
  agentBusy?: boolean;
  sendToSession?: (sessionKey: string, text: string) => void;
  reviewSessions?: (path: string) => ReviewSession[];
  onMode?: (mode: ViewerMode, line?: number) => void;
  // 1-based first shown line
  onTopLine?: (line: number) => void;
};
