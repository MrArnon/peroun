import { lazy, Suspense, useId, useState } from "react";
import type { TaskInfo } from "../agent-types";
import { Glyph } from "./glyphs";
import { openStrips, stripLabel } from "./TasksStrip";

const TasksPanel = lazy(() => import("./tasks/TasksPanel"));

/** The tasks strip, a disclosure button, and the panel it loads when first expanded. */
export function TasksSlot(props: {
  sessionKey: string;
  tasks: TaskInfo[];
  onClearFinished: () => void;
}) {
  const id = useId();
  const [expanded, setExpanded] = useState(openStrips.has(props.sessionKey));
  if (!props.tasks.length) return null;
  return (
    <>
      <button
        type="button"
        className="tasks-strip"
        aria-expanded={expanded}
        aria-controls={id}
        onClick={() => {
          if (expanded) openStrips.delete(props.sessionKey);
          else openStrips.add(props.sessionKey);
          setExpanded(!expanded);
        }}
      >
        <Glyph name="tasks" />
        {stripLabel(props.tasks)}
      </button>
      <div id={id}>
        {expanded && (
          <Suspense>
            <TasksPanel {...props} />
          </Suspense>
        )}
      </div>
    </>
  );
}
