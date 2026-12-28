import { lazy, Suspense, useId, useState } from "react";
import type { TaskInfo } from "../agent-types";
import { Glyph } from "./glyphs";
import { openStrips, stripLabel } from "./TasksStrip";

const Tasks = lazy(() => import("./tasks/TasksPanel").then((m) => ({ default: m.Tasks })));

/** The tasks strip until the tasks chunk loads, then the bar and the panel it opens. */
export function TasksSlot(props: {
  sessionKey: string;
  tasks: TaskInfo[];
  onClearFinished: () => void;
}) {
  const id = useId();
  const [expanded, setExpanded] = useState(!!openStrips[props.sessionKey]);
  // Ambient tasks alone neither show the strip nor load the chunk.
  if (!(expanded ? props.tasks.length : props.tasks.some((t) => !t.ambient))) return null;
  const toggle = () => {
    openStrips[props.sessionKey] = !expanded;
    setExpanded(!expanded);
  };
  return (
    <Suspense
      fallback={
        <button
          type="button"
          className="tasks-strip"
          aria-expanded={expanded}
          aria-controls={id}
          onClick={toggle}
        >
          <Glyph name="tasks" />
          {stripLabel(props.tasks)}
        </button>
      }
    >
      <Tasks
        {...props}
        expanded={expanded}
        onToggle={toggle}
        onOpen={() => setExpanded(true)}
        panelId={id}
      />
    </Suspense>
  );
}
