import { useEffect, useRef } from "react";
import { FIND_CAP } from "./find";

type Props = {
  query: string;
  matchCase: boolean;
  count: number;
  capped: boolean;
  current: number;
  onQuery: (query: string) => void;
  onMatchCase: (on: boolean) => void;
  onStep: (by: 1 | -1) => void;
  onClose: () => void;
};

const number = (n: number) => n.toLocaleString("en-US");

function countText({ query, count, capped, current }: Props): string {
  if (!query) return "";
  if (capped) return `${number(FIND_CAP)}+ matches`;
  if (count === 0) return "No matches";
  return `${number(current + 1)} of ${number(count)}`;
}

export function FindBar(props: Props) {
  const field = useRef<HTMLInputElement>(null);
  const { query, matchCase, count, onQuery, onMatchCase, onStep, onClose } = props;

  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, []);

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Escape closes from any control in the bar
    <div
      className="code-find"
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }}
    >
      <input
        ref={field}
        type="search"
        aria-label="Find in file"
        placeholder="Find"
        value={query}
        onChange={(e) => onQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            onStep(e.shiftKey ? -1 : 1);
          }
        }}
      />
      <button
        type="button"
        className="code-find-case"
        aria-pressed={matchCase}
        onClick={() => onMatchCase(!matchCase)}
      >
        Match case
      </button>
      <span className="code-find-count" aria-live="polite">
        {countText(props)}
      </span>
      <button type="button" disabled={count === 0} onClick={() => onStep(-1)}>
        Previous
      </button>
      <button type="button" disabled={count === 0} onClick={() => onStep(1)}>
        Next
      </button>
      <button type="button" onClick={onClose}>
        Close
      </button>
    </div>
  );
}
