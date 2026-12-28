import type {
  ChangeRef,
  DroppedOpen,
  EditBase,
  Notebook,
  QueryOutcome,
  QueryTool,
  RevertOutcome,
  SaveOutcome,
  SlideDeck,
  SlideLayoutDeck,
  TextContent,
  ViewerFile,
  ViewKind,
} from "../api";
import { queryResult } from "./followUpData";
import { diffOf, revertChange } from "./viewerDiff";
import { deckOf, notebookOf } from "./viewerDocs";
import { type FakeTable, tableCommand } from "./viewerTable";

/** Where a demo file's bytes come from; an `asset` is a file under the demo's own folder. */
export type Source =
  | { fixture: string }
  | { asset: string }
  | { text: string }
  | { drawn: [number, number]; label?: string };

export type DemoFile = {
  path: string;
  kind: ViewKind;
  source: Source;
  language?: string;
  mediaType?: string;
  /** The text at the last commit; without it the file has no changes. */
  head?: string;
  /** The repository holding the file when it is not `root`'s, such as a nested one. */
  repoRoot?: string;
  /** Not committed yet: git compares it with nothing. */
  untracked?: boolean;
  /** Shown as the size; a file that is too large is never read. */
  bytes?: number;
  tooLarge?: boolean;
  /** The view's own open is refused, as after the session that granted the file closed. */
  refusedLater?: boolean;
  table?: FakeTable;
  /** The core's reading of a notebook, in place of the one drawn from the file's text. */
  notebook?: Notebook;
  /** A deck's outline, its layout and the bytes of its picture parts. */
  deck?: { outline: SlideDeck; layout: SlideLayoutDeck; media: Record<string, Source> };
  /** The still picture the system draws for the file. */
  preview?: Source;
};

/** The viewer commands' answers: the files that exist and the files Open File… picks. */
export type ViewerFake = {
  root: string;
  files: DemoFile[];
  picks: string[];
  /** The query tool the core found; without it the core finds none. */
  queryTool?: QueryTool;
};

const REFUSED = "Peroun cannot open this file here";
const STAMP = Date.UTC(2026, 11, 24, 9, 30);

const FIXTURES = import.meta.glob<string>(
  ["../../../../fixtures/viewers/*.{png,jpg,heic,pdf,docx,pptx,xlsx,html,ipynb}"],
  { query: "?url&inline", import: "default" },
);
// Made for the demo: demo-marks.ttf draws A to E as a square, a circle, a triangle, a diamond
// and a bar; handbook.pdf is three pages of text with an outline.
const ASSETS = import.meta.glob<string>("./assets/*.{ttf,pdf}", {
  query: "?url&inline",
  import: "default",
});

const bytesOfUrl = (url: string): Uint8Array => {
  const comma = url.indexOf(",");
  if (!url.slice(0, comma).endsWith(";base64"))
    return new TextEncoder().encode(decodeURIComponent(url.slice(comma + 1)));
  return Uint8Array.from(atob(url.slice(comma + 1)), (c) => c.charCodeAt(0));
};

async function fixture(name: string): Promise<Uint8Array> {
  const load = FIXTURES[`../../../../fixtures/viewers/${name}`];
  if (!load) throw new Error(`demo: no fixture ${name}`);
  return bytesOfUrl(await load());
}

async function asset(name: string): Promise<Uint8Array> {
  const load = ASSETS[`./assets/${name}`];
  if (!load) throw new Error(`demo: no asset ${name}`);
  return bytesOfUrl(await load());
}

// A drawn chart stands in for a large picture, or a labelled card for a small one; without a
// canvas the small fixture does.
async function drawn(w: number, h: number, label?: string): Promise<Uint8Array> {
  if (typeof OffscreenCanvas === "undefined") return fixture("nu.png");
  const canvas = new OffscreenCanvas(w, h);
  const g = canvas.getContext("2d");
  if (!g) return fixture("nu.png");
  const sky = g.createLinearGradient(0, 0, w, h);
  sky.addColorStop(0, "#2f6f80");
  sky.addColorStop(1, "#d9a441");
  g.fillStyle = sky;
  g.fillRect(0, 0, w, h);
  if (label) {
    g.fillStyle = "#ffffff";
    g.font = `bold ${Math.round(Math.min(h / 5, (w * 1.5) / label.length))}px sans-serif`;
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.fillText(label, w / 2, h / 2);
    return new Uint8Array(await (await canvas.convertToBlob({ type: "image/png" })).arrayBuffer());
  }
  g.fillStyle = "rgba(255,255,255,0.85)";
  for (let i = 0; i < 12; i++) g.fillRect(120 + i * 115, h - 120 - ((i * 37) % 9) * 60, 70, 9999);
  g.font = "bold 72px sans-serif";
  g.fillText(`${w} × ${h}`, 120, 160);
  return new Uint8Array(await (await canvas.convertToBlob({ type: "image/png" })).arrayBuffer());
}

