import type { Extension } from "@codemirror/state";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import type { DiagnosticsEvent, LspDoc, ServerStatus, Target, ViewerFile } from "../../api";
import { currentPlatform } from "../../keyboard";
import type { OpenFile } from "../../viewer/openFile";
import { DIAGNOSTICS_EVENT, STATUS_EVENT } from "../editorApi";
import { EditorView, hoverTooltip, keymap, Prec, type Text, ViewPlugin } from "../library";
import { completion } from "./completion";
import { type Ctx, contexts } from "./context";
import { goToDefinition } from "./definition";
import { applyDiagnostics, countText, diagnosticsExtension, pin, step } from "./diagnostics";
import { hoverAt } from "./hover";
import { makeSync } from "./sync";

export type LanguageProps = {
  view: EditorView;
  doc: LspDoc;
  // The text the document was opened with.
  sent: Text;
  file: ViewerFile;
  openFile: OpenFile;
  slot: HTMLElement | null;
  install: (extension: Extension) => void;
  reopen: () => void;
  handle: { current: { save: () => void } | null };
};

function pinHover(view: EditorView): boolean {
  const head = view.state.selection.main.head;
  hoverAt(view, head).then((tip) => {
    if (tip && view.state.selection.main.head === head) view.dispatch({ effects: pin.of(tip) });
  });
  return true;
}

function features(sync: ReturnType<typeof makeSync>): Extension {
  const mac = currentPlatform() === "mac";
  return [
    ViewPlugin.define((v) => {
      sync.attach(v);
      return { update: (u) => sync.update(u) };
    }),
    diagnosticsExtension,
    hoverTooltip((v, pos) => hoverAt(v, pos), { hoverTime: 600 }),
    completion,
    Prec.high(
      keymap.of([
        { key: "F8", run: (v) => step(v, 1), shift: (v) => step(v, -1) },
        {
          key: "F12",
          run: (v) => {
            void goToDefinition(v, v.state.selection.main.head);
            return true;
          },
        },
        { key: "Mod-i", run: pinHover },
      ]),
    ),
    EditorView.domEventHandlers({
      mousedown: (e, v) => {
        if (e.button !== 0 || !(mac ? e.metaKey : e.ctrlKey)) return false;
        const pos = v.posAtCoords({ x: e.clientX, y: e.clientY });
        if (pos == null) return false;
        void goToDefinition(v, pos);
        e.preventDefault();
        return true;
      },
    }),
  ];
}

export function useLanguage(p: LanguageProps) {
  const { view, doc } = p;
  const [status, setStatus] = useState<ServerStatus>(doc.status);
  const [counts, setCounts] = useState("");
  const [note, setNote] = useState<string | null>(null);
  const [targets, setTargets] = useState<Target[] | null>(null);
  const live = useRef(p);
  live.current = p;

  // biome-ignore lint/correctness/useExhaustiveDependencies: one setup per opened document
  useEffect(() => {
    const sync = makeSync(doc.docId, p.sent);
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ctx: Ctx = {
      docId: doc.docId,
      file: p.file,
      root: doc.status.root,
      openFile: (path, opts) => live.current.openFile(path, opts),
      note: (text) => {
        clearTimeout(timer);
        setNote(text);
        timer = setTimeout(() => setNote(null), 3_000);
      },
      choose: setTargets,
      hover: 0,
      complete: 0,
    };
    contexts.set(view, ctx);
    p.install(features(sync));
    p.handle.current = { save: () => sync.save() };
    const offs = [
      listen<DiagnosticsEvent>(DIAGNOSTICS_EVENT, ({ payload: d }) => {
        if (d.docId !== doc.docId || (d.version != null && d.version !== sync.version())) return;
        applyDiagnostics(view, sync, d.items);
        setCounts(countText(d.items));
      }),
      listen<ServerStatus>(STATUS_EVENT, ({ payload: s }) => {
        if (s.group === doc.status.group && s.root === doc.status.root) setStatus(s);
      }),
    ];
    return () => {
      sync.stop();
      clearTimeout(timer);
      if (contexts.get(view) === ctx) contexts.delete(view);
      p.handle.current = null;
      live.current.install([]);
      for (const off of offs)
        off.then(
          (f) => f(),
          () => {},
        );
    };
  }, []);

  return { status, setStatus, counts, note, targets, setTargets, docId: doc.docId };
}
