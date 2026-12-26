import type { ChangeSet, EditorState, Extension, Range, RangeSet, Text } from "@codemirror/state";
import type { Decoration as Deco, DecorationSet, GutterMarker } from "@codemirror/view";
import type { Marked } from "../changes/wordPairs";
import type { ChangeModel } from "../viewer/code/changes/model";
import { markText, VISIBLE_CHARS } from "./marks";
import type { Lib } from "./setup";

export type LineMarkKind = "added" | "changed" | "notSaved" | null;

// touched: 0-based lines edited since the save
export function lineMarks(
  model: ChangeModel,
  touched: ReadonlySet<number>,
  lineCount: number,
): LineMarkKind[] {
  return Array.from({ length: lineCount }, (_, i) =>
    touched.has(i) ? "notSaved" : (model.kinds[i] ?? null),
  );
}

type Markers = RangeSet<GutterMarker>;

type Overlay = {
  model: ChangeModel | null;
  hide: boolean;
  saved: Text;
  since: ChangeSet;
  sent: { doc: Text; since: ChangeSet } | null;
  lines: DecorationSet;
  words: DecorationSet;
  removed: DecorationSet;
  kinds: Markers;
  dels: Markers;
  notSaved: Markers;
};

// The model's lines as the viewer counts them: no empty line after a final line end.
export const viewerLineCount = (doc: Text) =>
  doc.lines > 1 && doc.line(doc.lines).length === 0 ? doc.lines - 1 : doc.lines;

function textInto(parent: HTMLElement, text: string, tag?: string) {
  const host = tag ? parent.appendChild(document.createElement(tag)) : parent;
  if (tag) host.dataset.change = "del";
  let at = 0;
  for (const m of text.matchAll(VISIBLE_CHARS)) {
    host.append(text.slice(at, m.index));
    const mark = host.appendChild(document.createElement("span"));
    mark.className = "text-control";
    mark.textContent = markText(m[0].codePointAt(0) ?? 0);
    at = m.index + m[0].length;
  }
  host.append(text.slice(at));
}

function removedRows(lines: Marked[]): HTMLElement {
  const box = document.createElement("div");
  box.className = "cm-removed-rows";
  box.setAttribute("contenteditable", "false");
  for (const line of lines) {
    const row = box.appendChild(document.createElement("div"));
    row.className = "cm-removed-row";
    const no = row.appendChild(document.createElement("span"));
    no.className = "cm-removed-no";
    no.setAttribute("aria-hidden", "true");
    no.textContent = String(line.oldNo ?? "");
    const word = row.appendChild(document.createElement("span"));
    word.className = "visually-hidden";
    word.textContent = "removed ";
    const text = row.appendChild(document.createElement("span"));
    text.className = "cm-removed-text";
    if (!line.parts) textInto(text, line.text);
    else for (const p of line.parts) textInto(text, p.text, p.kind === "same" ? undefined : "mark");
  }
  return box;
}

const LABELS = { added: "added", changed: "changed", removed: "removed", notSaved: "not saved" };
const CLASSES = {
  added: "cm-gutter-added",
  changed: "cm-gutter-changed",
  removed: "cm-gutter-removed",
  notSaved: "cm-gutter-not-saved",
};
type MarkerKind = keyof typeof LABELS;

