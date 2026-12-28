import type { SlideShape } from "../../api";
import { colour, num, TextBody } from "./TextBody";

type Table = Extract<SlideShape, { kind: "table" }>;

const ANCHOR = { top: "top", middle: "middle", bottom: "bottom" } as const;

export function TableShape({ table, k }: { table: Table; k: number }) {
  return (
    <table className="slide-table-shape">
      <colgroup>
        {table.columns.map((w, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: columns have no identity of their own
          <col key={i} style={{ width: num(w) * k }} />
        ))}
      </colgroup>
      <tbody>
        {table.rows.map((row, r) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: rows have no identity of their own
          <tr key={r} style={{ height: num(row.height) * k }}>
            {row.cells.map((cell, c) =>
              cell.span > 0 ? (
                <td
                  // biome-ignore lint/suspicious/noArrayIndexKey: cells have no identity of their own
                  key={c}
                  colSpan={cell.span}
                  rowSpan={Math.max(1, cell.rowSpan)}
                  style={{
                    backgroundColor: colour(cell.fill),
                    verticalAlign: cell.text ? ANCHOR[cell.text.anchor] : undefined,
                  }}
                >
                  {cell.text && <TextBody text={cell.text} k={k} cell />}
                </td>
              ) : null,
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
