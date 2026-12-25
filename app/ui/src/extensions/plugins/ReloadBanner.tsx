import { useEffect, useRef, useState } from "react";
import { agentList, type LiveSession } from "../../api";
import { agentReloadPlugins } from "../api";
import { useAnnounce } from "../parts/announce";
import type { Jobs } from "../parts/jobs";
import { errorMessage, lastSegment, plural } from "./text";

type Phase = { kind: "offer" } | { kind: "running" } | { kind: "held"; sessions: LiveSession[] };

const focusIn = (root: HTMLElement | null) => {
  const active = document.activeElement;
  return !active || active === document.body || (root?.contains(active) ?? false);
};

type Props = { jobs: Jobs; onDone: (hadFocus: boolean) => void };

export function ReloadBanner({ jobs, onDone }: Props) {
  const [phase, setPhase] = useState<Phase>({ kind: "offer" });
  const reloaded = useRef(0);
  const root = useRef<HTMLDivElement>(null);
  const anyway = useRef<HTMLButtonElement>(null);
  const alive = useRef(true);
  const announce = useAnnounce();
  const done = () => alive.current && onDone(focusIn(root.current));

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  useEffect(() => {
    if (phase.kind === "held" && focusIn(root.current)) {
      anyway.current?.focus();
    }
  }, [phase]);

  const pass = async (sessions: LiveSession[], force: boolean) => {
    const held: LiveSession[] = [];
    for (const s of sessions) {
      try {
        const answer = await agentReloadPlugins(s.key, force);
        if (answer.held) held.push(s);
        else reloaded.current += 1;
      } catch (e) {
        jobs.toast(`${lastSegment(s.cwd)}: ${errorMessage(e)}`, "error");
      }
    }
    return held;
  };

  const finish = (held: LiveSession[]) => {
    if (held.length > 0) {
      if (alive.current) setPhase({ kind: "held", sessions: held });
      return;
    }
    jobs.toast(`Reloaded ${plural(reloaded.current, "session", "sessions")}`);
    done();
  };

  const reload = async () => {
    setPhase({ kind: "running" });
    reloaded.current = 0;
    let open: LiveSession[];
    try {
      open = (await agentList()).filter((s) => s.state !== "closed");
    } catch (e) {
      jobs.toast(errorMessage(e), "error");
      setPhase({ kind: "offer" });
      return;
    }
    if (open.length === 0) {
      jobs.toast("No open sessions to reload.");
      done();
      return;
    }
    finish(await pass(open, false));
  };

  const reloadAnyway = async (sessions: LiveSession[]) => {
    setPhase({ kind: "running" });
    await pass(sessions, true);
    finish([]);
  };

  const held = phase.kind === "held" ? phase.sessions : null;
  const running = phase.kind === "running";
  const text = held
    ? `Reloading would cost one uncached request in ${plural(held.length, "session", "sessions")}.`
    : "Open sessions keep their plugins until they reload.";

  // The returned withdraw runs on unmount, so a double mount leaves one line.
  useEffect(() => announce(text), [announce, text]);

  return (
    <div className="plg-banner" ref={root}>
      <p role="status" aria-live="off">
        {text}
      </p>
      <div className="plg-banner-actions">
        {held ? (
          <>
            <button
              ref={anyway}
              type="button"
              className="plg-button"
              onClick={() => reloadAnyway(held)}
            >
              Reload anyway
            </button>
            <button type="button" className="plg-button" onClick={done}>
              Later
            </button>
          </>
        ) : (
          <button
            type="button"
            className="plg-button"
            aria-disabled={running || undefined}
            onClick={() => !running && reload()}
          >
            {running ? "Reloading…" : "Reload open sessions"}
          </button>
        )}
      </div>
    </div>
  );
}
