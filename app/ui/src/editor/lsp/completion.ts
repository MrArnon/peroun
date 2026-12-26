import type { Completion, CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import type { KeyBinding } from "@codemirror/view";
import type { CompletionItem } from "../../api";
import { lspComplete, lspResolve } from "../editorApi";
import {
  acceptCompletion,
  autocompletion,
  completionKeymap,
  type EditorView,
  keymap,
  Prec,
  snippet,
} from "../library";
import { contexts, offsetAt, position } from "./context";
import { shown } from "./shown";
import { toTemplate } from "./snippets";

const KINDS: Record<string, string> = {
  method: "method",
  function: "function",
  constructor: "function",
  field: "property",
  variable: "variable",
  class: "class",
  struct: "class",
  interface: "interface",
  module: "namespace",
  folder: "namespace",
  property: "property",
  event: "property",
  unit: "constant",
  value: "constant",
  constant: "constant",
  color: "constant",
  enum: "enum",
  enummember: "enum",
  keyword: "keyword",
  operator: "keyword",
  typeparameter: "type",
  reference: "variable",
};

export function kindName(kind: string | null): string {
  return KINDS[(kind ?? "").toLowerCase()] ?? "text";
}

const WORD = /[\p{L}\p{N}_$]+/u;
// The protocol sends no trigger characters to the webview; these cover the table's languages.
const TRIGGERS = ".:>/@<\"'";

const text = (s: string) => {
  const el = document.createElement("div");
  el.className = "lsp-doc";
  el.textContent = shown(s);
  return el;
};

function option(item: CompletionItem, docId: string, at: number, base: number): Completion {
  const doc = item.documentation;
  const label = shown(item.label);
  return {
    label: item.filterText ?? item.label,
    displayLabel: item.filterText || label !== item.label ? label : undefined,
    detail: item.detail == null ? undefined : shown(item.detail),
    type: kindName(item.kind),
    sortText: item.sortText ?? undefined,
    info: doc
      ? () => text(doc)
      : async () => {
          const r = await lspResolve(docId, item.index).catch(() => null);
          return r?.documentation ? text(r.documentation) : null;
        },
    apply: (view: EditorView, completion: Completion, from: number, to: number) => {
      const start = Math.max(0, from + at - base);
      if (item.snippet) {
        const t = toTemplate(item.insert);
        if (t.template !== t.plain.replace(/[{}]/g, "\\$&"))
          return snippet(t.template)(view, completion, start, to);
        return insert(view, start, to, t.plain);
      }
      insert(view, start, to, item.insert);
    },
  };
}

function insert(view: EditorView, from: number, to: number, insert: string) {
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + insert.length },
    userEvent: "input.complete",
    scrollIntoView: true,
  });
}

async function source(ctx: CompletionContext): Promise<CompletionResult | null> {
  const c = ctx.view && contexts.get(ctx.view);
  if (!c) return null;
  const word = ctx.matchBefore(WORD);
  const before = ctx.state.sliceDoc(ctx.pos - 1, ctx.pos);
  const trigger = !word && before && TRIGGERS.includes(before) ? before : null;
  if (!ctx.explicit && !word && !trigger) return null;
  const seq = ++c.complete;
  const list = await lspComplete(c.docId, position(ctx.state.doc, ctx.pos), trigger).catch(
    () => null,
  );
  if (!list || seq !== c.complete || ctx.aborted) return null;
  const base = word?.from ?? ctx.pos;
  const first = list.items.find((i) => i.range)?.range;
  const from = first ? Math.min(offsetAt(ctx.state.doc, first.start), ctx.pos) : base;
  return {
    from,
    options: list.items.map((item) =>
      option(item, c.docId, item.range ? offsetAt(ctx.state.doc, item.range.start) : base, from),
    ),
    validFor: list.incomplete ? undefined : /^[\p{L}\p{N}_$]*$/u,
  };
}

// Without the library's Alt keys: on macOS they type the circumflex and the grave accent.
const keys: KeyBinding[] = [
  ...completionKeymap.filter((b) => b.mac !== "Alt-`" && b.mac !== "Alt-i"),
  { key: "Tab", run: acceptCompletion },
];

export const completion = [
  autocompletion({
    override: [source],
    defaultKeymap: false,
    icons: true,
    // Below the library's 100 ms so a request starts between keys; newer requests drop older answers.
    activateOnTypingDelay: 20,
  }),
  Prec.highest(keymap.of(keys)),
];
