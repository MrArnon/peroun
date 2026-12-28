import { createContext, useContext, useEffect, useReducer } from "react";
import type { TaskInfo } from "../../agent-types";
import { TASK_CHIPS_MAX } from "../../releaseLimits";
import { GlyphSvg } from "../glyphs";
import { stripLabel } from "../TasksStrip";
import { chipLabel, elapsed, isActive } from "./format";

/** The id of the element the bar's chevron opens and closes. */
export const PanelId = createContext<string | undefined>(undefined);

type Seen = { first: number; duration: number | null; reportedAt: number };

// Kept per session for the window's life, so a time keeps counting when the chat is shown again.
const seenBySession = new Map<string, Map<string, Seen>>();

function seenFor(sessionKey: string, tasks: TaskInfo[], at: number): Map<string, Seen> {
  let seen = seenBySession.get(sessionKey);
  if (!seen) {
    seen = new Map();
    seenBySession.set(sessionKey, seen);
  }
  const ids = new Set(tasks.map((t) => t.taskId));
  for (const id of seen.keys()) if (!ids.has(id)) seen.delete(id);
  for (const t of tasks) {
    const s = seen.get(t.taskId) ?? { first: at, duration: null, reportedAt: at };
    if (s.duration !== t.durationMs) {
      s.duration = t.durationMs;
      s.reportedAt = at;
    }
    seen.set(t.taskId, s);
  }
  return seen;
}

export function TasksBar(props: {
  sessionKey: string;
  tasks: TaskInfo[];
  expanded: boolean;
  onToggle: () => void;
  onOpenAt: (taskId: string) => void;
  now?: () => number;
}) {
  const { tasks, onOpenAt } = props;
  const [, tick] = useReducer((n: number) => n + 1, 0);
  const panelId = useContext(PanelId);
  const at = (props.now ?? Date.now)();
  const seen = seenFor(props.sessionKey, tasks, at);
  const first = (t: TaskInfo) => seen.get(t.taskId)?.first ?? at;
  const counted = tasks.filter((t) => !t.ambient);
  const running = counted
    .map((t, i) => ({ t, i }))
    .filter(({ t }) => isActive(t.status))
    .sort((a, b) => first(b.t) - first(a.t) || b.i - a.i)
    .map(({ t }) => t);
  const finished = counted.length - running.length;
  const live = running.length > 0;
  useEffect(() => {
    if (!live) return;
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [live]);
  const time = (t: TaskInfo) => {
    const s = seen.get(t.taskId);
    if (!s) return elapsed(0);
    return elapsed(s.duration === null ? at - s.first : s.duration + at - s.reportedAt);
  };
  return (
    <div className="tasks-bar">
      {live && <span className="tasks-spin" aria-hidden="true" />}
      {running.slice(0, TASK_CHIPS_MAX).map((t) => {
        const label = chipLabel(t);
        return (
          <button
            key={t.taskId}
            type="button"
            className="task-chip"
            title={label}
            onClick={() => onOpenAt(t.taskId)}
          >
            <span className="task-chip-name">{label}</span>
            <span className="task-chip-time">{` · ${time(t)}`}</span>
          </button>
        );
      })}
      {running.length > TASK_CHIPS_MAX && <span>{`+${running.length - TASK_CHIPS_MAX} more`}</span>}
      {finished > 0 && <span>{`${finished} finished`}</span>}
      <button
        type="button"
        className="tasks-strip"
        aria-expanded={props.expanded}
        aria-controls={panelId}
        aria-label={stripLabel(tasks)}
        onClick={props.onToggle}
      >
        <GlyphSvg>
          <path d={props.expanded ? "m4 10 4-4 4 4" : "m4 6 4 4 4-4"} />
        </GlyphSvg>
      </button>
    </div>
  );
}
