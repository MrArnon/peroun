import type { TextContent, ViewerFile, ViewKind } from "../api";
import { diffOf } from "./viewerDiff";
import { deckOf, notebookOf } from "./viewerDocs";
import { type FakeTable, tableCommand } from "./viewerTable";

/** Where a demo file's bytes come from. */
export type Source = { fixture: string } | { text: string } | { drawn: [number, number] };

export type DemoFile = {
  path: string;
  kind: ViewKind;
  source: Source;
  language?: string;
  mediaType?: string;
  /** The text at the last commit; without it the file has no changes. */
  head?: string;
  /** Shown as the size; a file that is too large is never read. */
  bytes?: number;
  tooLarge?: boolean;
  /** The view's own open is refused, as after the session that granted the file closed. */
  refusedLater?: boolean;
  table?: FakeTable;
};

/** The viewer commands' answers: the files that exist and the files Open File… picks. */
export type ViewerFake = { root: string; files: DemoFile[]; picks: string[] };

const REFUSED = "Peroun cannot open this file here";
const STAMP = Date.UTC(2026, 11, 24, 9, 30);

const FIXTURES = import.meta.glob<string>(
  "../../../../fixtures/viewers/*.{png,jpg,heic,pdf,docx,pptx,xlsx,html,ipynb}",
  { query: "?url&inline", import: "default" },
);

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

// A drawn chart stands in for a large picture; without a canvas the small fixture does.
async function drawn(w: number, h: number): Promise<Uint8Array> {
  if (typeof OffscreenCanvas === "undefined") return fixture("nu.png");
  const canvas = new OffscreenCanvas(w, h);
  const g = canvas.getContext("2d");
  if (!g) return fixture("nu.png");
  const sky = g.createLinearGradient(0, 0, w, h);
  sky.addColorStop(0, "#2f6f80");
  sky.addColorStop(1, "#d9a441");
  g.fillStyle = sky;
  g.fillRect(0, 0, w, h);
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
        : "text" in s
          ? Promise.resolve(new TextEncoder().encode(s.text))
          : drawn(...s.drawn);
    read.set(s, b);
  }
  return b;
}

const textOf = async (f: DemoFile) =>
  "text" in f.source ? f.source.text : new TextDecoder().decode(await bytesOf(f.source));

const base64 = (b: Uint8Array) => btoa(Array.from(b, (c) => String.fromCharCode(c)).join(""));

export const isViewerCommand = (cmd: string) =>
  /^(viewer_|table_)/.test(cmd) ||
  ["git_file_diff_full", "git_file_diff", "notebook_read", "slides_read"].includes(cmd);

/** Answers the viewer, table, notebook and slide commands from `fake`. */
export function makeViewerCommand(fake: ViewerFake) {
  const open = new Map<string, DemoFile>();
  const tables = new Map<string, FakeTable>();
  const opened = new Set<string>();
  let next = 0;

  const grant = async (f: DemoFile): Promise<ViewerFile> => {
    if (f.refusedLater && opened.has(f.path)) throw REFUSED;
    opened.add(f.path);
    const id = `demo-file-${++next}`;
    open.set(id, f);
    const inside = f.path.startsWith(`${fake.root}/`);
    const rel = inside ? f.path.slice(fake.root.length + 1) : null;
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
      repo: f.head !== undefined && rel ? { cwd: fake.root, path: rel } : null,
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
    return diffOf(String(args.path), f.head, await textOf(f), context);
  };

  return async (cmd: string, args: Record<string, unknown> = {}): Promise<unknown> => {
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
        const f = file(args);
        return { text: await textOf(f), encoding: "utf-8", crlf: false } satisfies TextContent;
      }
      case "viewer_bytes": {
        const b = await bytesOf(file(args).source);
        return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
      }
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
      case "notebook_read":
        return notebookOf(await textOf(file(args)));
      case "slides_read":
        return deckOf(base64(await fixture("nu.jpg")));
    }
    return undefined;
  };
}
