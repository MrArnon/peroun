import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef } from "react";
import { resolvedTheme, terminalTheme } from "./theme";

export function TerminalTab({ ptyId, exited }: { ptyId: string; exited?: number | null }) {
  const host = useRef<HTMLDivElement>(null);
  const seed = useRef(exited != null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    let alive = true;
    let teardown = () => {};
    Promise.all([import("@xterm/xterm"), import("@xterm/addon-fit"), import("./terminalAttach")])
      .then(([{ Terminal }, { FitAddon }, { attach }]) => {
        if (alive)
          teardown = attach(
            el,
            ptyId,
            new Terminal({
              cursorBlink: true,
              fontSize: 13,
              theme: terminalTheme(resolvedTheme()),
            }),
            new FitAddon(),
            seed.current,
          );
      })
      .catch(() => {});
    return () => {
      alive = false;
      teardown();
    };
  }, [ptyId]);

  return <div className="terminal" ref={host} />;
}
