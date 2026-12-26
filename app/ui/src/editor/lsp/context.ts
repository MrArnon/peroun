import type { Position, Target, ViewerFile } from "../../api";
import type { OpenFile } from "../../viewer/openFile";
import type { EditorView, Text } from "../library";

// What the language features of one editor need from their view.
export type Ctx = {
  docId: string;
  file: ViewerFile;
  root: string;
  openFile: OpenFile;
  note: (text: string) => void;
  choose: (targets: Target[]) => void;
  hover: number;
  complete: number;
};

export const contexts = new WeakMap<EditorView, Ctx>();

export function position(doc: Text, pos: number): Position {
  const line = doc.lineAt(pos);
  return { line: line.number - 1, character: pos - line.from };
}

export function offsetAt(doc: Text, p: Position): number {
  if (p.line >= doc.lines) return doc.length;
  const line = doc.line(p.line + 1);
  return Math.min(line.from + p.character, line.to);
}

export const baseName = (path: string) => path.split(/[\\/]/).pop() || path;
