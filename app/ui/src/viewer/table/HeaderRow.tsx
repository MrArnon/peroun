// biome-ignore-all lint/a11y/useSemanticElements: the virtual list renders divs, so the grid takes ARIA roles
// biome-ignore-all lint/a11y/useFocusableInteractive: the selected cell is the grid's one focus stop
import type { TableInfo } from "../../api";

export type HeaderProps = {
  columns: TableInfo["columns"];
  sort: TableInfo["sort"];
  widths: number[];
  numWidth: number;
  onSort: (column: number) => void;
};

export function HeaderRow({ columns, sort, widths, numWidth, onSort }: HeaderProps) {
  return (
    <div role="row" aria-rowindex={1} className="tv-row tv-head">
      <div role="columnheader" aria-colindex={1} className="tv-num" style={{ width: numWidth }}>
        <span className="visually-hidden">Row</span>
      </div>
      {columns.map((column, i) => {
        const order = sort?.column === i ? (sort.descending ? "descending" : "ascending") : "none";
        return (
          <div
            // biome-ignore lint/suspicious/noArrayIndexKey: columns are positional
            key={i}
            role="columnheader"
            aria-colindex={i + 2}
            aria-sort={order}
            className="tv-cell"
            style={{ width: widths[i] }}
          >
            <button
              type="button"
              title={`${column.name} (${column.type})`}
              onClick={() => onSort(i)}
            >
              <span className="tv-name">{column.name}</span>
              {order !== "none" && (
                <span aria-hidden="true">{order === "ascending" ? "▲" : "▼"}</span>
              )}
            </button>
          </div>
        );
      })}
    </div>
  );
}
