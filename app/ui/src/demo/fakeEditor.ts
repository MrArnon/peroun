import { emit } from "@tauri-apps/api/event";
import type {
  CompletionItem,
  Diagnostic,
  EditBase,
  EditorText,
  FileMatches,
  FolderList,
  LanguageInfo,
  SearchResults,
  ServerStatus,
  StatusList,
  ViewerFile,
} from "../api";
import { isViewerCommand, makeViewerCommand, type ViewerFake } from "./fakeViewer";
import { diffOf } from "./viewerDiff";

const DIAGNOSTICS_EVENT = "lsp://diagnostics";
const STAMP = Date.UTC(2026, 11, 26, 9, 30);

/** What a file's editor shows in place of editing, and the encoding it was read in. */
export type Fixed = { encoding: EditorText["encoding"]; line: string };

/** The editor, file, search, git and language commands' answers. */
export type EditorFake = {
  viewer: ViewerFake;
  /** Paths below `viewer.root`; folders end with "/". */
  tree: string[];
  status: StatusList;
  /** Folders of `tree` that are repositories of their own, by path below the root. */
  repos?: Record<string, StatusList>;
  /** Path → [text at the last commit, text in the index]. */
  staged: Record<string, [string, string]>;
  search: SearchResults;
  languages: LanguageInfo[];
  folders: string[];
  /** Path → the text on disk, read when first asked for; the viewer's own text otherwise. */
  load?: Record<string, () => Promise<string>>;
  fixed?: Record<string, Fixed>;
  /** Path → the server state an open answers with; without one, no server applies. */
  servers?: Record<string, Omit<ServerStatus, "message">>;
  diagnostics?: Record<string, Diagnostic[]>;
  hover?: string;
  completions?: CompletionItem[];
};

type Disk = { text: string; n: number };
type Args = Record<string, unknown>;

let writes = 0;
let current: ((path: string, text: string) => Promise<void>) | null = null;
let resend: (() => Promise<void>) | null = null;

/** Writes a file as another program would, so open editors see it change. */
export const changeOnDisk = (path: string, text: string) => current?.(path, text);

/** Sends each open document's diagnostics again, once the editor is listening. */
export const sendDiagnostics = () => resend?.() ?? Promise.resolve();

const baseOf = (d: Disk): EditBase => ({
  hash: `demo-hash-${d.n}`,
  bytes: new TextEncoder().encode(d.text).length,
  modifiedMs: STAMP + d.n * 1000,
});

const isFolder = (rel: string) => rel.endsWith("/");
const nameOf = (rel: string) => rel.replace(/\/$/, "").split("/").pop() ?? rel;
const parentOf = (rel: string) => {
  const trimmed = rel.replace(/\/$/, "");
  const i = trimmed.lastIndexOf("/");
  return i < 0 ? "" : trimmed.slice(0, i);
};

const OWN = /^(editor_|files_|lsp_)/;
export const isEditorCommand = (cmd: string) =>
  OWN.test(cmd) ||
  isViewerCommand(cmd) ||
  ["git_status", "git_file_diff_side", "workspace_files"].includes(cmd);

