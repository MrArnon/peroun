import type { ChangeSet, Extension, Text } from "@codemirror/state";
import type { Decoration, DecorationSet, EditorView, ViewUpdate } from "@codemirror/view";
import { languageFor } from "../viewer/tokens/languages";
import { type Token, tokenize } from "../viewer/tokens/tokenize";
import type { Lib } from "./setup";

export const TOKENS_DELAY_MS = 200;

// The viewer's limits.
const MAX_BYTES = 2_000_000;
const MAX_LINES = 50_000;
const MAX_LINE_CHARS = 10_000;

type Options = { hint: string | null; bytes: number; onLarge: (large: boolean) => void };
type Flight = { doc: Text; since: ChangeSet };

const lineCount = (doc: Text) =>
  doc.lines > 1 && doc.line(doc.lines).length === 0 ? doc.lines - 1 : doc.lines;

export function tokensPlugin(lib: Lib, opts: Options): Extension {
  const marks = new Map<string, Decoration>();
  const markFor = (type: string) => {
    let mark = marks.get(type);
    if (!mark) {
      mark = lib.Decoration.mark({ class: `tok tok-${type}` });
      marks.set(type, mark);
    }
    return mark;
  };

  // Tokens of the text they answer, as ranges on it.
  function build(doc: Text, lines: Token[][]): DecorationSet {
    const out = new lib.RangeSetBuilder<Decoration>();
    const count = Math.min(lines.length, doc.lines);
    for (let i = 0; i < count; i++) {
      const line = doc.line(i + 1);
      if (line.length > MAX_LINE_CHARS) continue;
      let at = line.from;
      for (const token of lines[i]) {
        const end = Math.min(at + token.text.length, line.to);
        if (token.type && end > at) out.add(at, end, markFor(token.type));
        at = end;
        if (at >= line.to) break;
      }
    }
    return out.finish();
  }

  class Tokens {
    data: DecorationSet = lib.Decoration.none;
    decorations: DecorationSet = lib.Decoration.none;
    flight: Flight | null = null;
    stale = false;
    timer: ReturnType<typeof setTimeout> | null = null;
    live = true;

    constructor(readonly view: EditorView) {
      this.send();
    }

    update(u: ViewUpdate) {
      if (u.docChanged) {
        this.data = this.data.map(u.changes);
        if (this.flight) this.flight.since = this.flight.since.compose(u.changes);
        this.stale = true;
        if (this.timer != null) clearTimeout(this.timer);
        this.timer = setTimeout(() => {
          this.timer = null;
          if (!this.flight) this.send();
        }, TOKENS_DELAY_MS);
      }
      if (u.docChanged || u.viewportChanged) this.decorations = this.visible();
    }

    // Only the lines in view get decorations.
    visible(): DecorationSet {
      const out = new lib.RangeSetBuilder<Decoration>();
      for (const { from, to } of this.view.visibleRanges) {
        this.data.between(from, to, (f, t, value) => {
          const a = Math.max(f, from);
          const b = Math.min(t, to);
          if (b > a) out.add(a, b, value);
        });
      }
      return out.finish();
    }

    send() {
      const doc = this.view.state.doc;
      this.stale = false;
      const language = languageFor(opts.hint, doc.line(1).text);
      const large = Math.max(doc.length, opts.bytes) > MAX_BYTES || lineCount(doc) > MAX_LINES;
      opts.onLarge(large);
      if (large) this.data = lib.Decoration.none;
      if (large || !language) return;
      const lines: string[] = [];
      for (const line of doc.iterLines()) lines.push(line.length > MAX_LINE_CHARS ? "" : line);
      const flight: Flight = { doc, since: lib.ChangeSet.empty(doc.length) };
      this.flight = flight;
      tokenize(lines.join("\n"), language).then(
        (answer) => this.answer(flight, answer),
        () => this.answer(flight, null),
      );
    }

    answer(flight: Flight, lines: Token[][] | null) {
      if (!this.live || this.flight !== flight) return;
      this.flight = null;
      if (lines) {
        this.data = build(flight.doc, lines).map(flight.since);
        this.decorations = this.visible();
        this.view.dispatch({});
      }
      if (this.stale && this.timer == null) this.send();
    }

    destroy() {
      this.live = false;
      if (this.timer != null) clearTimeout(this.timer);
    }
  }

  return lib.ViewPlugin.fromClass(Tokens, { decorations: (v) => v.decorations });
}
