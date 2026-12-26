import { useEffect } from "react";
import type { EditorProps } from "./types";

export function EditorView(_props: EditorProps) {
  // Dynamic, so the library and the language glue stay chunks of their own.
  useEffect(() => {
    import("./library").catch(() => {});
    import("./lsp/editorLanguage").catch(() => {});
  }, []);
  return null;
}

export default EditorView;
