// Opens a terminal the core started as a focused tab, for views far from the workspace.
import { createContext } from "react";

// `focus` activates the tab already holding that pty, in whichever pane; `close` ends its tab.
export type OpenTerminal = {
  open(ptyId: string, title: string): void;
  focus(ptyId: string): void;
  close?(ptyId: string): void;
};

export const TerminalOpener = createContext<OpenTerminal>({ open() {}, focus() {} });
