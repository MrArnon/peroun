import { invoke } from "@tauri-apps/api/core";
import type {
  CellRef,
  ChangeRef,
  FileDiff,
  FileStamp,
  Notebook,
  QueryOutcome,
  QueryTool,
  RevertOutcome,
  SlideDeck,
  SlideLayoutDeck,
  TableFilter,
  TableInfo,
  TableRows,
  TextContent,
  ViewerFile,
} from "../api";

export const viewerOpenRelative = (id: string, rel: string) =>
  invoke<ViewerFile>("viewer_open_relative", { id, rel });
export const viewerText = (id: string) => invoke<TextContent>("viewer_text", { id });
export const viewerBytes = (id: string) => invoke<ArrayBuffer>("viewer_bytes", { id });
export const viewerStat = (id: string) => invoke<FileStamp | null>("viewer_stat", { id });
export const viewerReveal = (id: string) => invoke<void>("viewer_reveal", { id });
export const viewerQuickLook = (id: string) => invoke<void>("viewer_quick_look", { id });
export const gitFileDiffFull = (cwd: string, path: string) =>
  invoke<FileDiff>("git_file_diff_full", { cwd, path });
export const tableOpen = (id: string) => invoke<TableInfo>("table_open", { id });
export const tableStatus = (tableId: string) => invoke<TableInfo>("table_status", { tableId });
export const tableSelectSheet = (tableId: string, sheet: number) =>
  invoke<TableInfo>("table_select_sheet", { tableId, sheet });
export const tableRows = (tableId: string, offset: number, limit: number) =>
  invoke<TableRows>("table_rows", { tableId, offset, limit });
export const tableSort = (tableId: string, column: number | null, descending: boolean) =>
  invoke<TableInfo>("table_sort", { tableId, column, descending });
export const tableSetHeader = (tableId: string, header: boolean) =>
  invoke<TableInfo>("table_set_header", { tableId, header });
// from null: search from the first cell (forwards) or the last (backwards), inclusive.
export const tableFind = (
  tableId: string,
  query: string,
  from: CellRef | null,
  backwards: boolean,
) => invoke<CellRef | null>("table_find", { tableId, query, from, backwards });
export const tableClose = (tableId: string) => invoke<void>("table_close", { tableId });
export const notebookRead = (id: string) => invoke<Notebook>("notebook_read", { id });
export const slidesRead = (id: string) => invoke<SlideDeck>("slides_read", { id });
export const viewerChangeRevert = (id: string, cwd: string, change: ChangeRef, baseHash: string) =>
  invoke<RevertOutcome>("viewer_change_revert", { id, cwd, change, baseHash });
export const tableFilter = (tableId: string, filter: TableFilter | null) =>
  invoke<TableInfo>("table_filter", { tableId, filter });
export const tableQuery = (tableId: string, sql: string) =>
  invoke<QueryOutcome>("table_query", { tableId, sql });
export const tableQueryStop = (tableId: string) => invoke<void>("table_query_stop", { tableId });
export const queryTool = () => invoke<QueryTool>("query_tool");
export const queryToolPick = () => invoke<QueryTool>("query_tool_pick");
export const queryToolReset = () => invoke<QueryTool>("query_tool_reset");
export const slidesLayout = (id: string) => invoke<SlideLayoutDeck>("slides_layout", { id });
export const slidesMedia = (id: string, part: string) =>
  invoke<ArrayBuffer>("slides_media", { id, part });
export const viewerPdfCmap = (name: string) => invoke<ArrayBuffer>("viewer_pdf_cmap", { name });
export const viewerSystemPreview = (id: string) =>
  invoke<ArrayBuffer>("viewer_system_preview", { id });
