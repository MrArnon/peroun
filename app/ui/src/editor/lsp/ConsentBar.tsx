import type { ServerStatus } from "../../api";
import { baseName } from "./context";
import { shown } from "./shown";

// Folders whose bar the owner put off until the window closes.
export const dismissed = new Set<string>();

type Props = { status: ServerStatus; onOn: () => void; onNo: () => void };

export function ConsentBar({ status, onOn, onNo }: Props) {
  const program = status.program ? shown(status.program) : null;
  return (
    <div className="editor-line lsp-bar" role="status">
      <span>
        Language features run{" "}
        <code title={program ?? undefined}>
          {program ? baseName(program) : "a language server"}
        </code>{" "}
        on this folder's code, and it may run the project's own tools. Turn them on for{" "}
        {shown(baseName(status.folder))}?
      </span>
      <button type="button" onClick={onOn}>
        Turn on
      </button>
      <button type="button" onClick={onNo}>
        Not now
      </button>
    </div>
  );
}
