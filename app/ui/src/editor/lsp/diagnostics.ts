import type { Diagnostic as LintDiagnostic } from "@codemirror/lint";
import type { RangeSet } from "@codemirror/state";
import type { Tooltip } from "@codemirror/view";
import type { Diagnostic } from "../../api";
import {
  type EditorView,
  forEachDiagnostic,
  GutterMarker,
  gutter,
  RangeSetBuilder,
  StateEffect,
  StateField,
  setDiagnostics,
  showTooltip,
} from "../library";
import { offsetAt } from "./context";
import { shown } from "./shown";
import type { Sync } from "./sync";

type Severity = LintDiagnostic["severity"];

const SEVERITY: Record<Diagnostic["severity"], Severity> = {
  error: "error",
  warning: "warning",
  information: "info",
  hint: "hint",
};
const RANK: Severity[] = ["hint", "info", "warning", "error"];
const SHAPE = { error: "✕", warning: "▲", info: "●", hint: "○" };
const WORD = { error: "Error", warning: "Warning", info: "Information", hint: "Hint" };
const PLURAL: [Diagnostic["severity"], string, string][] = [
  ["error", "error", "errors"],
  ["warning", "warning", "warnings"],
  ["information", "information message", "information messages"],
  ["hint", "hint", "hints"],
];

class Mark extends GutterMarker {
  constructor(readonly severity: Severity) {
    super();
  }
  eq(other: Mark) {
    return other.severity === this.severity;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = `lsp-mark lsp-${this.severity}`;
    el.textContent = SHAPE[this.severity];
    el.title = WORD[this.severity];
    return el;
  }
}

// A tooltip held until the selection or the text changes: F8's diagnostics and ⌘I's hover.
export const pin = StateEffect.define<Tooltip | null>();
const pinned = StateField.define<Tooltip | null>({
  create: () => null,
  update(value, tr) {
    for (const e of tr.effects) if (e.is(pin)) return e.value;
    return tr.docChanged || tr.selection ? null : value;
  },
  provide: (f) => showTooltip.from(f),
});

const setMarks = StateEffect.define<RangeSet<GutterMarker>>();
const marks = StateField.define<RangeSet<GutterMarker>>({
  create: () => new RangeSetBuilder<GutterMarker>().finish(),
  update(value, tr) {
    for (const e of tr.effects) if (e.is(setMarks)) return e.value;
    return value.map(tr.changes);
  },
});

export const diagnosticsExtension = [
  pinned,
  marks,
  gutter({ class: "lsp-gutter", markers: (v) => v.state.field(marks) }),
];

export function countText(items: Diagnostic[]): string {
  return PLURAL.map(([severity, one, many]) => {
    const n = items.filter((d) => d.severity === severity).length;
    return n ? `${n} ${n === 1 ? one : many}` : "";
  })
    .filter(Boolean)
    .join(", ");
}

// Positions are the last sent version's, mapped through the edits made since.
export function applyDiagnostics(view: EditorView, sync: Sync, items: Diagnostic[]): void {
  const base = sync.base();
  const doc = view.state.doc;
  const list: LintDiagnostic[] = items.map((d) => {
    const from = Math.min(sync.map(offsetAt(base, d.range.start)), doc.length);
    const to = Math.max(from, Math.min(sync.map(offsetAt(base, d.range.end)), doc.length));
    const severity = SEVERITY[d.severity];
    return {
      from,
      to,
      severity,
      message: shown(d.message),
      source: d.source == null ? undefined : shown(d.source),
      renderMessage: () => document.createTextNode(`${WORD[severity]}: ${shown(d.message)}`),
    };
  });
  const worst = new Map<number, Severity>();
  for (const d of list) {
    const line = doc.lineAt(d.from).from;
    const had = worst.get(line);
    if (!had || RANK.indexOf(d.severity) > RANK.indexOf(had)) worst.set(line, d.severity);
  }
  const builder = new RangeSetBuilder<GutterMarker>();
  for (const line of [...worst.keys()].sort((a, b) => a - b)) {
    builder.add(line, line, new Mark(worst.get(line) as Severity));
  }
  const spec = setDiagnostics(view.state, list);
  view.dispatch({ effects: [spec.effects ?? [], setMarks.of(builder.finish())].flat() });
}

function messages(view: EditorView, from: number, to: number): Tooltip {
  return {
    pos: from,
    end: to,
    above: true,
    create: () => {
      const dom = document.createElement("ul");
      dom.className = "cm-tooltip-lint";
      forEachDiagnostic(view.state, (d, f, t) => {
        if (f > to || t < from) return;
        const li = document.createElement("li");
        li.className = `cm-diagnostic cm-diagnostic-${d.severity}`;
        li.textContent = `${WORD[d.severity]}: ${d.message}`;
        dom.append(li);
      });
      return { dom };
    },
  };
}

export function step(view: EditorView, direction: 1 | -1): boolean {
  const all: [number, number][] = [];
  forEachDiagnostic(view.state, (_d, from, to) => {
    all.push([from, to]);
  });
  if (all.length === 0) return false;
  const at = view.state.selection.main.from;
  const next =
    direction > 0
      ? (all.find(([f]) => f > at) ?? all[0])
      : ([...all].reverse().find(([f]) => f < at) ?? all[all.length - 1]);
  view.dispatch({
    selection: { anchor: next[0], head: next[1] },
    scrollIntoView: true,
    effects: pin.of(messages(view, next[0], next[1])),
  });
  return true;
}
