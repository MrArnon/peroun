import type { FitAddon } from "@xterm/addon-fit";
import type { Terminal } from "@xterm/xterm";
import { onPtyData, onPtyExit, ptyResize, ptyWrite } from "./api";
import { actionFor, currentPlatform } from "./keyboard";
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

const APP_KEY = /^(focusPane[1-4]|nextSession|previousSession|reopenTab|newTerminal)$/;

export function attach(
  el: HTMLElement,
  ptyId: string,
  term: Terminal,
  fit: FitAddon,
  alreadyExited: boolean,
): () => void {
  let alive = true;
  term.loadAddon(fit);
  // xterm cancels the Ctrl keys it turns into control codes; the pane and session keys must
  // reach the app so focus can always leave the terminal. Ctrl+L stays the shell's.
  const platform = currentPlatform();
  term.attachCustomKeyEventHandler?.((e) => {
    const action = e.type === "keydown" ? (actionFor(e, platform) ?? "") : "";
    return !(APP_KEY.test(action) || (action === "focusMessage" && platform === "mac"));
  });
  term.open(el);
  if (alreadyExited) term.write("\r\n[process exited]\r\n");
  const offTheme = onResolvedThemeChange((t) => {
    term.options.theme = terminalTheme(t);
  });
  const keys = term.onData((text) => {
    ptyWrite(ptyId, encode(text)).catch(() => {});
  });

  const sync = () => {
    fit.fit();
    if (Number.isFinite(term.cols)) ptyResize(ptyId, term.cols, term.rows).catch(() => {});
  };

  const unlisteners: Array<() => void> = [];
  const track = (p: Promise<() => void>) =>
    p.then((u) => {
      if (alive) unlisteners.push(u);
      else u();
    });
  const dataReady = track(
    onPtyData((p) => {
      if (p.id === ptyId) term.write(decode(p.dataBase64));
    }),
  );
  const exitReady = track(
    onPtyExit((p) => {
      if (p.id === ptyId) term.write("\r\n[process exited]\r\n");
    }),
  );
  // The backend holds output until the first resize, so listeners must exist first.
  let observer: ResizeObserver | null = null;
  Promise.all([dataReady, exitReady])
    .then(() => {
      if (!alive) return;
      sync();
      if (typeof ResizeObserver !== "undefined") {
        observer = new ResizeObserver(sync);
        observer.observe(el);
      }
    })
    .catch(() => {});

  return () => {
    alive = false;
    observer?.disconnect();
    for (const u of unlisteners) u();
    offTheme();
    keys.dispose();
    term.dispose();
  };
}
