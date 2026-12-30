import type { RenderRow } from "./group";
import { turnCalls, turns, unfoldedByDefault, useTurn } from "./ToolCard";

export function useTurnFold(turnKey: string): { open: boolean | null; toggle(): void } {
  const turn = useTurn(turnKey);
  return {
    open: turn ? turn.open : null,
    toggle() {
      turns.set(turnKey, {
        open: !(turn ? turn.open : unfoldedByDefault()),
        n: (turn?.n ?? 0) + 1,
      });
      for (const call of turnCalls) call();
    },
  };
}

// Per row: 1 where its turn's action goes before it (the turn's first tool row), 2 where it goes
// after it (the turn's end, when that is another row).
const marked = new WeakMap<RenderRow[], number[]>();

// The turn whose end button has focus; that button moves to each new last row of a running turn.
let focusedEnd: string | undefined;

function marksOf(rows: RenderRow[]): number[] {
  const out: number[] = [];
  let tools = false;
  const end = () => {
    if (tools && out[out.length - 1] === 0) out[out.length - 1] = 2;
  };
  for (const row of rows) {
    const item = row.kind === "item" ? row.item : null;
    if (item?.kind === "user") {
      end();
      tools = false;
    }
    const first: boolean = !tools && (!item || item.kind === "tool");
    tools ||= first;
    out.push(first ? 1 : 0);
  }
  end();
  return out;
}

/** The turn's action, shown before its first tool row and after its last row. */
export default function TurnAction(props: {
  rows: RenderRow[];
  n: number;
  turnKey: string;
  end: boolean;
}) {
  let marks = marked.get(props.rows);
  if (!marks) {
    marks = marksOf(props.rows);
    marked.set(props.rows, marks);
  }
  const { turnKey, end } = props;
  const { open, toggle } = useTurnFold(turnKey);
  const lost = () => !document.activeElement || document.activeElement === document.body;
  return marks[props.n] === (end ? 2 : 1) ? (
    <button
      type="button"
      className="turn-fold"
      onClick={toggle}
      onFocus={() => {
        focusedEnd = end ? turnKey : undefined;
      }}
      onBlur={() => {
        focusedEnd = undefined;
      }}
      ref={(el) => {
        if (el && end && focusedEnd === turnKey && lost()) el.focus();
      }}
    >
      {(open ?? unfoldedByDefault()) ? "Fold all tool details" : "Unfold all tool details"}
    </button>
  ) : null;
}
