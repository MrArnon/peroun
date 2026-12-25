import { type ReactNode, useId, useState } from "react";
import type { TaskInfo, TaskStatus } from "../../agent-types";
import { agentBackgroundTasks, agentStopTask } from "../../api";
import { elapsed, isActive, kindLine, statusWord, tokens, toolUses } from "./format";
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
  onStop,
  onMove,
}: {
  task: TaskInfo;
  onStop: () => void;
  onMove: (toolUseId: string) => void;
}) {
  const descId = useId();
  const active = isActive(task.status);
  const numbers = [
    task.durationMs != null && elapsed(task.durationMs),
    task.tokens != null && tokens(task.tokens),
    task.toolUses != null && toolUses(task.toolUses),
  ].filter(Boolean);
  const { toolUseId } = task;
  return (
    <li className="task-row">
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

export default function TasksPanel({ sessionKey, tasks, onClearFinished }: Props) {
  const [note, setNote] = useState({ n: 0, text: "" });
  const say = (text: string) => setNote((p) => ({ n: p.n + 1, text }));
  const stop = (taskId: string) => {
    agentStopTask(sessionKey, taskId).catch(() => say("Could not stop the task."));
  };
  const move = (toolUseId: string) => {
    const failed = () => say("Could not move it to the background.");
    agentBackgroundTasks(sessionKey, toolUseId).then((ok) => ok || failed(), failed);
  };
  return (
    <div className="tasks-panel">
      <style>{css}</style>
      <ul aria-label="Tasks">
        {[...tasks].reverse().map((t) => (
          <Row key={t.taskId} task={t} onStop={() => stop(t.taskId)} onMove={move} />
        ))}
      </ul>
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
