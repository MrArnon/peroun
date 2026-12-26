import {
  type ComponentType,
  forwardRef,
  type ReactNode,
  useEffect,
  useImperativeHandle,
  useReducer,
  useRef,
} from "react";
import { vi } from "vitest";

type Range = { startIndex: number; endIndex: number };
export type ListProps = {
  totalCount?: number;
  itemContent?: (index: number, data?: unknown, context?: unknown) => ReactNode;
  rangeChanged?: (range: Range) => void;
  initialTopMostItemIndex?: number | { index: number };
  components?: { Header?: ComponentType; Footer?: ComponentType };
};

export const list = {
  first: 0,
  last: 49,
  renders: [] as ListProps[],
  scrolls: [] as unknown[],
  listeners: new Set<() => void>(),
};

export function resetList() {
  list.first = 0;
  list.last = 49;
  list.renders = [];
  list.scrolls = [];
  list.listeners.clear();
}

export function setRange(first: number, last: number) {
  list.first = first;
  list.last = last;
  for (const notify of [...list.listeners]) notify();
}

export function topIndex(props: ListProps | undefined): number | undefined {
  const value = props?.initialTopMostItemIndex;
  return typeof value === "number" ? value : value?.index;
}

export const FakeVirtuoso = forwardRef<{ scrollToIndex: (arg: unknown) => void }, ListProps>(
  function FakeVirtuoso(props, ref) {
    list.renders.push(props);
    const latest = useRef(props);
    latest.current = props;
    const [, bump] = useReducer((n: number) => n + 1, 0);
    useImperativeHandle(ref, () => ({ scrollToIndex: (arg: unknown) => list.scrolls.push(arg) }));
    useEffect(() => {
      const notify = () => {
        bump();
        const total = latest.current.totalCount ?? 0;
        latest.current.rangeChanged?.({
          startIndex: Math.min(list.first, Math.max(total - 1, 0)),
          endIndex: Math.min(list.last, Math.max(total - 1, 0)),
        });
      };
      list.listeners.add(notify);
      return () => {
        list.listeners.delete(notify);
      };
    }, []);
    const total = props.totalCount ?? 0;
    const items: ReactNode[] = [];
    for (let i = list.first; i <= Math.min(list.last, total - 1); i++) {
      items.push(<div key={i}>{props.itemContent?.(i, undefined, undefined)}</div>);
    }
    const Header = props.components?.Header;
    const Footer = props.components?.Footer;
    return (
      <div data-testid="fake-list">
        {Header ? <Header /> : null}
        {items}
        {Footer ? <Footer /> : null}
      </div>
    );
  },
);

export const codeBlock = vi.fn((props: { text: string; language: string | null }) => (
  <pre data-testid="code-block" data-language={String(props.language)}>
    {props.text}
  </pre>
));

export function CodeBlockMock(props: { text: string; language: string | null }) {
  return codeBlock(props);
}
