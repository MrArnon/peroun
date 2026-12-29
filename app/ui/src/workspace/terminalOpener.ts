// Opens a terminal the core started as a focused tab, for views far from the workspace.
import { createContext } from "react";

export type OpenTerminal = { open(ptyId: string, title: string): void };

export const TerminalOpener = createContext<OpenTerminal>({ open() {} });
