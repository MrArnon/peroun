import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef } from "react";
import { resolvedTheme, terminalTheme } from "./theme";

// Starts with the app, apart from the first chunk, so a terminal opens without waiting for it.
const wiring = import("./terminalAttach");
let wired: Awaited<typeof wiring> | undefined;
wiring.then(
  (m) => {
    wired = m;
  },
  () => {},
);

// A closed tab's terminal goes at once instead of waiting in the park.
export function releaseTerminal(ptyId: string): void {
  wired?.release(ptyId);
}

export function TerminalTab({ ptyId, exited }: { ptyId: string; exited?: number | null }) {
  const host = useRef<HTMLDivElement>(null);
  const seed = useRef(exited != null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    let alive = true;
    let teardown = () => {};
    Promise.all([import("@xterm/xterm"), import("@xterm/addon-fit"), wiring])
      .then(([{ Terminal }, { FitAddon }, { attach }]) => {
        if (alive)
          teardown = attach(
            el,
            ptyId,
            () => ({
              term: new Terminal({
                cursorBlink: true,
                fontSize: 13,
                theme: terminalTheme(resolvedTheme()),
              }),
              fit: new FitAddon(),
            }),
            seed.current,
          );
      })
      .catch(() => {});
    return () => {
      alive = false;
      teardown();
    };
  }, [ptyId]);

  return (
    <div
      className="terminal"
      ref={host}
      style={{ background: terminalTheme(resolvedTheme()).background }}
    />
  );
}
