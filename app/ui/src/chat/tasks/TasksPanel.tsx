import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { TaskInfo, TaskStatus } from "../../agent-types";
import { agentBackgroundTasks, agentStopTask } from "../../api";
import { elapsed, isActive, kindLine, statusWord, tokens, toolUses } from "./format";
import { PanelId, TasksBar } from "./TasksBar";
// Inlined: a separate CSS file would add a preload entry to the initial chunk.
import css from "./tasks.css?inline";

const SUMMARY_LINES = 4;

const SHAPES: Record<TaskStatus, ReactNode> = {
  pending: <circle cx="8" cy="8" r="5" strokeDasharray="2 2" />,
  running: <path d="M8 3a5 5 0 1 1-5 5" />,
  paused: <path d="M6 4v8M10 4v8" />,
  completed: <path d="m3.5 8.5 3 3 6-7" />,
  failed: <path d="m4 4 8 8M12 4l-8 8" />,
  stopped: <rect x="4" y="4" width="8" height="8" rx="1" />,
  killed: <rect x="4" y="4" width="8" height="8" rx="1" />,
};

type Props = { sessionKey: string; tasks: TaskInfo[]; onClearFinished: () => void };
type Focus = { id: string; n: number };

function Summary({ text, describedBy }: { text: string; describedBy: string }) {
  const [open, setOpen] = useState(false);
  const lines = text.split(/\r?\n|\r/);
  const folded = !open && lines.length > SUMMARY_LINES;
  return (
    <>
      <p className={folded ? "task-summary task-folded" : "task-summary"}>
        {folded ? lines.slice(0, SUMMARY_LINES).join("\n") : text}
      </p>
      {folded && (
        <button
          type="button"
          className="task-more"
          aria-describedby={describedBy}
          onClick={() => setOpen(true)}
        >
          Show more
        </button>
      )}
    </>
  );
}

function Row({
  task,
  focus,
  onStop,
  onMove,
}: {
  task: TaskInfo;
  focus: number;
  onStop: () => void;
  onMove: (toolUseId: string) => void;
}) {
  const descId = useId();
  const ref = useRef<HTMLLIElement>(null);
  useEffect(() => {
    const row = ref.current;
    if (!focus || !row) return;
    row.scrollIntoView({ block: "nearest" });
    row.focus({ preventScroll: true });
  }, [focus]);
  const active = isActive(task.status);
  const numbers = [
    task.durationMs != null && elapsed(task.durationMs),
    task.tokens != null && tokens(task.tokens),
    task.toolUses != null && toolUses(task.toolUses),
  ].filter(Boolean);
  const { toolUseId } = task;
  return (
    <li className="task-row" ref={ref} tabIndex={-1}>
      <span className={`task-status task-${task.status}`}>
        <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
          {SHAPES[task.status]}
        </svg>
        {statusWord(task.status)}
      </span>
      <span className="task-desc" id={descId}>
        {task.description || "Untitled task"}
      </span>
      <span className="task-meta">{[kindLine(task), ...numbers].join(" · ")}</span>
      {!active && task.summary && <Summary text={task.summary} describedBy={descId} />}
      {active && (
        <span className="task-actions">
          <button type="button" aria-describedby={descId} onClick={onStop}>
            Stop
          </button>
          {task.status === "running" && !task.backgrounded && toolUseId && (
            <button type="button" aria-describedby={descId} onClick={() => onMove(toolUseId)}>
              Move to background
            </button>
          )}
        </span>
      )}
    </li>
  );
}

export default function TasksPanel({
  sessionKey,
  tasks,
  onClearFinished,
  focus = { id: "", n: 0 },
}: Props & { focus?: Focus }) {
  const [note, setNote] = useState({ n: 0, text: "" });
  const say = (text: string) => setNote((p) => ({ n: p.n + 1, text }));
  const stop = (taskId: string) => {
    agentStopTask(sessionKey, taskId).catch(() => say("Could not stop the task."));
  };
  const move = (toolUseId: string) => {
    const failed = () => say("Could not move it to the background.");
    agentBackgroundTasks(sessionKey, toolUseId).then((ok) => ok || failed(), failed);
  };
  const rows = (ambient: boolean) =>
    [...tasks]
      .reverse()
      .filter((t) => t.ambient === ambient)
      .map((t) => (
        <Row
          key={t.taskId}
          task={t}
          focus={focus.id === t.taskId ? focus.n : 0}
          onStop={() => stop(t.taskId)}
          onMove={move}
        />
      ));
  const housekeeping = rows(true);
  return (
    <div className="tasks-panel">
      <ul aria-label="Tasks">{rows(false)}</ul>
      {housekeeping.length > 0 && (
        <>
          <h3 className="tasks-group">Housekeeping</h3>
          <ul aria-label="Housekeeping">{housekeeping}</ul>
        </>
      )}
      {tasks.some((t) => !isActive(t.status)) && (
        <button
          type="button"
          onClick={(e) => {
            // The button goes with the finished rows; the message box keeps the focus.
            e.currentTarget
              .closest("section")
              ?.querySelector<HTMLElement>('textarea[aria-label="Message"]')
              ?.focus();
            onClearFinished();
          }}
        >
          Clear finished
        </button>
      )}
      <div className="tasks-note" role="status" aria-live="polite">
        {note.text && <p key={note.n}>{note.text}</p>}
      </div>
    </div>
  );
}

/** The tasks chunk's face: the bar, and the panel its chevron and chips open. */
export function Tasks({
  expanded,
  onToggle,
  onOpen,
  panelId,
  ...props
}: Props & { expanded: boolean; onToggle: () => void; onOpen: () => void; panelId: string }) {
  const [focus, setFocus] = useState<Focus>({ id: "", n: 0 });
  return (
    <>
      <style>{css}</style>
      <PanelId.Provider value={panelId}>
        <TasksBar
          sessionKey={props.sessionKey}
          tasks={props.tasks}
          expanded={expanded}
          onToggle={() => {
            setFocus((f) => ({ id: "", n: f.n }));
            onToggle();
          }}
          onOpenAt={(id) => {
            // A chip opens the panel for one look; only the chevron's choice is remembered.
            setFocus((f) => ({ id, n: f.n + 1 }));
            onOpen();
          }}
        />
      </PanelId.Provider>
      <div id={panelId}>{expanded && <TasksPanel {...props} focus={focus} />}</div>
    </>
  );
}
