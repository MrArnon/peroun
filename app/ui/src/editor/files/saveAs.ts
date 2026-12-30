import { type EditBase, viewerClose } from "../../api";
import { dirtyPaths } from "../dirty";
import { editorSaveAs } from "../editorApi";

// The core's dialog picks the file; null when the owner cancelled it. The unsaved paths let
// the core refuse a target open with unsaved text in another tab.
export async function saveTextAs(
  id: string,
  text: string,
  ends: "lf" | "crlf",
): Promise<{ path: string; base: EditBase } | null> {
  const out = await editorSaveAs(id, text, ends, dirtyPaths());
  if (out.kind !== "saved") return null;
  // The tab opens the new path itself; the grant outlives this id.
  try {
    await viewerClose(out.id);
  } catch {}
  return out;
}
