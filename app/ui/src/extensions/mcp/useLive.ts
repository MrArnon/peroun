import { useCallback, useEffect, useRef, useState } from "react";
import { agentList, type LiveSession, onAgentEvent } from "../../api";
import { agentMcpStatus, type McpLive } from "../api";

export type Live = {
  /** Open sessions, from the last ask. */
  sessions: LiveSession[];
  rows: ReadonlyMap<string, McpLive[]>;
  /** Grows on every agent ready or closed event. */
  agentTick: number;
  refresh: () => Promise<void>;
  askOne: (key: string) => Promise<void>;
};

export function useLive(
  visible: boolean,
  onLiveStatus: (sessionKey: string, servers: McpLive[]) => void,
): Live {
  const [sessions, setSessions] = useState<LiveSession[]>([]);
  const [rows, setRows] = useState<ReadonlyMap<string, McpLive[]>>(() => new Map());
  const [agentTick, setAgentTick] = useState(0);
  // A restored session that was already closed never sends a closed event, so only keys from
  // the last list of open sessions count.
  const open = useRef(new Set<string>());
  const alive = useRef(true);
  const report = useRef(onLiveStatus);
  report.current = onLiveStatus;
  const shown = useRef(visible);
  shown.current = visible;

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const askOne = useCallback(async (key: string) => {
    let answer: McpLive[];
    try {
      answer = await agentMcpStatus(key);
    } catch {
      return;
    }
    if (!alive.current || !open.current.has(key)) return;
    setRows((m) => new Map(m).set(key, answer));
    report.current(key, answer);
  }, []);

  const refresh = useCallback(async () => {
    let list: LiveSession[];
    try {
      list = await agentList();
    } catch {
      return;
    }
    if (!alive.current) return;
    const live = list.filter((s) => s.state !== "closed");
    open.current = new Set(live.map((s) => s.key));
    setSessions(live);
    setRows((m) => new Map([...m].filter(([k]) => open.current.has(k))));
    await Promise.all(live.map((s) => askOne(s.key)));
  }, [askOne]);

  useEffect(
    () =>
      onAgentEvent(({ sessionKey, event }) => {
        if (event.kind === "closed") {
          open.current.delete(sessionKey);
          setSessions((all) => all.filter((s) => s.key !== sessionKey));
          setRows((m) => {
            if (!m.has(sessionKey)) return m;
            const next = new Map(m);
            next.delete(sessionKey);
            return next;
          });
          setAgentTick((n) => n + 1);
        } else if (event.kind === "ready") {
          setAgentTick((n) => n + 1);
          if (shown.current) void refresh();
        }
      }),
    [refresh],
  );

  return { sessions, rows, agentTick, refresh, askOne };
}
