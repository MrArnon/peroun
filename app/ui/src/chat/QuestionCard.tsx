import { useId, useState } from "react";
import type { Question } from "../agent-types";
import type { CardProps } from "./PermissionCard";

type Pick = { labels: string[]; other: boolean; otherText: string };

const empty: Pick = { labels: [], other: false, otherText: "" };

function answerFor(q: Question, p: Pick): string {
  const chosen = q.options.map((o) => o.label).filter((l) => p.labels.includes(l));
  if (p.other && p.otherText) chosen.push(p.otherText);
  return chosen.join(", ");
}

function QuestionGroup({
  q,
  pick,
  onChange,
}: {
  q: Question;
  pick: Pick;
  onChange: (p: Pick) => void;
}) {
  const name = useId();
  const type = q.multiSelect ? "checkbox" : "radio";

  const toggle = (label: string) => {
    if (!q.multiSelect) return onChange({ ...pick, labels: [label], other: false });
    const labels = pick.labels.includes(label)
      ? pick.labels.filter((l) => l !== label)
      : [...pick.labels, label];
    onChange({ ...pick, labels });
  };

  return (
    <fieldset className="question-group">
      <legend>{q.header}</legend>
      <div>{q.question}</div>
      {q.options.map((o) => (
        <label key={o.label} title={o.description}>
          <input
            type={type}
            name={name}
            checked={pick.labels.includes(o.label)}
            onChange={() => toggle(o.label)}
          />
          {o.label}
          <span className="option-description" aria-hidden="true">
            {o.description}
          </span>
        </label>
      ))}
      <label>
        <input
          type={type}
          name={name}
          checked={pick.other}
          onChange={() =>
            onChange(
              q.multiSelect
                ? { ...pick, other: !pick.other }
                : { labels: [], other: true, otherText: pick.otherText },
            )
          }
        />
        Other
      </label>
      {pick.other && (
        <input
          type="text"
          aria-label="Other answer"
          value={pick.otherText}
          onChange={(e) => onChange({ ...pick, otherText: e.target.value })}
        />
      )}
    </fieldset>
  );
}

export function QuestionCard({ event, status, summary, onRespond }: CardProps<"questionRequest">) {
  const [picks, setPicks] = useState<Pick[]>([]);

  if (status === "answered") {
    return (
      <div className="card card-collapsed">
        <span>Question</span>: <span>{summary ?? "Answered"}</span>
      </div>
    );
  }
  if (status === "cancelled") {
    return (
      <div className="card card-collapsed">
        <span>Question</span>: <span>Cancelled</span>
      </div>
    );
  }

  const submit = () => {
    const answers: Record<string, string> = {};
    event.questions.forEach((q, i) => {
      answers[q.question] = answerFor(q, picks[i] ?? empty);
    });
    onRespond({ kind: "question", answers });
  };

  return (
    <div className="card question-card">
      {event.questions.map((q, i) => (
        <QuestionGroup
          key={q.question}
          q={q}
          pick={picks[i] ?? empty}
          onChange={(p) =>
            setPicks((prev) => {
              const next = event.questions.map((_, j) => prev[j] ?? empty);
              next[i] = p;
              return next;
            })
          }
        />
      ))}
      <div className="card-actions">
        <button type="button" onClick={submit}>
          Submit
        </button>
      </div>
    </div>
  );
}