/** Answers the editor scenes' commands from `fake`, the viewer's among them. */
export function makeEditorCommand(fake: EditorFake) {
  const viewer = makeViewerCommand(fake.viewer);
  const root = fake.viewer.root;
  const disk = new Map<string, Disk>();
  const ids = new Map<string, string>();
  const docs = new Map<string, string>();
  const on = new Set(fake.folders);
  let docSeq = 0;

  const read = async (path: string): Promise<Disk> => {
    let d = disk.get(path);
    if (d) return d;
    const load = fake.load?.[path];
    const file = fake.viewer.files.find((f) => f.path === path);
    const text = load ? await load() : file && "text" in file.source ? file.source.text : "";
    d = disk.get(path) ?? { text, n: ++writes };
    disk.set(path, d);
    return d;
  };
  const pathOf = (args: Args) => {
    const path = ids.get(String(args.id));
    if (!path) throw "The file was moved or deleted";
    return path;
  };
  const relOf = (path: string) =>
    path.startsWith(`${root}/`) ? path.slice(root.length + 1) : path;

  const statusFor = (path: string): ServerStatus | null => {
    const s = fake.servers?.[path];
    if (!s) return null;
    const state = s.state === "consent" && on.has(s.folder) ? "ready" : s.state;
    return { ...s, state, message: null };
  };
  const sendFor = (docId: string) => {
    const items = fake.diagnostics?.[docs.get(docId) ?? ""];
    if (!items) return Promise.resolve();
    return emit(DIAGNOSTICS_EVENT, { docId, version: null, items }).catch(() => {});
  };

  current = async (path, text) => {
    await read(path);
    disk.set(path, { text, n: ++writes });
  };
  resend = async () => {
    for (const docId of docs.keys()) await sendFor(docId);
  };

  const list = (cwd: string, rel: string): FolderList => {
    const names = cwd === root ? fake.tree.filter((p) => parentOf(p) === rel) : [];
    const entries = names
      .map(
        (p) =>
          ({
            name: nameOf(p),
            kind: isFolder(p) ? "folder" : "file",
            inside: true,
            repo: isFolder(p) && fake.repos?.[p.replace(/\/$/, "")] !== undefined,
          }) as const,
      )
      .sort((a, b) =>
        a.kind !== b.kind
          ? a.kind === "folder"
            ? -1
            : 1
          : a.name.toLowerCase().localeCompare(b.name.toLowerCase()),
      );
    return { root: cwd, entries, total: entries.length, unreadable: 0 };
  };

  const matches = (query: string): FileMatches => ({
    files: fake.tree
      .filter((p) => !isFolder(p) && p.toLowerCase().includes(query.toLowerCase()))
      .map((path) => ({ path, kind: "file" as const })),
    truncated: false,
    repo: true,
  });

  const opened = async (answer: Promise<unknown>) => {
    const f = (await answer) as ViewerFile | null;
    if (f) ids.set(f.id, f.path);
    return f;
  };

  const editorText = async (path: string): Promise<EditorText> => {
    const d = await read(path);
    const fixed = fake.fixed?.[path];
    return {
      text: d.text,
      encoding: fixed?.encoding ?? "utf-8",
      lineEnds: "lf",
      base: baseOf(d),
      writable: !fixed,
      readOnly: fixed?.line ?? null,
    };
  };

  const lsp = (cmd: string, args: Args): unknown => {
    const docId = String(args.docId);
    switch (cmd) {
      case "lsp_languages":
        return fake.languages;
      case "lsp_folders":
        return [...on];
      case "lsp_set_folder":
        if (args.on) on.add(String(args.folder));
        else on.delete(String(args.folder));
        return null;
      case "lsp_open": {
        const status = statusFor(pathOf(args)) ?? {
          group: "",
          folder: "",
          root: "",
          state: "none",
          message: null,
          progress: null,
          program: null,
        };
        const id = `demo-doc-${++docSeq}`;
        docs.set(id, pathOf(args));
        setTimeout(() => void sendFor(id), 500);
        return { docId: id, status };
      }
      case "lsp_change":
        return { resync: false };
      case "lsp_hover":
        return fake.hover ? { markdown: fake.hover, range: null } : null;
      case "lsp_complete":
        return { items: fake.completions ?? [], incomplete: false };
      case "lsp_resolve": {
        const item = fake.completions?.[Number(args.index)];
        return item && { ...item, documentation: `How the ${item.label} option is read.` };
      }
      case "lsp_definition":
        return [];
      case "lsp_restart":
        return { docId, status: statusFor(docs.get(docId) ?? "") };
      case "lsp_output":
        return "demo-ts-server 1.0.0\nIndexed 24 files.\n";
      default:
        return null;
    }
  };

  return async (cmd: string, args: Args = {}): Promise<unknown> => {
    if (cmd.startsWith("lsp_")) return lsp(cmd, args);
    switch (cmd) {
      case "viewer_open":
      case "viewer_pick":
      case "viewer_open_relative":
        return opened(viewer(cmd, args));
      case "viewer_text": {
        const path = ids.get(String(args.id));
        if (!path) return viewer(cmd, args);
        return { text: (await read(path)).text, encoding: "utf-8", crlf: false };
      }
      case "viewer_stat": {
        const path = ids.get(String(args.id));
        if (!path) return viewer(cmd, args);
        const { bytes, modifiedMs } = baseOf(await read(path));
        return { bytes, modifiedMs };
      }
      case "editor_open":
        return editorText(pathOf(args));
      case "editor_save": {
        const path = pathOf(args);
        const d = await read(path);
        if (args.baseHash !== baseOf(d).hash) return { kind: "conflict", disk: baseOf(d) };
        const saved = { text: String(args.text), n: ++writes };
        disk.set(path, saved);
        return { kind: "saved", base: baseOf(saved) };
      }
      case "editor_compare": {
        const path = pathOf(args);
        return diffOf(relOf(path), (await read(path)).text, String(args.text), 3);
      }
      case "editor_dirty":
      case "editor_exit":
        return null;
      case "files_list":
        return list(String(args.cwd), String(args.rel));
      case "files_search":
        return fake.search;
      case "workspace_files":
        return matches(String(args.query));
      case "git_status": {
        const cwd = String(args.cwd);
        if (cwd === root) return fake.status;
        return (
          fake.repos?.[relOf(cwd)] ?? { repo: false, branch: null, entries: [], truncated: false }
        );
      }
      case "git_file_diff_side": {
        const path = String(args.path);
        const full = `${root}/${path}`;
        const head = fake.viewer.files.find((f) => f.path === full)?.head ?? "";
        const [last, index] = fake.staged[path] ?? [head, head];
        if (args.side === "staged") {
          const d = diffOf(path, last, index, 3);
          return { ...d, status: last === "" ? "added" : "modified" };
        }
        return diffOf(path, index, (await read(full)).text, 3);
      }
    }
    return viewer(cmd, args);
  };
}
