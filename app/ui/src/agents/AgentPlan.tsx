import { useId } from "react";
import type { PlanEntry } from "../agent-types";
import { visibleText } from "../changes/visible";
import "./chat.css";

const STATUS: Record<PlanEntry["status"], [mark: string, text: string]> = {
  completed: ["\u2713", "Done"],
  inProgress: ["\u25B8", "In progress"],
  pending: ["\u25CB", "To do"],
};

export default function AgentPlan({ entries }: { entries: PlanEntry[] }) {
  const id = useId();
  return (
    <section className="agent-plan" aria-labelledby={id}>
      <h3 id={id}>Plan</h3>
      {/* biome-ignore lint/a11y/noRedundantRoles: list styles drop the implicit role in WebKit */}
      <ul role="list">
        {entries.map((entry, n) => {
          const [mark, text] = Object.hasOwn(STATUS, entry.status)
            ? STATUS[entry.status]
            : STATUS.pending;
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: a plan arrives whole and is replaced whole
            <li key={n} data-status={entry.status}>
              <span className="plan-mark" aria-hidden="true">
                {mark}
              </span>
              <span className="plan-status">{text}</span>
              <span className="plan-content">{visibleText(entry.content)}</span>
              {entry.priority === "high" && <span className="plan-priority">High</span>}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