function makeOverlay(lib: Lib) {
  const { Decoration, RangeSet, StateEffect, StateField } = lib;

  class ChangeMarker extends lib.GutterMarker {
    constructor(readonly kind: MarkerKind) {
      super();
    }
    eq(other: GutterMarker) {
      return other instanceof ChangeMarker && other.kind === this.kind;
    }
    toDOM() {
      const el = document.createElement("span");
      el.className = CLASSES[this.kind];
      el.setAttribute("role", "img");
      el.setAttribute("aria-label", LABELS[this.kind]);
      return el;
    }
  }
  const markers = Object.fromEntries(
    (Object.keys(LABELS) as MarkerKind[]).map((k) => [k, new ChangeMarker(k)]),
  ) as Record<MarkerKind, ChangeMarker>;

  class RemovedWidget extends lib.WidgetType {
    constructor(readonly lines: Marked[]) {
      super();
    }
    eq(other: RemovedWidget) {
      return other.lines === this.lines;
    }
    toDOM() {
      return removedRows(this.lines);
    }
    ignoreEvent() {
      return true;
    }
  }

  const lineDeco = {
    added: Decoration.line({ class: "cm-line-added" }),
    changed: Decoration.line({ class: "cm-line-changed" }),
  };
  const wordDeco = Decoration.mark({ class: "cm-word-changed" });

  // The model's sets on the saved text.
  function build(model: ChangeModel | null, saved: Text) {
    const lines = new lib.RangeSetBuilder<Deco>();
    const words = new lib.RangeSetBuilder<Deco>();
    const kinds = new lib.RangeSetBuilder<GutterMarker>();
    const removed: Range<Deco>[] = [];
    const dels: Range<GutterMarker>[] = [];
    if (model) {
      const count = Math.min(viewerLineCount(saved), saved.lines);
      lineMarks(model, new Set(), count).forEach((kind, i) => {
        if (kind !== "added" && kind !== "changed") return;
        const line = saved.line(i + 1);
        lines.add(line.from, line.from, lineDeco[kind]);
        kinds.add(line.from, line.from, markers[kind]);
        const parts = model.parts.get(i);
        if (!parts || parts.map((p) => p.text).join("") !== line.text) return;
        let at = line.from;
        for (const p of parts) {
          if (p.kind !== "same") words.add(at, at + p.text.length, wordDeco);
          at += p.text.length;
        }
      });
      for (const [i, gone] of model.removedAt) {
        const inside = i < saved.lines;
        const pos = inside ? saved.line(i + 1).from : saved.length;
        const widget = new RemovedWidget(gone);
        removed.push(Decoration.widget({ widget, block: true, side: inside ? -1 : 1 }).range(pos));
        if (model.kinds[i] !== "changed") dels.push(markers.removed.range(pos));
      }
    }
    return {
      lines: lines.finish(),
      words: words.finish(),
      kinds: kinds.finish(),
      removed: Decoration.set(removed, true),
      dels: RangeSet.of(dels, true),
    };
  }

  const setModel = StateEffect.define<ChangeModel | null>();
  const setHidden = StateEffect.define<boolean>();
  const markSent = StateEffect.define<null>();
  const markSaved = StateEffect.define<null>();

  // Marks of lines the changes touch give way to the not-saved mark.
  function touch(o: Overlay, doc: Text, changes: ChangeSet): Overlay {
    let { lines, words, kinds, notSaved } = o;
    changes.iterChangedRanges((_fa, _ta, fromB, toB) => {
      const first = doc.lineAt(fromB);
      const last = doc.lineAt(toB);
      const range = { filter: () => false, filterFrom: first.from, filterTo: last.to };
      lines = lines.update(range);
      words = words.update(range);
      kinds = kinds.update(range);
      const add: Range<GutterMarker>[] = [];
      for (let n = first.number; n <= last.number; n++)
        add.push(markers.notSaved.range(doc.line(n).from));
      notSaved = notSaved.update({ ...range, add });
    });
    return { ...o, lines, words, kinds, notSaved };
  }

  function fresh(o: Overlay, doc: Text): Overlay {
    const sets = build(o.model, o.saved);
    const mapped: Overlay = {
      ...o,
      lines: sets.lines.map(o.since),
      words: sets.words.map(o.since),
      kinds: sets.kinds.map(o.since),
      removed: sets.removed.map(o.since),
      dels: sets.dels.map(o.since),
      notSaved: RangeSet.empty,
    };
    return touch(mapped, doc, o.since);
  }

  const field = StateField.define<Overlay>({
    create: (state) =>
      fresh(
        {
          model: null,
          hide: false,
          saved: state.doc,
          since: lib.ChangeSet.empty(state.doc.length),
          sent: null,
          lines: Decoration.none,
          words: Decoration.none,
          removed: Decoration.none,
          kinds: RangeSet.empty,
          dels: RangeSet.empty,
          notSaved: RangeSet.empty,
        },
        state.doc,
      ),
    update(o, tr) {
      let next = o;
      if (tr.docChanged) {
        const doc = tr.state.doc;
        const since = o.since.compose(tr.changes);
        const sent = o.sent && { doc: o.sent.doc, since: o.sent.since.compose(tr.changes) };
        if (doc.length === o.saved.length && doc.eq(o.saved)) {
          next = fresh({ ...o, since: lib.ChangeSet.empty(doc.length), sent }, doc);
        } else {
          next = touch(
            {
              ...o,
              since,
              sent,
              lines: o.lines.map(tr.changes),
              words: o.words.map(tr.changes),
              kinds: o.kinds.map(tr.changes),
              removed: o.removed.map(tr.changes),
              dels: o.dels.map(tr.changes),
              notSaved: o.notSaved.map(tr.changes),
            },
            doc,
            tr.changes,
          );
        }
      }
      for (const e of tr.effects) {
        if (e.is(setHidden)) next = { ...next, hide: e.value };
        else if (e.is(markSent)) {
          next = {
            ...next,
            sent: { doc: tr.state.doc, since: lib.ChangeSet.empty(tr.state.doc.length) },
          };
        } else if (e.is(markSaved) && next.sent) {
          const { doc, since } = next.sent;
          next = touch(
            { ...next, saved: doc, since, sent: null, notSaved: RangeSet.empty },
            tr.state.doc,
            since,
          );
        } else if (e.is(setModel)) next = fresh({ ...next, model: e.value }, tr.state.doc);
      }
      return next;
    },
  });

  const extension: Extension = [
    field,
    lib.EditorView.decorations.from(field, (o) => o.lines),
    lib.EditorView.decorations.from(field, (o) => o.words),
    lib.EditorView.decorations.from(field, (o) => (o.hide ? Decoration.none : o.removed)),
    lib.gutter({
      class: "cm-changes-gutter",
      markers: (view) => {
        const o = view.state.field(field);
        return [o.kinds, o.dels, o.notSaved];
      },
    }),
  ];

  // The first line of each run of marked lines, as positions.
  function blocks(state: EditorState): number[] {
    const o = state.field(field);
    const marked = new Set<number>();
    for (const set of [o.kinds, o.dels]) {
      set.between(0, state.doc.length, (from) => {
        marked.add(state.doc.lineAt(from).number);
      });
    }
    const out: number[] = [];
    for (const n of [...marked].sort((a, b) => a - b)) {
      if (!marked.has(n - 1)) out.push(state.doc.line(n).from);
    }
    return out;
  }

  return {
    extension,
    setModel,
    setHidden,
    markSent,
    markSaved,
    blocks,
    saved: (state: EditorState) => state.field(field).saved,
  };
}

export type OverlayKit = ReturnType<typeof makeOverlay>;

let kit: OverlayKit | null = null;

// One kit per library, so a parked state keeps its overlay through a remount.
export function overlayKit(lib: Lib): OverlayKit {
  kit ??= makeOverlay(lib);
  return kit;
}
