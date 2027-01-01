import type { FitAddon } from "@xterm/addon-fit";
import type { Terminal } from "@xterm/xterm";
import { onPtyData, onPtyExit, ptyResize, ptyWrite } from "./api";
import { actionFor, currentPlatform } from "./keyboard";
import { TERMINAL_PARK_MS } from "./releaseLimits";
import { wireDrops } from "./terminalDrop";
import { onResolvedThemeChange, terminalTheme } from "./theme";

function encode(text: string): string {
  let binary = "";
  for (const byte of new TextEncoder().encode(text)) binary += String.fromCharCode(byte);
  return btoa(binary);
}

function decode(dataBase64: string): Uint8Array {
  const binary = atob(dataBase64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

const APP_KEY =
  /^(focusPane[1-4]|nextSession|previousSession|nextNeedsYou|previousNeedsYou|reopenTab|newTerminal)$/;

const EXITED = "\r\n[process exited]\r\n";

type Live = {
  term: Terminal;
  fit: FitAddon;
  host: HTMLElement | null;
  owner: object | null;
  ready: Promise<unknown>;
  sent: string;
  width: number;
  height: number;
  observer: ResizeObserver | null;
  timer: ReturnType<typeof setTimeout> | undefined;
  box: HTMLElement | null;
  stop: Array<() => void>;
  unwire: () => void;
};

// One terminal per pty, so a tab that mounts in another pane takes its screen with it.
const live = new Map<string, Live>();
let holder: HTMLElement | null = null;

function create(el: HTMLElement, ptyId: string, term: Terminal, fit: FitAddon, exited: boolean) {
  term.loadAddon(fit);
  // xterm cancels the Ctrl keys it turns into control codes; the pane and session keys must
  // reach the app so focus can always leave the terminal. Ctrl+L stays the shell's.
  const platform = currentPlatform();
  term.attachCustomKeyEventHandler?.((e) => {
    const action = e.type === "keydown" ? (actionFor(e, platform) ?? "") : "";
    return !(APP_KEY.test(action) || (action === "focusMessage" && platform === "mac"));
  });
  term.open(el);
  if (exited) term.write(EXITED);
  const t: Live = {
    term,
    fit,
    host: el,
    owner: null,
    ready: Promise.resolve(),
    sent: "",
    width: 0,
    height: 0,
    observer: null,
    timer: undefined,
    box: null,
    stop: [],
    unwire: () => {},
  };
  const keys = term.onData((text) => {
    ptyWrite(ptyId, encode(text)).catch(() => {});
  });
  t.stop.push(
    () => keys.dispose(),
    onResolvedThemeChange((theme) => {
      const colours = terminalTheme(theme);
      term.options.theme = colours;
      if (t.host) t.host.style.background = colours.background;
    }),
  );
  const track = (p: Promise<() => void>) =>
    p.then((u) => {
      if (live.get(ptyId) === t) t.stop.push(u);
      else u();
    });
  // The backend holds output until the first resize, so listeners must exist first.
  t.ready = Promise.all([
    track(
      onPtyData((p) => {
        if (p.id === ptyId) term.write(decode(p.dataBase64));
      }),
    ),
    track(
      onPtyExit((p) => {
        if (p.id === ptyId) term.write(EXITED);
      }),
    ),
  ]);
  return t;
}

function sync(t: Live, ptyId: string) {
  t.fit.fit();
  if (t.host) {
    t.width = t.host.clientWidth;
    t.height = t.host.clientHeight;
  }
  const { cols, rows } = t.term;
  const size = `${cols}x${rows}`;
  if (!Number.isFinite(cols) || size === t.sent) return;
  t.sent = size;
  ptyResize(ptyId, cols, rows).catch(() => {
    if (t.sent === size) t.sent = "";
  });
}

// Off screen rather than display: none, so the terminal keeps its size and its rendered rows.
function parking(): HTMLElement {
  if (!holder?.isConnected) {
    holder = document.createElement("div");
    holder.setAttribute("aria-hidden", "true");
    holder.inert = true;
    holder.style.cssText =
      "position:fixed;left:-100000px;top:0;overflow:hidden;pointer-events:none";
    document.body.appendChild(holder);
  }
  return holder;
}

function park(t: Live, ptyId: string) {
  t.unwire();
  t.owner = t.host = null;
  t.observer?.disconnect();
  t.observer = null;
  const node = t.term.element;
  if (node) {
    const box = document.createElement("div");
    box.style.width = `${t.width}px`;
    box.style.height = `${t.height}px`;
    box.appendChild(node);
    parking().appendChild(box);
    t.box = box;
  }
  t.timer = setTimeout(() => release(ptyId), TERMINAL_PARK_MS);
}

export function attach(
  el: HTMLElement,
  ptyId: string,
  make: () => { term: Terminal; fit: FitAddon },
  alreadyExited: boolean,
): () => void {
  let t = live.get(ptyId);
  if (t) {
    t.unwire();
    clearTimeout(t.timer);
    t.observer?.disconnect();
    t.observer = null;
    if (t.term.element) el.appendChild(t.term.element);
    t.box?.remove();
    t.box = null;
    t.host = el;
  } else {
    const { term, fit } = make();
    t = create(el, ptyId, term, fit, alreadyExited);
    live.set(ptyId, t);
  }
  const entry = t;
  const owner = {};
  entry.owner = owner;
  entry.unwire = wireDrops(el, ptyId, entry.term);
  entry.ready
    .then(() => {
      if (entry.owner !== owner) return;
      sync(entry, ptyId);
      if (typeof ResizeObserver !== "undefined") {
        entry.observer = new ResizeObserver(() => sync(entry, ptyId));
        entry.observer.observe(el);
      }
    })
    .catch(() => {});
  return () => {
    if (entry.owner === owner) park(entry, ptyId);
  };
}

export function release(ptyId: string): void {
  const t = live.get(ptyId);
  if (!t) return;
  live.delete(ptyId);
  t.unwire();
  t.owner = t.host = null;
  clearTimeout(t.timer);
  t.observer?.disconnect();
  for (const stop of t.stop) stop();
  t.box?.remove();
  t.term.dispose();
}
