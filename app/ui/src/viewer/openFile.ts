import { createContext } from "react";

export type OpenFileOptions = { line?: number; mode?: "file" | "diff"; cwd?: string };
export type OpenFile = (path: string, opts?: OpenFileOptions) => void;

export const OpenFileContext = createContext<OpenFile | null>(null);

export const OPEN_LINKS_KEY = "peroun.viewer.openLinks";

export function linksOpenInViewer(): boolean {
  try {
    return localStorage.getItem(OPEN_LINKS_KEY) !== "system";
  } catch {
    return true;
  }
}

export function setLinksOpenInViewer(on: boolean): void {
  try {
    localStorage.setItem(OPEN_LINKS_KEY, on ? "viewer" : "system");
  } catch {
    // The setting is a convenience; without storage the default holds.
  }
}
