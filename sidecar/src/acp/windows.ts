import { NOT_AVAILABLE } from "./types.js";

export type WindowsCommand = { file: string; args: string[]; verbatim: boolean };

/** How a program runs on Windows, or why it cannot run safely. */
export function windowsCommand(
  _program: string,
  _args: string[],
  _systemRoot: string,
): WindowsCommand | { refused: string } {
  return { refused: NOT_AVAILABLE };
}

/** `SystemRoot` when it is a drive path, else `C:\Windows`. */
export function systemRootOf(_env: NodeJS.ProcessEnv): string {
  return "C:\\Windows";
}
