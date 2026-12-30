import { useId, useState } from "react";
import { visibleLines } from "./visible";

// reason: null after a step that succeeded, its output kept one click away
export type StepProblem = { reason: string | null; output: string; terminal?: () => void };

const copy = (text: string) =>
  Promise.resolve()
    .then(() => navigator.clipboard.writeText(text))
    .catch(() => {});

// A step's failure (or a success's output), with git's output one click away under it.
export function StepStatus({ problem }: { problem: StepProblem | null }) {
  // Opened for this problem only; the next one starts closed.
  const [openFor, setOpenFor] = useState<StepProblem | null>(null);
  const title = useId();
  if (!problem) return null;
  const open = openFor === problem;
  return (
    <div className="changes-step">
      {problem.reason !== null && (
        <p role="alert" className="changes-error">
          {problem.reason}
        </p>
      )}
      {problem.terminal && (
        <button type="button" onClick={problem.terminal}>
          Open a terminal here
        </button>
      )}
      {problem.output !== "" && !open && (
        <button type="button" onClick={() => setOpenFor(problem)}>
          Show output
        </button>
      )}
      {problem.output !== "" && open && (
        <section className="changes-output" role="log" aria-labelledby={title}>
          <div className="changes-output-head">
            <h3 id={title}>Git output</h3>
            <button type="button" onClick={() => void copy(problem.output)}>
              Copy
            </button>
          </div>
          <pre>{visibleLines(problem.output)}</pre>
        </section>
      )}
    </div>
  );
}
