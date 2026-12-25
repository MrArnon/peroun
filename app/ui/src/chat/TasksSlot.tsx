import { lazy, Suspense } from "react";
import type { TaskInfo } from "../agent-types";
import { TasksStrip } from "./TasksStrip";

const TasksPanel = lazy(() => import("./tasks/TasksPanel"));

export function TasksSlot(props: {
  sessionKey: string;
  tasks: TaskInfo[];
  onClearFinished: () => void;
}) {
  if (!props.tasks.length) return null;
  return (
    <TasksStrip sessionKey={props.sessionKey} tasks={props.tasks}>
      <Suspense fallback={null}>
        <TasksPanel {...props} />
      </Suspense>
    </TasksStrip>
  );
}
