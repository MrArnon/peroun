import type { Extension } from "@codemirror/state";
import type { Decoration, DecorationSet, EditorView, ViewUpdate } from "@codemirror/view";
import type { Lib } from "./setup";

export const VISIBLE_CHARS =
  // biome-ignore lint/suspicious/noControlCharactersInRegex: the characters to make visible
  /[\u0000-\u0008\u000B-\u001F\u007F-\u009F\u200B-\u200F\u202A-\u202E\u2060\u2066-\u2069\uFEFF]/gu;

const code = (codePoint: number) => `U+${codePoint.toString(16).toUpperCase().padStart(4, "0")}`;

export const markText = (codePoint: number) => `<${code(codePoint)}>`;

// The characters stay in the text; only their drawing changes, in the lines in view.
export function visibleMarks(lib: Lib): Extension {
  class Mark extends lib.WidgetType {
    constructor(readonly codePoint: number) {
      super();
    }
    eq(other: Mark) {
      return other.codePoint === this.codePoint;
    }
    toDOM() {
      const span = document.createElement("span");
      span.className = "cm-specialChar text-control";
      span.textContent = markText(this.codePoint);
      span.title = code(this.codePoint);
      return span;
    }
    ignoreEvent() {
      return false;
    }
  }
  const cache = new Map<number, Decoration>();
  const decoFor = (codePoint: number) => {
    let deco = cache.get(codePoint);
    if (!deco) {
      deco = lib.Decoration.replace({ widget: new Mark(codePoint) });
      cache.set(codePoint, deco);
    }
    return deco;
  };
  const build = (view: EditorView): DecorationSet => {
    const out = new lib.RangeSetBuilder<Decoration>();
    for (const { from, to } of view.visibleRanges) {
      const text = view.state.doc.sliceString(from, to);
      for (const m of text.matchAll(VISIBLE_CHARS)) {
        const at = from + m.index;
        out.add(at, at + m[0].length, decoFor(m[0].codePointAt(0) ?? 0));
      }
    }
    return out.finish();
  };
  return lib.ViewPlugin.define(
    (view) => ({
      decorations: build(view),
      update(u: ViewUpdate) {
        if (u.docChanged || u.viewportChanged) this.decorations = build(u.view);
      },
    }),
    { decorations: (v) => v.decorations },
  );
}
