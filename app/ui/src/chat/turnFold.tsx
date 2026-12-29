import type { RenderRow } from "./group";
import { turnCalls, turns, useTurn } from "./ToolCard";

export function useTurnFold(turnKey: string): { open: boolean | null; toggle(): void } {
  const turn = useTurn(turnKey);
  return {
    open: turn ? turn.open : null,
    toggle() {
      turns.set(turnKey, { open: !turn?.open, n: (turn?.n ?? 0) + 1 });
      for (const call of turnCalls) call();
    },
  };
}

// Per row: 1 where its turn's action goes before it (the turn's first tool row), 2 where it goes
// after it (the turn's end, when that is another row).
const marked = new WeakMap<RenderRow[], number[]>();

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
  const { open, toggle } = useTurnFold(props.turnKey);
  return marks[props.n] === (props.end ? 2 : 1) ? (
    <button type="button" className="turn-fold" onClick={toggle}>
      {open ? "Fold all tool details" : "Unfold all tool details"}
    </button>
  ) : null;
}
