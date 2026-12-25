// biome-ignore-all lint/a11y/useSemanticElements: the virtual list renders divs, so the grid takes ARIA roles
// biome-ignore-all lint/a11y/useFocusableInteractive: the selected cell is the grid's one focus stop
// biome-ignore-all lint/a11y/useKeyWithClickEvents: the grid handles the keys for every cell
import { createContext, type KeyboardEvent, type Ref, useContext } from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import type { CellRef } from "../../api";
import { type HeaderProps, HeaderRow } from "./HeaderRow";

const HeaderContext = createContext<HeaderProps | null>(null);

// A stable component: the list remounts any header whose identity changes.
function StickyHeader() {
  const props = useContext(HeaderContext);
  return props && <HeaderRow {...props} />;
}

const COMPONENTS = { Header: StickyHeader };
const RIGHT = new Set(["number", "date"]);

type Props = {
  label: string;
  rows: number;
  header: HeaderProps;
  row: (index: number) => (string | null)[] | undefined;
  selected: CellRef;
  top: number;
  listRef: Ref<VirtuosoHandle>;
  boxRef: Ref<HTMLDivElement>;
  onSelect: (cell: CellRef) => void;
  onKeyDown: (e: KeyboardEvent<HTMLDivElement>) => void;
  onRange: (first: number, last: number) => void;
};

export function Grid(props: Props) {
  const { header, selected, onSelect } = props;
  const { columns, widths, numWidth } = header;
  const width = numWidth + widths.reduce((sum, w) => sum + w, 0);
  const itemContent = (index: number) => {
    const values = props.row(index);
    return (
      <div
        role="row"
        aria-rowindex={index + 2}
        className={values ? "tv-row" : "tv-row tv-pending"}
        style={{ width }}
      >
        <div role="rowheader" className="tv-num" style={{ width: numWidth }}>
          {index + 1}
        </div>
        {columns.map((column, c) => {
          const on = selected.row === index && selected.column === c;
          return (
            <div
              // biome-ignore lint/suspicious/noArrayIndexKey: columns are positional
              key={c}
              role="gridcell"
              aria-colindex={c + 2}
              aria-selected={on}
              tabIndex={on ? 0 : -1}
              data-cell={`${index}:${c}`}
              className={RIGHT.has(column.type) ? "tv-cell tv-right" : "tv-cell"}
              style={{ width: widths[c] }}
              onClick={() => onSelect({ row: index, column: c })}
            >
              {values?.[c] ?? ""}
            </div>
          );
        })}
      </div>
    );
  };
  return (
    <div
      ref={props.boxRef}
      role="grid"
      aria-label={props.label}
      aria-rowcount={props.rows + 1}
      aria-colcount={columns.length + 1}
      className="tv-grid"
      onKeyDown={props.onKeyDown}
    >
      <HeaderContext.Provider value={header}>
        <Virtuoso
          ref={props.listRef}
          style={{ height: "100%" }}
          totalCount={props.rows}
          fixedItemHeight={24}
          initialTopMostItemIndex={props.top}
          components={COMPONENTS}
          itemContent={itemContent}
          rangeChanged={(range) => props.onRange(range.startIndex, range.endIndex)}
        />
      </HeaderContext.Provider>
    </div>
  );
}
