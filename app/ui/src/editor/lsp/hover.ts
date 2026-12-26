import type { Tooltip } from "@codemirror/view";
import { createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { MarkdownBody } from "../../viewer/markdown/MarkdownBody";
import { lspHover } from "../editorApi";
import type { EditorView } from "../library";
import { type Ctx, contexts, position } from "./context";
import { shown } from "./shown";

function markdownTip(markdown: string, c: Ctx) {
  const dom = document.createElement("div");
  dom.className = "lsp-hover";
  let root: Root | null = null;
  return {
    dom,
    mount() {
      root = createRoot(dom);
      root.render(
        createElement(MarkdownBody, { text: shown(markdown), base: null, openFile: c.openFile }),
      );
    },
    destroy() {
      const r = root;
      root = null;
      queueMicrotask(() => r?.unmount());
    },
  };
}

// A newer call, or an empty answer, gives null.
export async function hoverAt(view: EditorView, pos: number): Promise<Tooltip | null> {
  const c = contexts.get(view);
  if (!c) return null;
  const seq = ++c.hover;
  const word = view.state.wordAt(pos);
  const answer = await lspHover(c.docId, position(view.state.doc, pos)).catch(() => null);
  if (!answer?.markdown.trim() || seq !== c.hover || contexts.get(view) !== c) return null;
  return {
    pos: word?.from ?? pos,
    end: word?.to ?? pos,
    above: true,
    create: () => markdownTip(answer.markdown, c),
  };
}
