import { invoke } from "@tauri-apps/api/core";
import type {
  CompletionItem,
  CompletionList,
  DiffSide,
  EditorText,
  FileDiff,
  FileOpOutcome,
  FolderList,
  Hover,
  LanguageInfo,
  LspDoc,
  Position,
  SavedAs,
  SaveOutcome,
  SearchQuery,
  SearchResults,
  StatusList,
  Target,
  TextChange,
} from "../api";

export const MAX_NAME_BYTES = 255;

export const editorOpen = (id: string) => invoke<EditorText>("editor_open", { id });
export const editorSave = (id: string, text: string, baseHash: string, lineEnds: "lf" | "crlf") =>
  invoke<SaveOutcome>("editor_save", { id, text, baseHash, lineEnds });
export const editorCompare = (id: string, text: string, lineEnds: "lf" | "crlf") =>
  invoke<FileDiff>("editor_compare", { id, text, lineEnds });
export const filesList = (cwd: string, rel: string) =>
  invoke<FolderList>("files_list", { cwd, rel });
export const filesSearch = (cwd: string, query: SearchQuery) =>
  invoke<SearchResults>("files_search", { cwd, query });
export const gitStatus = (cwd: string) => invoke<StatusList>("git_status", { cwd });
export const gitFileDiffSide = (cwd: string, path: string, side: DiffSide) =>
  invoke<FileDiff>("git_file_diff_side", { cwd, path, side });
export const lspLanguages = () => invoke<LanguageInfo[]>("lsp_languages");
export const lspFolders = () => invoke<string[]>("lsp_folders");
export const lspSetFolder = (folder: string, on: boolean) =>
  invoke<void>("lsp_set_folder", { folder, on });
export const lspPickProgram = (group: string) =>
  invoke<string | null>("lsp_pick_program", { group });
export const lspClearProgram = (group: string) => invoke<void>("lsp_clear_program", { group });
export const lspOpen = (id: string, version: number, text: string) =>
  invoke<LspDoc>("lsp_open", { id, version, text });
export const lspChange = (docId: string, version: number, changes: TextChange[]) =>
  invoke<{ resync: boolean }>("lsp_change", { docId, version, changes });
export const lspSave = (docId: string) => invoke<void>("lsp_save", { docId });
export const lspClose = (docId: string) => invoke<void>("lsp_close", { docId });
export const lspHover = (docId: string, position: Position) =>
  invoke<Hover | null>("lsp_hover", { docId, position });
export const lspDefinition = (docId: string, position: Position) =>
  invoke<Target[]>("lsp_definition", { docId, position });
export const lspComplete = (docId: string, position: Position, trigger: string | null) =>
  invoke<CompletionList>("lsp_complete", { docId, position, trigger });
export const lspResolve = (docId: string, index: number) =>
  invoke<CompletionItem>("lsp_resolve", { docId, index });
export const lspRestart = (docId: string) => invoke<LspDoc>("lsp_restart", { docId });
export const lspOutput = (docId: string) => invoke<string>("lsp_output", { docId });
export const DIAGNOSTICS_EVENT = "lsp://diagnostics";
export const STATUS_EVENT = "lsp://status";

export const filesCreate = (cwd: string, rel: string, name: string, kind: "file" | "folder") =>
  invoke<FileOpOutcome>("files_create", { cwd, rel, name, kind });
export const filesRename = (cwd: string, from: string, to: string) =>
  invoke<FileOpOutcome>("files_rename", { cwd, from, to });
export const filesDelete = (cwd: string, rel: string) =>
  invoke<FileOpOutcome>("files_delete", { cwd, rel });
export const editorSaveAs = (id: string, text: string, lineEnds: "lf" | "crlf", dirty: string[]) =>
  invoke<SavedAs>("editor_save_as", { id, text, lineEnds, dirty });