const read = new WeakMap<Source, Promise<Uint8Array>>();
function bytesOf(s: Source): Promise<Uint8Array> {
  let b = read.get(s);
  if (!b) {
    b =
      "fixture" in s
        ? fixture(s.fixture)
        : "asset" in s
          ? asset(s.asset)
          : "text" in s
            ? Promise.resolve(new TextEncoder().encode(s.text))
            : drawn(...s.drawn, s.label);
    read.set(s, b);
  }
  return b;
}

const base64 = (b: Uint8Array) => btoa(Array.from(b, (c) => String.fromCharCode(c)).join(""));
const buffer = (b: Uint8Array) => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);

// A stand-in for the core's SHA-256 of the bytes.
function hashOf(text: string): string {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619) >>> 0;
  return `demo${h.toString(16).padStart(8, "0")}${text.length.toString(16).padStart(8, "0")}`;
}

export const isViewerCommand = (cmd: string) =>
  /^(viewer_|table_|query_tool)/.test(cmd) ||
  [
    "git_file_diff_full",
    "git_file_diff",
    "notebook_read",
    "slides_read",
    "slides_layout",
    "slides_media",
    "editor_save",
  ].includes(cmd);

/** Answers the viewer, table, notebook and slide commands from `fake`. */
export function makeViewerCommand(fake: ViewerFake) {
  const open = new Map<string, DemoFile>();
  const tables = new Map<string, FakeTable>();
  const opened = new Set<string>();
  // Texts the scene changed, by path: a reject, or the save of its undo.
  const written = new Map<string, string>();
  let next = 0;

  const textOf = async (f: DemoFile) =>
    written.get(f.path) ??
    ("text" in f.source ? f.source.text : new TextDecoder().decode(await bytesOf(f.source)));
  const baseOf = (text: string): EditBase => ({
    hash: hashOf(text),
    bytes: new TextEncoder().encode(text).length,
    modifiedMs: STAMP,
  });

  const grant = async (f: DemoFile): Promise<ViewerFile> => {
    if (f.refusedLater && opened.has(f.path)) throw REFUSED;
    opened.add(f.path);
    const id = `demo-file-${++next}`;
    open.set(id, f);
    const inside = f.path.startsWith(`${fake.root}/`);
    const rel = inside ? f.path.slice(fake.root.length + 1) : null;
    const repoRoot = f.repoRoot ?? fake.root;
    const inRepo = f.path.startsWith(`${repoRoot}/`) ? f.path.slice(repoRoot.length + 1) : null;
    return {
      id,
      path: f.path,
      name: f.path.slice(f.path.lastIndexOf("/") + 1),
      kind: f.kind,
      bytes: f.bytes ?? (await bytesOf(f.source)).length,
      modifiedMs: STAMP,
      mediaType: f.mediaType ?? null,
      language: f.language ?? null,
      tooLarge: f.tooLarge ?? false,
      repo: f.head !== undefined && inRepo ? { cwd: repoRoot, path: inRepo } : null,
      relative: rel,
      quickLook: /Mac/.test(navigator.platform),
    };
  };
  const byPath = (path: string) => {
    const f = fake.files.find((x) => x.path === path);
    if (!f) throw REFUSED;
    return grant(f);
  };
  const file = (args: Record<string, unknown>) => {
    const f = open.get(String(args.id));
    if (!f) throw "The file was moved or deleted";
    return f;
  };
  const diff = async (args: Record<string, unknown>, context: number) => {
    const f = fake.files.find((x) => x.path === `${args.cwd}/${args.path}`);
    if (!f || f.head === undefined) throw "Not in a git repository";
    const d = diffOf(String(args.path), f.head, await textOf(f), context);
    return f.untracked ? { ...d, status: "untracked" as const } : d;
  };

  const revert = async (args: Record<string, unknown>): Promise<RevertOutcome> => {
    const f = file(args);
    const now = await textOf(f);
    if (args.baseHash !== hashOf(now)) return { kind: "changed" };
    const change = args.change as ChangeRef;
    const back = f.head === undefined ? null : revertChange(f.head, now, change.fingerprint);
    if (back === null) return { kind: "moved" };
    written.set(f.path, back);
    return { kind: "reverted", base: baseOf(back), before: now };
  };
  const query = (args: Record<string, unknown>): QueryOutcome => {
    const t = tables.get(String(args.tableId));
    if (!t) throw "This table is closed";
    const out = queryResult(String(args.sql), t);
    if (typeof out === "string") return { kind: "error", text: out };
    const id = `demo-table-${++next}`;
    tables.set(id, out);
    return { kind: "result", table: { tableId: id, ...out.info }, cut: out.info.rows >= 10_000 };
  };

  return async (cmd: string, args: Record<string, unknown> = {}): Promise<unknown> => {
    if (cmd === "query_tool" || cmd === "query_tool_pick" || cmd === "query_tool_reset")
      return fake.queryTool ?? undefined;
    if (cmd === "table_query") return query(args);
    if (cmd === "table_query_stop") return null;
    if (cmd.startsWith("table_")) {
      if (cmd === "table_open") {
        const t = file(args).table;
        if (!t) throw "The file could not be read";
        const id = `demo-table-${++next}`;
        tables.set(id, t);
        return tableCommand(cmd, args, t, id);
      }
      const t = tables.get(String(args.tableId));
      return t ? tableCommand(cmd, args, t, String(args.tableId)) : null;
    }
    switch (cmd) {
      case "viewer_open":
        return byPath(String(args.path));
      case "viewer_pick": {
        const path = fake.picks.shift();
        return path ? byPath(path) : null;
      }
      case "viewer_open_relative": {
        const from = file(args).path;
        return byPath(`${from.slice(0, from.lastIndexOf("/"))}/${args.rel}`);
      }
      case "viewer_text": {
        const text = await textOf(file(args));
        return { text, encoding: "utf-8", crlf: false, hash: hashOf(text) } satisfies TextContent;
      }
      case "viewer_bytes":
        return buffer(await bytesOf(file(args).source));
      case "viewer_stat": {
        const f = file(args);
        return { bytes: f.bytes ?? (await bytesOf(f.source)).length, modifiedMs: STAMP };
      }
      case "viewer_close":
        open.delete(String(args.id));
        return null;
      case "viewer_open_default":
      case "viewer_reveal":
      case "viewer_quick_look":
        return null;
      case "git_file_diff_full":
        return diff(args, Number.POSITIVE_INFINITY);
      case "git_file_diff":
        return diff(args, 3);
      case "viewer_change_revert":
        return revert(args);
      case "editor_save": {
        const f = file(args);
        if (args.baseHash !== hashOf(await textOf(f)))
          return { kind: "conflict", disk: null } satisfies SaveOutcome;
        const text = String(args.text);
        written.set(f.path, text);
        return { kind: "saved", base: baseOf(text) } satisfies SaveOutcome;
      }
      case "viewer_open_dropped": {
        const opened = await Promise.all((args.paths as string[]).map(byPath));
        return { opened, folders: 0, refused: 0, more: 0 } satisfies DroppedOpen;
      }
      case "viewer_system_preview": {
        const f = file(args);
        if (!f.preview) throw "The system has no preview for this file";
        return buffer(await bytesOf(f.preview));
      }
      case "viewer_pdf_cmap":
        throw "Peroun cannot open this file here";
      case "notebook_read": {
        const f = file(args);
        return f.notebook ?? notebookOf(await textOf(f));
      }
      case "slides_read": {
        const f = file(args);
        return f.deck?.outline ?? deckOf(base64(await fixture("nu.jpg")));
      }
      case "slides_layout":
        return file(args).deck?.layout;
      case "slides_media": {
        const part = file(args).deck?.media[String(args.part)];
        if (!part) throw "Peroun cannot open this file here";
        return buffer(await bytesOf(part));
      }
    }
    return undefined;
  };
}
