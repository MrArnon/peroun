import type { EditorState, Extension, Text } from "@codemirror/state";
import type { EditorView as View, ViewUpdate } from "@codemirror/view";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import {
  type EditBase,
  type EditorText,
  type FileDiff,
  type LineEnds,
  type LspDoc,
  viewerClose,
  viewerOpen,
} from "../api";
import { currentPlatform } from "../keyboard";
import { buildModel } from "../viewer/code/changes/model";
import { SummaryLine } from "../viewer/code/changes/SummaryLine";
import { languageFor, languageName } from "../viewer/tokens/languages";
import { gitFileDiffFull, viewerStat } from "../viewer/viewerApi";
import { CompareDialog, Question } from "./CompareDialog";
import { ConflictBar } from "./ConflictBar";
import {
  drop,
  type EditorHandle,
  editorFor,
  isDirty,
  onQuitRefused,
  park,
  registerEditor,
  setDirty,
  unpark,
} from "./dirty";
import { editorCompare, editorOpen, editorSave, lspClose, lspOpen } from "./editorApi";
import { saveTextAs } from "./files/saveAs";
import { type Ends, endsLabel, endsToWrite } from "./lineEnds";
import { viewerLineCount } from "./overlay";
import { StatusStrip } from "./StatusStrip";
import { buildSetup, type Lib, type Setup } from "./setup";
import type { EditorProps } from "./types";
import "../viewer/tokens/tokens.css";
import "./editor.css";

export const MAX_EDIT_LINE_CHARS = 1_000_000;

const WRAP_KEY = "peroun.viewer.wrap";
const MIXED = "This file mixes line ends. Save with LF or CRLF?";
const ENCODINGS: Record<EditorText["encoding"], string> = {
  "utf-8": "UTF-8",
  "utf-8-bom": "UTF-8 with BOM",
  "utf-16le": "UTF-16 LE",
  "utf-16be": "UTF-16 BE",
  lossy: "UTF-8",
};

// What a dirty editor leaves in the registry when it unmounts.
type Parked = {
  state: EditorState;
  saved: Text;
  base: EditBase | null;
  read: LineEnds;
  chosen: Ends | null;
  encoding: EditorText["encoding"];
  writable: boolean;
  readOnly: string | null;
  name: string;
  // Where a save still in flight at the unmount reports, once an editor took this state back.
  follow?: (saved: Saved) => void;
};

type Saved = { base: EditBase; saved: Text; read: Ends };

type Session = Omit<Parked, "state" | "follow"> & {
  view: View | null;
  // The language glue's extension, kept across a new state.
  lang: Extension;
  setup: Setup | null;
  marked: boolean;
  saving: boolean;
  // The disk's base while the conflict bar is up.
  disk: EditBase | null;
};

function tooLong(text: string): boolean {
  const ends = /\r\n?|\n/g;
  let start = 0;
  for (let m = ends.exec(text); ; m = ends.exec(text)) {
    const end = m ? m.index : text.length;
    if (end - start > MAX_EDIT_LINE_CHARS) return true;
    if (!m) return false;
    start = end + m[0].length;
  }
}

// The status strip counts characters, so a surrogate pair is one.
function columnOf(text: string): number {
  let column = 1;
  for (let i = 0; i < text.length; i++, column++) {
    const c = text.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff) {
      const d = text.charCodeAt(i + 1);
      if (d >= 0xdc00 && d <= 0xdfff) i++;
    }
  }
  return column;
}

// Columns that come in (links, search, language servers) count UTF-16 units; never split a pair.
function offsetOf(text: string, column: number): number {
  const at = Math.min(Math.max(Math.trunc(column) - 1, 0), text.length);
  const c = text.charCodeAt(at);
  return c >= 0xdc00 && c <= 0xdfff && at > 0 ? at - 1 : at;
}

