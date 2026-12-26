import { vi } from "vitest";

export type FakeEvent = { event: string; id: number; payload: unknown };
type Handler = (event: FakeEvent) => void;

export const events = new Map<string, Set<Handler>>();

export function eventMock() {
  return {
    listen: vi.fn(async (event: string, handler: Handler) => {
      const set = events.get(event) ?? new Set<Handler>();
      set.add(handler);
      events.set(event, set);
      return () => {
        set.delete(handler);
      };
    }),
  };
}

export const EDITOR_API_NAMES = [
  "editorOpen",
  "editorSave",
  "editorCompare",
  "filesList",
  "filesSearch",
  "gitStatus",
  "gitFileDiffSide",
  "lspLanguages",
  "lspFolders",
  "lspSetFolder",
  "lspPickProgram",
  "lspClearProgram",
  "lspOpen",
  "lspChange",
  "lspSave",
  "lspClose",
  "lspHover",
  "lspDefinition",
  "lspComplete",
  "lspResolve",
  "lspRestart",
  "lspOutput",
] as const;

export function editorApiMock() {
  const fns = Object.fromEntries(EDITOR_API_NAMES.map((name) => [name, vi.fn()]));
  return { ...fns, DIAGNOSTICS_EVENT: "lsp://diagnostics", STATUS_EVENT: "lsp://status" };
}

export const never = <T>() => new Promise<T>(() => {});
