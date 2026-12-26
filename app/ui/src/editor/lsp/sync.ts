import type { ViewUpdate } from "@codemirror/view";
import type { TextChange } from "../../api";
import { lspChange, lspSave } from "../editorApi";
import type { ChangeSet, EditorView, Text } from "../library";
import { position } from "./context";

export const SYNC_EVERY_MS = 100;

// Last change first: each then applies to the result of the ones before it.
export function toChanges(changes: ChangeSet, before: Text): TextChange[] {
  const out: TextChange[] = [];
  changes.iterChanges((fromA, toA, _fromB, _toB, inserted) => {
    out.unshift({
      range: { start: position(before, fromA), end: position(before, toA) },
      text: inserted.toString(),
    });
  });
  return out;
}

export type Sync = ReturnType<typeof makeSync>;

export function makeSync(docId: string, sent: Text) {
  let view: EditorView | null = null;
  let version = 1;
  let pending: TextChange[] = [];
  // The changes since `base`, the text of the last version sent.
  let since: ChangeSet | null = null;
  let base = sent;
  let known = sent;
  let resync = false;
  let timer: ReturnType<typeof setTimeout> | null = null;

  const flush = () => {
    if (timer) clearTimeout(timer);
    timer = null;
    if (!view || (!resync && pending.length === 0)) return;
    const changes = resync ? [{ range: null, text: view.state.doc.toString() }] : pending;
    version++;
    pending = [];
    since = null;
    base = view.state.doc;
    resync = false;
    lspChange(docId, version, changes).then(
      (r) => {
        if (r?.resync) {
          resync = true;
          schedule();
        }
      },
      () => {},
    );
  };
  const schedule = () => {
    timer ??= setTimeout(flush, SYNC_EVERY_MS);
  };

  return {
    // A fresh state (a reload from disk) holds text the core may not have.
    attach(v: EditorView) {
      view = v;
      if (!v.state.doc.eq(known)) {
        resync = true;
        known = v.state.doc;
        schedule();
      }
    },
    update(u: ViewUpdate) {
      for (const tr of u.transactions) {
        if (!tr.docChanged) continue;
        pending.push(...toChanges(tr.changes, tr.startState.doc));
        since = since ? since.compose(tr.changes) : tr.changes;
      }
      known = u.state.doc;
      if (u.docChanged) schedule();
    },
    // Where a position of the last version sent is now.
    map(pos: number) {
      const at = Math.min(pos, base.length);
      return since ? since.mapPos(at) : at;
    },
    base: () => base,
    version: () => version,
    save() {
      flush();
      lspSave(docId).catch(() => {});
    },
    stop() {
      if (timer) clearTimeout(timer);
      timer = null;
      view = null;
    },
  };
}
