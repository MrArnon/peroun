import type { ColumnCondition, ColumnType, FilterOp, TableFilter } from "../../api";

// The core's FILTERS_MAX and FILTER_VALUE_MAX (crates/peroun-tables/src/api.rs).
export const FILTERS_MAX = 16;
export const FILTER_VALUE_MAX = 1024;

export const TOO_MANY = `At most ${FILTERS_MAX} filters`;

const TEXT_OPS: [FilterOp, string][] = [
  ["contains", "contains"],
  ["notContains", "does not contain"],
  ["equals", "equals"],
  ["notEquals", "does not equal"],
  ["startsWith", "starts with"],
  ["empty", "is empty"],
  ["notEmpty", "is not empty"],
];
const NUMBER_OPS: [FilterOp, string][] = [
  ["eq", "="],
  ["ne", "≠"],
  ["lt", "<"],
  ["le", "≤"],
  ["gt", ">"],
  ["ge", "≥"],
  ["between", "between"],
];

export const opsFor = (type: ColumnType) =>
  type === "number" || type === "date" ? [...TEXT_OPS, ...NUMBER_OPS] : TEXT_OPS;

export const opLabel = (op: FilterOp) =>
  [...TEXT_OPS, ...NUMBER_OPS].find(([o]) => o === op)?.[1] ?? op;

export const noValue = (op: FilterOp) => op === "empty" || op === "notEmpty";

export type Cond = { op: FilterOp; value: string; value2: string };
export type Filters = { any: string; columns: Cond[] };

export const blankCond = (): Cond => ({ op: "contains", value: "", value2: "" });
export const blankFilters = (columns: number): Filters => ({
  any: "",
  columns: Array.from({ length: columns }, blankCond),
});

export const isSet = (c: Cond) =>
  noValue(c.op) || (c.op === "between" ? c.value !== "" && c.value2 !== "" : c.value !== "");

export const setCount = (f: Filters) => f.columns.filter(isSet).length;

export function toFilter(f: Filters): TableFilter | null {
  const columns: ColumnCondition[] = [];
  f.columns.forEach((c, column) => {
    if (!isSet(c)) return;
    const none = noValue(c.op);
    columns.push({
      column,
      op: c.op,
      value: none ? null : c.value,
      value2: c.op === "between" ? c.value2 : null,
    });
  });
  if (!f.any && columns.length === 0) return null;
  return { any: f.any || null, columns };
}

const encoder = new TextEncoder();
export const fits = (text: string) => encoder.encode(text).length <= FILTER_VALUE_MAX;
