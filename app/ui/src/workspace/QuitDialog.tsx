import type { SessionRef } from "../agent-types";

export type QuitDialogProps = { sessions: SessionRef[]; onKeep: () => void; onQuit: () => void };

export function QuitDialog(_props: QuitDialogProps) {
  return null;
}

export default QuitDialog;
