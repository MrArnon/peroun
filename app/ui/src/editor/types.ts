import type { ViewerFile } from "../api";
import type { OpenFile } from "../viewer/openFile";
import type { ViewerMode } from "../viewer/types";

export type EditorProps = {
  path: string;
  file: ViewerFile | null;
  line: number | null;
  column: number | null;
  cwd: string | null;
  visible: boolean;
  reloadKey: number;
  opened?: number;
  agentBusy: boolean;
  openFile: OpenFile;
  onMode: (mode: ViewerMode, line?: number) => void;
  // The file was moved or deleted.
  gone: boolean;
  // Awaited before every save; the save goes on only when it answers true.
  beforeSave?: (text: string, lineEnds: "lf" | "crlf") => Promise<boolean>;
  // Save As put this tab's text in `to`; the tab and its unsaved state follow.
  onRetargetTab?: (from: string, to: string) => void;
};
