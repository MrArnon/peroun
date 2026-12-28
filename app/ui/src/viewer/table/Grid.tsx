// biome-ignore-all lint/a11y/useSemanticElements: the virtual list renders divs, so the grid takes ARIA roles
// biome-ignore-all lint/a11y/useFocusableInteractive: the selected cell is the grid's one focus stop
// biome-ignore-all lint/a11y/useKeyWithClickEvents: the grid handles the keys for every cell
import {
  type FocusEvent,
  type KeyboardEvent,
  type Ref,
  type RefObject,
  useCallback,
  useRef,
} from "react";
import { Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import type { CellRef } from "../../api";
import { type HeaderProps, HeaderRow } from "./HeaderRow";

const RIGHT = new Set(["number", "date"]);

type Props = {
  id: string;
  label: string;
  rows: number;
  header: HeaderProps;
  row: (index: number) => (string | null)[] | undefined;
  // The row's place in the file, 0-based
  number: (index: number) => number | undefined;
  selected: CellRef;
  top: number;
  listRef: Ref<VirtuosoHandle>;
  boxRef: Ref<HTMLDivElement>;
  scroller: RefObject<HTMLElement | null>;
  selectedRef: (el: HTMLDivElement | null) => void;
  onSelect: (cell: CellRef) => void;
  onKeyDown: (e: KeyboardEvent<HTMLDivElement>) => void;
  onFocusIn: (e: FocusEvent<HTMLDivElement>) => void;
  onFocusOut: (e: FocusEvent<HTMLDivElement>) => void;
  onRange: (first: number, last: number) => void;
};

export function Grid(props: Props) {
  const { header, selected, onSelect, scroller } = props;
  const { columns, widths, numWidth } = header;
  const width = numWidth + widths.reduce((sum, w) => sum + w, 0);
  const strip = useRef<HTMLDivElement>(null);
  const unlisten = useRef<() => void>(undefined);
  // The header sits above the list, so it follows the list's sideways scroll.
  const scrollerRef = useCallback(
    (el: HTMLElement | Window | null) => {
      unlisten.current?.();
      unlisten.current = undefined;
      scroller.current = el instanceof HTMLElement ? el : null;
      if (!(el instanceof HTMLElement)) return;
      const follow = () => {
        if (strip.current) strip.current.scrollLeft = el.scrollLeft;
      };
      el.addEventListener("scroll", follow, { passive: true });
      unlisten.current = () => el.removeEventListener("scroll", follow);
    },
    [scroller],
  );
  const itemContent = (index: number) => {
    const values = props.row(index);
    const place = props.number(index);
    return (
      <div
        role="row"
        aria-rowindex={index + 2}
        className={values ? "tv-row" : "tv-row tv-pending"}
        style={{ width }}
      >
        <div role="rowheader" className="tv-num" style={{ width: numWidth }}>
          {place === undefined ? "" : place + 1}
        </div>
        {columns.map((column, c) => {
          const on = selected.row === index && selected.column === c;
          return (
            <div
              // biome-ignore lint/suspicious/noArrayIndexKey: columns are positional
              key={c}
              ref={on ? props.selectedRef : undefined}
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
      id={props.id}
      ref={props.boxRef}
      role="grid"
      aria-label={props.label}
      aria-rowcount={props.rows + 1}
      aria-colcount={columns.length + 1}
      className="tv-grid"
      onKeyDown={props.onKeyDown}
      onFocus={props.onFocusIn}
      onBlur={props.onFocusOut}
    >
      <div ref={strip} className="tv-strip">
        <HeaderRow {...header} width={width} />
      </div>
      <Virtuoso
        ref={props.listRef}
        className="tv-list"
        totalCount={props.rows}
        fixedItemHeight={24}
        initialTopMostItemIndex={props.top}
        scrollerRef={scrollerRef}
        itemContent={itemContent}
        rangeChanged={(range) => props.onRange(range.startIndex, range.endIndex)}
      />
    </div>
  );
}
