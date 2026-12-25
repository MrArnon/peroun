import { type ReactNode, useId, useState } from "react";
import type { TaskInfo } from "../agent-types";
import { Glyph } from "./glyphs";
import { isActive } from "./tasks/active";

// Sessions whose strip is open; each keeps its state for the window's life.
const opened = new Set<string>();

/** The disclosure button; `children` is the panel, mounted while the strip is open. */
export function TasksStrip(props: { sessionKey: string; tasks: TaskInfo[]; children: ReactNode }) {
  const id = useId();
  const [expanded, setExpanded] = useState(() => opened.has(props.sessionKey));
  const active = props.tasks.filter((t) => isActive(t.status)).length;
  const n = active || props.tasks.length;
  return (
    <>
      <button
        type="button"
        className="tasks-strip"
        aria-expanded={expanded}
        aria-controls={id}
        onClick={() => {
          if (expanded) opened.delete(props.sessionKey);
          else opened.add(props.sessionKey);
          setExpanded(!expanded);
        }}
      >
        <Glyph name="tasks" />
        {`${n} task${n === 1 ? "" : "s"} ${active ? "running" : "finished"}`}
      </button>
      <div id={id}>{expanded && props.children}</div>
    </>
  );
}