function readWrap(): boolean {
  try {
    return localStorage.getItem(WRAP_KEY) === "true";
  } catch {
    return false;
  }
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const isClean = (doc: Text, saved: Text) => doc.length === saved.length && doc.eq(saved);

// A chosen line end other than the file's own is an unsaved change too.
const endsChanged = (read: LineEnds, chosen: Ends | null) =>
  chosen != null && chosen !== endsToWrite(read, null);

// The unmounted view closed its id, so the parked text saves through a fresh one.
function parkedHandle(path: string, p: Parked): EditorHandle {
  return {
    blocked: () =>
      !p.base || !p.writable
        ? `${p.name} cannot be saved; open it to copy the text`
        : endsToWrite(p.read, p.chosen)
          ? null
          : `${p.name} mixes line ends; open it to choose`,
    discard: () => drop(path),
    save: async () => {
      const ends = endsToWrite(p.read, p.chosen);
      if (!ends || !p.base || !p.writable) return false;
      let id: string;
      try {
        id = (await viewerOpen(path)).id;
      } catch {
        return false;
      }
      try {
        const out = await editorSave(id, p.state.doc.toString(), p.base.hash, ends);
        if (out.kind !== "saved") return false;
        p.base = out.base;
        p.saved = p.state.doc;
        p.read = ends;
        // The next mount reads the saved file from disk; the handle stays until then.
        unpark(path);
        setDirty(path, false);
        return true;
      } catch {
        return false;
      } finally {
        Promise.resolve()
          .then(() => viewerClose(id))
          .catch(() => {});
      }
    },
  };
}

type Ask = { text: string; choices: string[]; answer: (choice: string) => void };
type Summary = {
  reason: string | null;
  counts: { added: number; removed: number } | null;
  blocks: number;
  untracked?: boolean;
};
type Cursor = { line: number; column: number; selected: number };
type Problem = { text: string; reload: boolean };
type Compare = { diff: FileDiff | null; error: string | null };
type Glue = {
  Language: typeof import("./lsp/editorLanguage").default;
  doc: LspDoc;
  sent: Text;
  n: number;
};

const NO_SUMMARY: Summary = { reason: null, counts: null, blocks: 0 };

function diffReason(diff: FileDiff | null | undefined): string | null {
  return diff?.binary ? "Binary file" : diff?.tooLarge ? "Too large to compare" : null;
}

export function EditorView(props: EditorProps) {
  const { path, file, visible, gone, agentBusy } = props;
  const name = file?.name ?? path.split(/[\\/]/).pop() ?? path;
  const host = useRef<HTMLDivElement>(null);
  const [lib, setLib] = useState<Lib | null>(null);
  const [phase, setPhase] = useState<"loading" | "ready" | "long" | "empty">("loading");
  const [problem, setProblem] = useState<Problem | null>(null);
  const [cursor, setCursor] = useState<Cursor>({ line: 1, column: 1, selected: 0 });
  const [ends, setEnds] = useState<{ read: LineEnds; chosen: Ends | null }>({
    read: "lf",
    chosen: null,
  });
  const [encoding, setEncoding] = useState<EditorText["encoding"]>("utf-8");
  const [readOnlyLine, setReadOnlyLine] = useState<string | null>(null);
  const [conflict, setConflict] = useState<{ disk: EditBase | null } | null>(null);
  const [flash, setFlash] = useState<string | null>(null);
  const [large, setLarge] = useState(false);
  const [summary, setSummary] = useState<Summary>(NO_SUMMARY);
  const [hideRemoved, setHideRemoved] = useState(false);
  const [wrap, setWrap] = useState(readWrap);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [compare, setCompare] = useState<Compare | null>(null);
  const [language, setLanguage] = useState<string | null>(null);
  const [showKeys, setShowKeys] = useState(false);
  const [glue, setGlue] = useState<Glue | null>(null);
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const [views, setViews] = useState(0);
  const lspDoc = useRef<string | null>(null);
  const lspTried = useRef(false);
  const lspHandle = useRef<{ save: () => void } | null>(null);
  const closeLanguage = () => {
    const id = lspDoc.current;
    lspDoc.current = null;
    session.current.lang = [];
    setGlue(null);
    if (id) lspClose(id).catch(() => {});
  };
  const onMode = (...args: Parameters<EditorProps["onMode"]>) => {
    closeLanguage();
    props.onMode(...args);
  };
  const toolbar = useRef<HTMLDivElement>(null);
  const roving = useRef(0);
  const platform = currentPlatform();

  const session = useRef<Session>({
    view: null,
    lang: [],
    setup: null,
    saved: null as unknown as Text,
    base: null,
    read: "lf",
    chosen: null,
    encoding: "utf-8",
    writable: true,
    readOnly: null,
    name,
    marked: false,
    saving: false,
    disk: null,
  });
  const { beforeSave, onRetargetTab } = props;
  const live = useRef({ file, visible, name, onMode, beforeSave, onRetargetTab });
  live.current = { file, visible, name, onMode, beforeSave, onRetargetTab };
  const flashTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const overlaySeq = useRef(0);
  const lastReload = useRef(props.reloadKey);
  // What the unmount parked, for a save still in flight then.
  const parkedBy = useRef<{ state: Parked; handle: EditorHandle } | null>(null);

  // A newer question, or the view closing, answers the open one with "Cancel".
  const pending = useRef<((choice: string) => void) | null>(null);
  const question = (text: string, choices: string[]) =>
    new Promise<string>((resolve) => {
      pending.current?.("Cancel");
      const answer = (choice: string) => {
        if (pending.current !== answer) return;
        pending.current = null;
        setAsk(null);
        resolve(choice);
      };
      pending.current = answer;
      setAsk({ text, choices, answer });
    });

  const showFlash = (text: string, ms: number) => {
    if (flashTimer.current) clearTimeout(flashTimer.current);
    setFlash(text);
    flashTimer.current = setTimeout(() => setFlash(null), ms);
  };

  const syncDirty = () => {
    const s = session.current;
    if (!s.view) return;
    const now = !isClean(s.view.state.doc, s.saved) || endsChanged(s.read, s.chosen);
    if (now === s.marked) return;
    s.marked = now;
    setDirty(path, now);
  };

  const onUpdate = (u: ViewUpdate) => {
    if (u.docChanged) syncDirty();
    if (u.docChanged || u.selectionSet) showCursor(u.state);
  };

  const showCursor = (state: EditorState) => {
    const head = state.selection.main.head;
    const line = state.doc.lineAt(head);
    const selected = state.selection.ranges.reduce((n, r) => n + (r.to - r.from), 0);
    setCursor({
      line: line.number,
      column: columnOf(state.doc.sliceString(line.from, head)),
      selected,
    });
  };

  const refreshOverlay = async () => {
    const s = session.current;
    const f = live.current.file;
    const seq = ++overlaySeq.current;
    if (!f) return;
    if (!f.repo) {
      setSummary({ ...NO_SUMMARY, reason: "Not in a git repository" });
      return;
    }
    let diff: FileDiff | null = null;
    let reason: string | null;
    try {
      diff = (await gitFileDiffFull(f.repo.cwd, f.repo.path)) ?? null;
      reason = diffReason(diff);
    } catch (e) {
      const text = message(e);
      reason = /ignored by git/i.test(text) ? "Ignored by git" : text;
    }
    const view = s.view;
    if (seq !== overlaySeq.current || !view || !s.setup) return;
    const untracked = diff?.status === "untracked" && !reason;
    const model =
      diff && !reason && !untracked
        ? buildModel(diff, viewerLineCount(s.setup.overlay.saved(view.state)))
        : null;
    view.dispatch({ effects: s.setup.overlay.setModel.of(model) });
    setSummary(
      model
        ? { reason: null, counts: model, blocks: model.blocks.length }
        : { ...NO_SUMMARY, reason, untracked },
    );
  };

  const extensionsFor = (setup: Setup, text: string, readOnly: boolean) =>
    setup.extensions({
      name: live.current.name,
      text,
      hint: live.current.file?.language ?? null,
      bytes: live.current.file?.bytes ?? 0,
      platform,
      readOnly,
      wrap,
      language: session.current.lang,
      onUpdate: (u) => act.current.onUpdate(u),
      onLarge: (on) => setLarge(on),
      onWrapKey: () => act.current.toggleWrap(),
      onStep: (direction) => act.current.step(direction),
    });

  // Session values a load or an unpark brings, mirrored in what the strip shows.
  const adopt = (from: Omit<Parked, "state" | "saved">, saved: Text) => {
    const s = session.current;
    Object.assign(s, from, { saved });
    setEnds({ read: from.read, chosen: from.chosen });
    setEncoding(from.encoding);
    setReadOnlyLine(from.writable ? null : (from.readOnly ?? "This file is read-only"));
  };

  const fromText = (t: EditorText) => ({
    base: t.base,
    read: t.lineEnds,
    chosen: null,
    encoding: t.encoding,
    writable: t.writable,
    readOnly: t.readOnly,
    name: live.current.name,
  });

  // The line ends to write, asked for when the file mixes them; null: not now.
  const endsNow = async (quiet: boolean): Promise<Ends | null> => {
    const s = session.current;
    const write = endsToWrite(s.read, s.chosen);
    if (write) return write;
    if (!live.current.visible || quiet) return null;
    const choice = await question(MIXED, ["LF", "CRLF", "Cancel"]);
    if (choice === "Cancel") return null;
    s.chosen = choice === "CRLF" ? "crlf" : "lf";
    setEnds({ read: s.read, chosen: s.chosen });
    return s.chosen;
  };

  const save = async (hash?: string, quiet = false): Promise<boolean> => {
    const s = session.current;
    const f = live.current.file;
    if (!s.view || !s.setup || !f || !s.base || !s.writable || s.saving) return false;
    const write = await endsNow(quiet);
    if (!write) return false;
    const view = s.view;
    if (!view) return false;
    const doc = view.state.doc;
    const overlay = s.setup.overlay;
    const gate = live.current.beforeSave;
    if (gate) {
      // The review it opens can be answered only in the shown tab.
      if (!live.current.visible || quiet) return false;
      s.saving = true;
      let go = false;
      try {
        go = await gate(doc.toString(), write);
      } catch (e) {
        setProblem({ text: message(e), reload: false });
      } finally {
        s.saving = false;
      }
      if (!go || s.view !== view || !s.base) return false;
    }
    view.dispatch({ effects: overlay.markSent.of(null) });
    s.saving = true;
    let out: Awaited<ReturnType<typeof editorSave>>;
    try {
      out = await editorSave(f.id, doc.toString(), hash ?? s.base.hash, write);
    } catch (e) {
      setProblem({ text: message(e), reload: false });
      return false;
    } finally {
      s.saving = false;
    }
    if (s.view !== view) {
      const p = parkedBy.current;
      if (out.kind !== "saved" || !p) return out.kind === "saved";
      const done: Saved = { base: out.base, saved: doc, read: write };
      Object.assign(p.state, done);
      p.state.follow?.(done);
      const clean = isClean(p.state.state.doc, doc) && !endsChanged(write, p.state.chosen);
      if (clean && editorFor(path) === p.handle) {
        unpark(path);
        setDirty(path, false);
      }
      return true;
    }
    if (out.kind === "conflict") {
      s.disk = out.disk;
      setConflict({ disk: out.disk });
      return false;
    }
    if (out.kind === "invalid" || out.kind === "cancelled") {
      const first = out.kind === "invalid" ? out.problems[0] : undefined;
      setProblem({ text: first ? `Not saved: ${first.message}` : "Not saved", reload: false });
      return false;
    }
    s.base = out.base;
    s.saved = doc;
    s.read = write;
    lspHandle.current?.save();
    setEnds({ read: write, chosen: s.chosen });
    s.disk = null;
    setConflict(null);
    setProblem(null);
    if (s.view === view) view.dispatch({ effects: overlay.markSaved.of(null) });
    syncDirty();
    showFlash("Saved", 2_000);
    refreshOverlay();
    return true;
  };

  // The text goes to a new file and this tab follows it; the old file keeps its own text.
  const saveAs = async () => {
    const s = session.current;
    const f = live.current.file;
    const view = s.view;
    if (!view || !f || s.saving) return;
    const write = await endsNow(false);
    if (!write || s.view !== view) return;
    const doc = view.state.doc;
    const gate = live.current.beforeSave;
    s.saving = true;
    try {
      if (gate && !(await gate(doc.toString(), write))) return;
      const out = await saveTextAs(f.id, doc.toString(), write);
      if (!out || s.view !== view) return;
      s.base = out.base;
      s.saved = doc;
      s.read = write;
      setEnds({ read: write, chosen: s.chosen });
      setProblem(null);
      syncDirty();
      live.current.onRetargetTab?.(path, out.path);
    } catch (e) {
      setProblem({ text: message(e), reload: false });
    } finally {
      s.saving = false;
    }
  };

  const discard = () => {
    const s = session.current;
    if (s.view && !isClean(s.view.state.doc, s.saved)) {
      s.view.dispatch({ changes: { from: 0, to: s.view.state.doc.length, insert: s.saved } });
    }
    s.chosen = null;
    setEnds({ read: s.read, chosen: null });
    syncDirty();
  };

  // A new text from disk: undo starts over; the cursor, selection and first line stay put.
  const replaceText = (t: EditorText, announce: boolean) => {
    const s = session.current;
    const view = s.view;
    if (!view || !s.setup || !lib) return;
    if (tooLong(t.text)) {
      closeLanguage();
      view.destroy();
      s.view = null;
      // The owner chose to drop the text, so nothing is left to guard.
      s.marked = false;
      setDirty(path, false);
      setPhase("long");
      return;
    }
    const old = view.state;
    const top = old.doc.lineAt(view.viewport.from).number;
    const doc = lib.Text.of(t.text.split(/\r\n?|\n/));
    const at = (pos: number) => {
      const line = old.doc.lineAt(pos);
      if (line.number > doc.lines) return doc.length;
      const next = doc.line(line.number);
      return Math.min(next.from + (pos - line.from), next.to);
    };
    const ranges = old.selection.ranges.map((r) =>
      lib.EditorSelection.range(at(r.anchor), at(r.head)),
    );
    view.setState(
      lib.EditorState.create({
        doc,
        selection: lib.EditorSelection.create(ranges, old.selection.mainIndex),
        extensions: extensionsFor(s.setup, t.text, !t.writable),
      }),
    );
    view.dispatch({
      effects: [
        lib.EditorView.scrollIntoView(doc.line(Math.min(top, doc.lines)).from, { y: "start" }),
        s.setup.overlay.setHidden.of(hideRemoved),
      ],
    });
    adopt(fromText(t), view.state.doc);
    s.disk = null;
    setConflict(null);
    setProblem(null);
    syncDirty();
    showCursor(view.state);
    if (announce) showFlash("Reloaded: the file changed on disk", 5_000);
    refreshOverlay();
  };

  const reload = async () => {
    const f = live.current.file;
    if (!f) return;
    try {
      replaceText(await editorOpen(f.id), false);
    } catch (e) {
      setProblem({ text: message(e), reload: true });
    }
  };

  // Only another hash is a change; a new stamp with the same hash is taken as it is.
  const checkDisk = async () => {
    const s = session.current;
    const f = live.current.file;
    if (!f || !s.view || !s.base || s.saving) return;
    const stamp = await viewerStat(f.id).catch(() => null);
    const base = s.base;
    const same = (b: EditBase | null) =>
      b != null && stamp != null && stamp.bytes === b.bytes && stamp.modifiedMs === b.modifiedMs;
    if (!stamp || same(base) || same(s.disk)) return;
    let t: EditorText;
    try {
      t = await editorOpen(f.id);
    } catch {
      return;
    }
    if (s.base !== base) return;
    if (t.base.hash === base.hash) s.base = t.base;
    else if (!s.marked) replaceText(t, true);
    else {
      s.disk = t.base;
      setConflict({ disk: t.base });
    }
  };

  const step = (direction: 1 | -1): boolean => {
    const { view, setup } = session.current;
    if (!view || !setup) return false;
    const blocks = setup.overlay.blocks(view.state);
    const here = view.state.doc.lineAt(view.state.selection.main.head).from;
    const next =
      direction > 0 ? blocks.find((b) => b > here) : [...blocks].reverse().find((b) => b < here);
    if (next == null || !lib) return false;
    view.dispatch({
      selection: { anchor: next },
      effects: lib.EditorView.scrollIntoView(next, { y: "center" }),
    });
    return true;
  };

  const toggleWrap = () => {
    const on = !wrap;
    setWrap(on);
    try {
      localStorage.setItem(WRAP_KEY, String(on));
    } catch {
      // Without storage the choice lasts until the view closes.
    }
    const { view, setup } = session.current;
    view?.dispatch({ effects: setup?.compartments.wrap.reconfigure(setup.wrap(on)) });
  };

  const blocked = () => {
    const s = session.current;
    const { name: n, file: f, visible: shown } = live.current;
    if (gone || !f || !s.base || conflict?.disk === null)
      return `${n} is gone from disk; open it to copy the text`;
    if (conflict) return `${n} changed on disk; open it to choose`;
    if (!s.writable) return `${n} is read-only`;
    if (endsToWrite(s.read, s.chosen))
      return live.current.beforeSave ? `Review the changes to ${n} in its tab` : null;
    return shown
      ? `${n} mixes line ends; choose LF or CRLF under its text`
      : `${n} mixes line ends; open it to choose`;
  };

  const act = useRef({ onUpdate, save, saveAs, discard, blocked, step, toggleWrap });
  act.current = { onUpdate, save, saveAs, discard, blocked, step, toggleWrap };
  const handle = useMemo<EditorHandle>(
    () => ({
      save: (quiet) => act.current.save(undefined, quiet),
      saveAs: () => act.current.saveAs(),
      discard: () => act.current.discard(),
      blocked: () => act.current.blocked(),
    }),
    [],
  );

  const start = (loaded: Lib, taken: Parked | null, t: EditorText | null) => {
    const s = session.current;
    const f = live.current.file;
    if (!host.current) return;
    const setup = buildSetup(loaded);
    s.setup = setup;
    let state: EditorState;
    if (taken) {
      adopt(taken, taken.saved);
      const text = taken.state.doc.toString();
      const extensions = extensionsFor(setup, text, !taken.writable || !f);
      state = taken.state.update({ effects: loaded.StateEffect.reconfigure.of(extensions) }).state;
    } else if (t) {
      state = loaded.EditorState.create({
        doc: t.text,
        extensions: extensionsFor(setup, t.text, !t.writable),
      });
      adopt(fromText(t), state.doc);
    } else {
      setPhase("empty");
      return;
    }
    s.view = new loaded.EditorView({ state, parent: host.current });
    s.view.dispatch({ effects: setup.overlay.setHidden.of(hideRemoved) });
    setLanguage(languageName(languageFor(f?.language ?? null, state.doc.line(1).text)));
    setViews((n) => n + 1);
    syncDirty();
    showCursor(state);
    setPhase("ready");
    refreshOverlay();
  };

  const installLanguage = (ext: Extension) => {
    const s = session.current;
    s.lang = ext;
    const view = s.view;
    if (!view || !s.setup || !lib) return;
    // Diagnostics live outside the compartment.
    const clear = Array.isArray(ext) && ext.length === 0 && lib.diagnosticCount(view.state) > 0;
    view.dispatch({
      effects: [
        s.setup.compartments.language.reconfigure(ext),
        ...(clear ? [lib.setDiagnostics(view.state, []).effects ?? []].flat() : []),
      ],
    });
  };

  // The core decides whether a server applies; only an answer other than "none" loads the glue.
  const openLanguage = async () => {
    const s = session.current;
    const f = live.current.file;
    const view = s.view;
    if (!f || !view) return;
    const sent = view.state.doc;
    let doc: LspDoc;
    try {
      doc = await lspOpen(f.id, 1, sent.toString());
    } catch {
      return;
    }
    if (!doc?.status || doc.status.state === "none") return closeLanguage();
    if (s.view !== view) return void lspClose(doc.docId).catch(() => {});
    const old = lspDoc.current;
    if (old && old !== doc.docId) lspClose(old).catch(() => {});
    lspDoc.current = doc.docId;
    let mod: typeof import("./lsp/editorLanguage");
    try {
      mod = await import("./lsp/editorLanguage");
    } catch {
      return;
    }
    if (s.view !== view || lspDoc.current !== doc.docId) return;
    setGlue((g) => ({ Language: mod.default, doc, sent, n: (g?.n ?? 0) + 1 }));
  };

  // A first load that failed, tried again.
  const retry = async () => {
    const f = live.current.file;
    setProblem(null);
    if (session.current.view) return reload();
    if (!f || !lib) return;
    try {
      const t = await editorOpen(f.id);
      if (tooLong(t.text)) setPhase("long");
      else start(lib, null, t);
    } catch (e) {
      setProblem({ text: message(e), reload: true });
    }
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: one load per path and file
  useEffect(() => {
    let alive = true;
    const s = session.current;
    lspTried.current = false;
    const taken = unpark(path) as Parked | null;
    const f = live.current.file;
    s.marked = isDirty(path);
    const unregister = registerEditor(path, handle);
    let again: Parked | null = null;
    if (taken)
      taken.follow = (d) => {
        if (again) {
          Object.assign(again, d);
          again.follow?.(d);
          return;
        }
        Object.assign(s, d);
        setEnds({ read: d.read, chosen: s.chosen });
        syncDirty();
      };
    const library = import("./library");
    library.catch(() => {});
    (async () => {
      let t: EditorText | null = null;
      if (!taken && f) {
        try {
          t = await editorOpen(f.id);
        } catch (e) {
          if (alive) setProblem({ text: message(e), reload: true });
        }
        if (!alive) return;
        if (t && tooLong(t.text)) return setPhase("long");
      }
      const loaded = await library;
      if (!alive) return;
      setLib(loaded);
      if (taken || t || !f) start(loaded, taken, t);
    })();
    return () => {
      alive = false;
      const view = s.view;
      if (view && s.marked) {
        const { setup: _s, view: _v, marked: _m, saving: _g, lang: _l, ...rest } = s;
        // The session copied the taken state's follow; the new parked state starts without one.
        const parked: Parked = { ...rest, state: view.state, follow: undefined };
        again = parked;
        const held = parkedHandle(path, parked);
        parkedBy.current = { state: parked, handle: held };
        park(path, parked, held);
      } else if (!view && taken) {
        taken.follow = undefined;
        park(path, taken, parkedHandle(path, taken));
      } else unregister();
      closeLanguage();
      view?.destroy();
      s.view = null;
      if (flashTimer.current) clearTimeout(flashTimer.current);
      pending.current?.("Cancel");
    };
  }, [path, file?.id]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new open marks the line again
  useEffect(() => {
    const { view, setup } = session.current;
    if (phase !== "ready" || props.line == null || !view || !setup || !lib) return;
    const doc = view.state.doc;
    const line = doc.line(Math.min(Math.max(props.line, 1), doc.lines));
    const pos = line.from + offsetOf(line.text, props.column ?? 1);
    view.dispatch({
      selection: { anchor: pos },
      effects: [lib.EditorView.scrollIntoView(pos, { y: "center" }), setup.target.of(pos)],
    });
  }, [props.line, props.column, props.opened, phase]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: the key is the trigger
  useEffect(() => {
    if (props.reloadKey === lastReload.current) return;
    lastReload.current = props.reloadKey;
    if (phase === "ready") checkDisk();
  }, [props.reloadKey]);

  useEffect(() => {
    const { view, setup } = session.current;
    view?.dispatch({ effects: setup?.overlay.setHidden.of(hideRemoved) });
  }, [hideRemoved]);

  useEffect(
    () =>
      onQuitRefused(() => {
        if (session.current.marked)
          setProblem({
            text: "Quit stopped: this file has unsaved changes; save it first",
            reload: false,
          });
      }),
    [],
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when first shown writable
  useEffect(() => {
    const s = session.current;
    if (lspTried.current || phase !== "ready" || !visible || !s.view || !s.writable) return;
    lspTried.current = true;
    void openLanguage();
  }, [phase, visible, readOnlyLine, views]);

  const done = async () => {
    if (!session.current.marked) return onMode("file");
    const choice = await question(`Save changes to ${name}?`, ["Save", "Don't Save", "Cancel"]);
    if (choice === "Save" && (await save())) onMode("file");
    if (choice === "Don't Save") {
      discard();
      onMode("file");
    }
  };

  const closeGone = async () => {
    const s = session.current;
    if (
      s.marked &&
      (await question("Close without saving your text?", ["Close", "Cancel"])) !== "Close"
    )
      return;
    s.marked = false;
    drop(path);
    onMode("file");
  };

  const copyText = () => {
    const text = session.current.view?.state.doc.toString() ?? "";
    navigator.clipboard?.writeText(text).catch(() => {});
  };

  const keepMine = async (disk: EditBase) => {
    if (
      (await question("Replace the file on disk with your text?", ["Keep mine", "Cancel"])) !==
      "Keep mine"
    )
      return;
    await save(disk.hash);
  };

  const reloadAsked = async () => {
    if ((await question("Drop your unsaved changes?", ["Reload", "Cancel"])) === "Reload")
      await reload();
  };

  const showChanges = () => {
    const s = session.current;
    const f = live.current.file;
    if (!f || !s.view) return;
    setCompare({ diff: null, error: null });
    editorCompare(f.id, s.view.state.doc.toString(), endsToWrite(s.read, s.chosen) ?? "lf").then(
      (diff) => setCompare((c) => c && { diff, error: null }),
      (e) => setCompare((c) => c && { diff: null, error: message(e) }),
    );
  };

  const chooseEnds = (choice: Ends) => {
    const s = session.current;
    s.chosen = s.read !== "mixed" && choice === endsToWrite(s.read, null) ? null : choice;
    setEnds({ read: s.read, chosen: s.chosen });
    syncDirty();
  };

  const withView = (run: (view: View, lib: Lib) => unknown) => () => {
    const view = session.current.view;
    if (view && lib) {
      run(view, lib);
      view.focus();
    }
  };

  // One tab stop for the toolbar; the arrow keys move between its buttons.
  const toolbarItems = () => [
    ...(toolbar.current?.querySelectorAll<HTMLElement>(":scope > button") ?? []),
  ];
  const rove = (at: number) => {
    const items = toolbarItems();
    if (at < 0 || items.length === 0) return;
    roving.current = Math.min(at, items.length - 1);
    items.forEach((b, i) => {
      b.tabIndex = i === roving.current ? 0 : -1;
    });
  };
  useEffect(() => rove(roving.current));
  const onToolbarKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const items = toolbarItems();
    const at = items.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    const next =
      e.key === "ArrowRight"
        ? (at + 1) % items.length
        : e.key === "ArrowLeft"
          ? (at - 1 + items.length) % items.length
          : e.key === "Home"
            ? 0
            : e.key === "End"
              ? items.length - 1
              : -1;
    if (next < 0) return;
    e.preventDefault();
    items[next].focus();
  };

  const goneNow = gone || !file || conflict?.disk === null || phase === "empty";
  const keys =
    platform === "mac"
      ? "Tab indents. Escape, then Tab, moves focus out of the text."
      : "Tab indents. Escape, then Tab (or Ctrl+M, then Tab), moves focus out of the text.";
  const notes = [flash, large ? "Highlighting is off for large files" : null].filter(
    (n): n is string => n != null,
  );

  return (
    <div className="editor-view">
      <div
        ref={toolbar}
        className="editor-toolbar"
        role="toolbar"
        aria-label="Editor"
        onFocus={(e) => rove(toolbarItems().indexOf(e.target as HTMLElement))}
        onKeyDown={onToolbarKey}
      >
        <button type="button" onClick={done}>
          Done
        </button>
        <button
          type="button"
          title={platform === "mac" ? "⌘F" : "Ctrl+F"}
          onClick={withView((v, l) => l.openSearchPanel(v))}
        >
          Find
        </button>
        <button type="button" title="Ctrl+G" onClick={withView((v, l) => l.gotoLine(v))}>
          Go to line
        </button>
        <button
          type="button"
          aria-pressed={wrap}
          title={platform === "mac" ? undefined : "Alt+Z"}
          onClick={toggleWrap}
        >
          Wrap lines
        </button>
        {summary.counts && summary.counts.removed > 0 ? (
          <button
            type="button"
            aria-pressed={hideRemoved}
            onClick={() => setHideRemoved(!hideRemoved)}
          >
            Hide removed lines
          </button>
        ) : null}
        {summary.blocks > 0 ? (
          <>
            <button type="button" title="Shift+F7" onClick={withView(() => step(-1))}>
              Previous change
            </button>
            <button type="button" title="F7" onClick={withView(() => step(1))}>
              Next change
            </button>
          </>
        ) : null}
        {file?.repo && !summary.untracked ? (
          <button type="button" onClick={() => onMode("diff")}>
            Show diff
          </button>
        ) : null}
        <button
          type="button"
          className="editor-keys"
          title={keys}
          aria-expanded={showKeys}
          onClick={() => setShowKeys(!showKeys)}
        >
          Keys
        </button>
      </div>
      {showKeys ? <p className="editor-line editor-keys-line">{keys}</p> : null}
      <SummaryLine
        reason={summary.reason}
        counts={summary.counts}
        onShowDiff={null}
        untracked={summary.untracked}
      />
      {readOnlyLine && !goneNow ? (
        <p className="editor-line" role="alert">
          {readOnlyLine}
        </p>
      ) : null}
      {problem ? (
        <p className="editor-line" role="alert">
          {problem.text}
          {problem.reload ? (
            <button type="button" onClick={retry}>
              Reload
            </button>
          ) : null}
        </p>
      ) : null}
      {goneNow && phase !== "loading" ? (
        <ConflictBar kind="gone" onCopy={copyText} onClose={closeGone} />
      ) : conflict?.disk ? (
        <ConflictBar
          kind="changed"
          onShow={showChanges}
          onReload={reloadAsked}
          onKeep={() => conflict.disk && keepMine(conflict.disk)}
        />
      ) : null}
      {phase === "long" ? (
        <p className="editor-line">
          Lines too long to edit here{" "}
          <button type="button" onClick={() => onMode("file")}>
            View
          </button>
        </p>
      ) : phase === "loading" && !problem ? (
        <p className="editor-line">Opening…</p>
      ) : null}
      {glue && file && session.current.view ? (
        <glue.Language
          key={glue.n}
          view={session.current.view}
          doc={glue.doc}
          sent={glue.sent}
          file={file}
          openFile={props.openFile}
          slot={slot}
          install={installLanguage}
          reopen={() => void openLanguage()}
          handle={lspHandle}
        />
      ) : null}
      <div ref={host} className="editor-host" />
      {phase === "ready" ? (
        <StatusStrip
          line={cursor.line}
          column={cursor.column}
          selected={cursor.selected}
          ends={endsLabel(ends.read, ends.chosen)}
          onEnds={session.current.writable && file ? chooseEnds : null}
          encoding={ENCODINGS[encoding]}
          language={language}
          notes={notes}
          agentBusy={agentBusy}
        >
          <span ref={setSlot} className="lsp-slot" />
        </StatusStrip>
      ) : null}
      {ask ? <Question text={ask.text} choices={ask.choices} onChoose={ask.answer} /> : null}
      {compare ? (
        <CompareDialog diff={compare.diff} error={compare.error} onClose={() => setCompare(null)} />
      ) : null}
    </div>
  );
}

export default EditorView;
