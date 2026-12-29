import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { agentList, type LiveSession, onAgentEvent } from "../../api";
import { dropSession, entries, setFromStatus, subscribe } from "../../workspace/mcpWatch";
import { agentMcpStatus, type McpLive } from "../api";

export type Live = {
  /** Open sessions, from the last ask. */
  sessions: LiveSession[];
  /** The watcher's rows, which the marker counts too. */
  rows: ReadonlyMap<string, McpLive[]>;
  /** Grows on every agent ready or closed event. */
  agentTick: number;
  refresh: () => Promise<void>;
  askOne: (key: string) => Promise<void>;
};

// A ready frame's rows carry only a name and a status.
const full = (row: Pick<McpLive, "name" | "status">): McpLive => ({
  source: null,
  scope: null,
  error: null,
  toolCount: 0,
  serverVersion: null,
  ...row,
});

export function useLive(
  visible: boolean,
  onLiveStatus: (sessionKey: string, servers: McpLive[]) => void,
): Live {
  const [sessions, setSessions] = useState<LiveSession[]>([]);
  const [agentTick, setAgentTick] = useState(0);
  const watched = useSyncExternalStore(subscribe, entries);
  const rows = useMemo(
    () =>
      new Map(
        [...watched].map(([key, e]) => [key, e.rows.map((r) => full(r as McpLive))] as const),
      ),
    [watched],
  );
  // A restored session that was already closed never sends a closed event, so only keys from
  // the last list of open sessions count.
  const open = useRef(new Map<string, string>());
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
    const cwd = open.current.get(key);
    if (!alive.current || cwd === undefined) return;
    setFromStatus(key, entries().get(key)?.cwd ?? cwd, answer);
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
    open.current = new Map(live.map((s) => [s.key, s.cwd]));
    setSessions(live);
    for (const key of entries().keys()) if (!open.current.has(key)) dropSession(key);
    await Promise.all(live.map((s) => askOne(s.key)));
  }, [askOne]);

  useEffect(
    () =>
      onAgentEvent(({ sessionKey, event }) => {
        if (event.kind === "closed") {
          open.current.delete(sessionKey);
          setSessions((all) => all.filter((s) => s.key !== sessionKey));
          dropSession(sessionKey);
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
