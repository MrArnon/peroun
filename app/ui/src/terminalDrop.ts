import type { Terminal } from "@xterm/xterm";
import { type PtyInfo, ptyList } from "./api";
import { NOTICE_MS, TERMINAL_DROP_MAX } from "./releaseLimits";
import { registerTerminalTarget } from "./terminalTargets";
import { dropPoint } from "./workspace/drop/point";

type Quoting = PtyInfo["quoting"];

const SAFE = /^[A-Za-z0-9._\-/+=@%,:]+$/;
const REFUSED = /[\p{Cc}\p{Cf}]/u;
const CMD_REFUSED = /["%!]/;
const CMD_QUOTED = /[\s&()[\]{}^=;'+,`~<>|]/;

const CONTROL = "A dropped name holds a control character; type it yourself";
const UNKNOWN = "This terminal's shell is not one Peroun knows how to quote for";
const UNQUOTABLE = "A dropped name holds a character this shell cannot take; type it yourself";

export function quotePath(path: string, quoting: Quoting): string | null {
  if (REFUSED.test(path)) return null;
  switch (quoting) {
    case "posix":
      return SAFE.test(path) ? path : `'${path.replaceAll("'", "'\\''")}'`;
    case "fish":
      return `'${path.replace(/[\\']/g, (c) => `\\${c}`)}'`;
    case "powershell":
      return `'${path.replace(/['\u2018-\u201b]/g, (c) => c + c)}'`;
    case "cmd":
      if (CMD_REFUSED.test(path)) return null;
      return CMD_QUOTED.test(path) ? `"${path.replace(/\\$/, "\\\\")}"` : path;
    case "dquote":
      return path.includes('"') ? null : `"${path}"`;
    default:
      return SAFE.test(path) ? path : null;
  }
}

function shown(el: HTMLElement): boolean {
  return el.isConnected && !el.closest("[hidden]");
}

function notify(host: HTMLElement, text: string) {
  host.querySelector(".terminal-drop-notice")?.remove();
  if (!text) return;
  const el = document.createElement("p");
  el.setAttribute("role", "status");
  el.className = "pane-drop-notice terminal-drop-notice";
  el.style.zIndex = "6";
  el.textContent = text;
  host.append(el);
  setTimeout(() => el.remove(), NOTICE_MS);
}

async function quotingOf(ptyId: string): Promise<Quoting> {
  try {
    return (await ptyList()).find((p) => p.id === ptyId)?.quoting ?? "plain";
  } catch {
    return "plain";
  }
}

async function insert(host: HTMLElement, ptyId: string, term: Terminal, paths: string[]) {
  const quoting = await quotingOf(ptyId);
  const taken = paths.slice(0, TERMINAL_DROP_MAX);
  const words: string[] = [];
  const why = new Set<string>();
  for (const path of taken) {
    const word = quotePath(path, quoting);
    if (word !== null) words.push(word);
    else why.add(REFUSED.test(path) ? CONTROL : quoting === "plain" ? UNKNOWN : UNQUOTABLE);
  }
  if (words.length) {
    term.paste(`${words.join(" ")} `);
    term.focus();
  }
  const more = paths.length - taken.length;
  if (more) why.add(`${more} more ${more === 1 ? "path was" : "paths were"} not inserted`);
  notify(host, [...why].join("\n"));
}

// While the terminal shows, it takes system drops under it and the tree's path drags.
export function wireDrops(host: HTMLElement, ptyId: string, term: Terminal): () => void {
  const put = (paths: string[]) => void insert(host, ptyId, term, paths);
  let unregister: (() => void) | undefined;
  const check = () => {
    if (shown(host)) unregister ??= registerTerminalTarget(host, (path) => put([path]));
    else {
      unregister?.();
      unregister = undefined;
    }
  };
  const watch = new MutationObserver(check);
  for (let n = host.parentElement; n; n = n.parentElement)
    watch.observe(n, { attributes: true, attributeFilter: ["hidden"] });
  check();
  let off: (() => void) | undefined;
  let gone = false;
  import("@tauri-apps/api/webview")
    .then((m) =>
      m.getCurrentWebview().onDragDropEvent(({ payload: e }) => {
        if (e.type !== "drop" || !shown(host)) return;
        const { x, y } = dropPoint(e.position);
        const top = document.elementFromPoint?.(x, y);
        if (top && host.contains(top)) put(e.paths);
      }),
    )
    .then(
      (u) => {
        if (gone) u();
        else off = u;
      },
      () => {},
    );
  return () => {
    gone = true;
    off?.();
    watch.disconnect();
    unregister?.();
    unregister = undefined;
  };
}
