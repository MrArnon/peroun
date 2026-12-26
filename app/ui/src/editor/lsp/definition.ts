import type { Target } from "../../api";
import { lspDefinition } from "../editorApi";
import type { EditorView } from "../library";
import { type Ctx, contexts, offsetAt, position } from "./context";

export function openTarget(view: EditorView, c: Ctx, t: Target): void {
  const { line, character } = t.range.start;
  if (t.path !== c.file.path) {
    c.openFile(t.path, { line: line + 1, column: character + 1, edit: true });
    return;
  }
  const at = offsetAt(view.state.doc, t.range.start);
  view.dispatch({ selection: { anchor: at }, scrollIntoView: true });
  view.focus();
}

export async function goToDefinition(view: EditorView, pos: number): Promise<void> {
  const c = contexts.get(view);
  if (!c) return;
  const targets = await lspDefinition(c.docId, position(view.state.doc, pos)).catch(() => null);
  if (!targets || contexts.get(view) !== c) return;
  if (targets.length === 0) c.note("No definition found");
  else if (targets.length > 1) c.choose(targets);
  else openTarget(view, c, targets[0]);
}
