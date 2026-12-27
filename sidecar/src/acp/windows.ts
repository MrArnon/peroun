import { TEXT } from "./types.js";

export type WindowsCommand = { file: string; args: string[]; verbatim: boolean };

// cmd.exe acts on these even inside quotes, so no quoting makes them safe.
const SHELL_SYNTAX = /["&|<>^%!()\r\n]/;
const DRIVE_PATH = /^[A-Za-z]:\\/;

const unsafeForCmd = (text: string) => SHELL_SYNTAX.test(text) || text.endsWith("\\");
const quoted = (arg: string) => (arg === "" || /[ \t]/.test(arg) ? `"${arg}"` : arg);

function extensionOf(program: string): string {
  const base = program.slice(Math.max(program.lastIndexOf("\\"), program.lastIndexOf("/")) + 1);
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot).toLowerCase() : "";
}

/** How a program runs on Windows, or why it cannot run safely. */
export function windowsCommand(
  program: string,
  args: string[],
  systemRoot: string,
): WindowsCommand | { refused: string } {
  const refused = { refused: TEXT.windowsUnsafe };
  if (program.startsWith("\\\\") || program.startsWith("//")) return refused;
  const ext = extensionOf(program);
  if (ext === ".exe" || ext === ".com") return { file: program, args: [...args], verbatim: false };
  if (ext !== ".cmd" && ext !== ".bat") return refused;
  if (unsafeForCmd(program) || args.some(unsafeForCmd)) return refused;
  const line = [`"${program}"`, ...args.map(quoted)].join(" ");
  return {
    file: `${systemRoot}\\System32\\cmd.exe`,
    args: ["/d", "/s", "/c", `"${line}"`],
    verbatim: true,
  };
}

/** `SystemRoot` when it is a drive path, else `C:\Windows`. */
export function systemRootOf(env: NodeJS.ProcessEnv): string {
  const name =
    "SystemRoot" in env ? "SystemRoot" : Object.keys(env).find((k) => /^systemroot$/i.test(k));
  const root = name === undefined ? undefined : env[name];
  return typeof root === "string" && DRIVE_PATH.test(root) ? root : "C:\\Windows";
}
