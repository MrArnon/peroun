import { act } from "@testing-library/react";
import {
  type ComponentType,
  Fragment,
  type ReactNode,
  type Ref,
  useEffect,
  useImperativeHandle,
  useReducer,
  useRef,
} from "react";
import { beforeEach, vi } from "vitest";

// Loading this module mocks react-virtuoso for later imports. For static imports, also use it as
// the factory: vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso())
vi.mock("react-virtuoso", () => ({ Virtuoso: FakeVirtuoso }));

export type VirtuosoRange = { startIndex: number; endIndex: number };

export type FakeVirtuosoProps = {
  totalCount?: number;
  itemContent?: (index: number) => ReactNode;
  rangeChanged?: (range: VirtuosoRange) => void;
  components?: { Header?: ComponentType; Footer?: ComponentType };
  initialTopMostItemIndex?: number | { index: number; align?: string };
  ref?: Ref<{ scrollToIndex: (arg: unknown) => void }>;
};

export type VirtuosoControl = {
  Virtuoso: typeof FakeVirtuoso;
  setRange(first: number, last: number): void;
  scrolls(): unknown[];
  props(): FakeVirtuosoProps | null;
};

type Mounted = { refresh: () => void; report: () => void };

const state = {
  first: 0,
  last: 49,
  scrolls: [] as unknown[],
  props: null as FakeVirtuosoProps | null,
  mounted: new Set<Mounted>(),
};

function reset() {
  state.first = 0;
  state.last = 49;
  state.scrolls = [];
  state.props = null;
}

beforeEach(reset);

function shownRange(total: number): VirtuosoRange | null {
  const startIndex = Math.max(state.first, 0);
  const endIndex = Math.min(state.last, total - 1);
  return startIndex <= endIndex ? { startIndex, endIndex } : null;
}

function FakeVirtuoso(props: FakeVirtuosoProps) {
  const [, rerender] = useReducer((n: number) => n + 1, 0);
  const total = Math.max(props.totalCount ?? 0, 0);
  const latest = useRef({ total, rangeChanged: props.rangeChanged });
  latest.current = { total, rangeChanged: props.rangeChanged };
  state.props = props;

  useEffect(() => {
    const entry: Mounted = {
      refresh: () => rerender(),
      report: () => {
        const range = shownRange(latest.current.total);
        if (range) latest.current.rangeChanged?.(range);
      },
    };
    state.mounted.add(entry);
    return () => {
      state.mounted.delete(entry);
    };
  }, []);

  useEffect(() => {
    const range = shownRange(total);
    if (range) latest.current.rangeChanged?.(range);
  }, [total]);

  useImperativeHandle(
    props.ref,
    () => ({
      scrollToIndex: (arg: unknown) => {
        state.scrolls.push(arg);
      },
    }),
    [],
  );

  const range = shownRange(total);
  const { Header, Footer } = props.components ?? {};
  const items: ReactNode[] = [];
  for (let i = range?.startIndex ?? 0; range && i <= range.endIndex; i++) {
    items.push(<Fragment key={i}>{props.itemContent?.(i)}</Fragment>);
  }
  return (
    <div data-fake-virtuoso="">
      {Header ? <Header /> : null}
      {items}
      {Footer ? <Footer /> : null}
    </div>
  );
}

const control: VirtuosoControl = {
  Virtuoso: FakeVirtuoso,
  setRange(first, last) {
    act(() => {
      state.first = first;
      state.last = last;
      for (const entry of [...state.mounted]) {
        entry.refresh();
        entry.report();
      }
    });
  },
  scrolls: () => [...state.scrolls],
  props: () => state.props,
};

export function mockVirtuoso(): VirtuosoControl {
  reset();
  return control;
}
