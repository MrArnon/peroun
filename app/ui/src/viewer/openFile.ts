import { createContext } from "react";

export type OpenFileOptions = {
  line?: number;
  column?: number;
  mode?: "file" | "diff";
  cwd?: string;
  edit?: boolean;
  // The next pane, made if needed.
  side?: boolean;
  // A config file the configuration view opened; its saves are reviewed first.
  config?: boolean;
  pane?: number;
};
export type OpenFile = (path: string, opts?: OpenFileOptions) => void;

export const OpenFileContext = createContext<OpenFile | null>(null);

export type ReviewSession = { key: string; title: string; agentName: string; cwd: string };
export type SessionLinks = {
  // Appends to the session's draft and focuses its chat tab; sends nothing.
  sendToSession(sessionKey: string, text: string): void;
  // The open sessions whose folder holds the path, the tab's own first.
  reviewSessions(path: string): ReviewSession[];
};

export const SessionLinksContext = createContext<SessionLinks | null>(null);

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
