import { type MouseEvent, type ReactNode, type Ref, useEffect, useRef } from "react";
import { type ItemProps, type ListProps, Virtuoso, type VirtuosoHandle } from "react-virtuoso";
import type { AvailablePlugin } from "../api";

const INITIAL_ROWS = 30;
// Rows past the edge exist before Tab reaches them.
const OVERSCAN_PX = 200;

type Context = { onRowClick: (e: MouseEvent<HTMLLIElement>, plugin: AvailablePlugin) => void };

const List = ({ ref, ...props }: ListProps<HTMLUListElement> & { ref?: Ref<HTMLUListElement> }) => (
  <ul {...props} ref={ref} aria-label="Available plugins" className="plg-list" />
);

const Item = ({ item, context, ...props }: ItemProps<AvailablePlugin> & { context: Context }) => (
  // biome-ignore lint/a11y/useKeyWithClickEvents: the name button is the keyboard way in
  <li {...props} className="plg-row plg-avail" onClick={(e) => context.onRowClick(e, item)} />
);

const COMPONENTS = { List, Item };

// The list watches its scroll parent with a ResizeObserver; without one it follows the window.
const canObserve = () => typeof ResizeObserver !== "undefined";

// The install menu is a portal: React still bubbles its clicks here, so only the row's own DOM counts.
const opensDetails = (e: MouseEvent<HTMLLIElement>) => {
  const t = e.target;
  if (!(t instanceof Element) || !e.currentTarget.contains(t)) return false;
  if (t.closest("button, .plg-end")) return false;
  const selection = window.getSelection();
  return !selection || selection.isCollapsed || !selection.toString();
};

type Props = {
  plugins: AvailablePlugin[];
  installedIds: ReadonlySet<string>;
  renderInstall: (plugin: AvailablePlugin) => ReactNode;
  scrollParent: HTMLElement;
  onOpen: (id: string) => void;
  focusId: string | null;
  onFocused: () => void;
};

export function AvailableList(props: Props) {
  const { plugins, installedIds, renderInstall, onOpen, onFocused } = props;
  const virtuoso = useRef<VirtuosoHandle>(null);
  const focusPending = useRef(props.focusId);
  const context: Context = {
    onRowClick: (e, p) => {
      if (opensDetails(e)) onOpen(p.id);
    },
  };

  useEffect(() => {
    const id = focusPending.current;
    if (id === null) return;
    const index = plugins.findIndex((p) => p.id === id);
    if (index < 0) {
      focusPending.current = null;
      onFocused();
    } else virtuoso.current?.scrollIntoView({ index });
  }, [plugins, onFocused]);

  const nameRef = (id: string) => (el: HTMLButtonElement | null) => {
    if (!el || focusPending.current !== id) return;
    focusPending.current = null;
    el.focus();
    onFocused();
  };

  if (plugins.length === 0) return <p className="plg-empty">No plugins match.</p>;
  return (
    <Virtuoso
      ref={virtuoso}
      className="plg-scroll"
      customScrollParent={canObserve() ? props.scrollParent : undefined}
      useWindowScroll={!canObserve()}
      data={plugins}
      context={context}
      initialItemCount={Math.min(plugins.length, INITIAL_ROWS)}
      increaseViewportBy={OVERSCAN_PX}
      components={COMPONENTS as never}
      computeItemKey={(_, p) => p.id}
      itemContent={(_, p) => (
        <>
          <div className="plg-avail-line">
            <button
              ref={nameRef(p.id)}
              type="button"
              className="plg-link plg-avail-name"
              aria-label={`${p.name} details`}
              onClick={() => onOpen(p.id)}
            >
              {p.name}
            </button>
            <span className="plg-muted plg-avail-from">{`from ${p.marketplace}`}</span>
            <span className="plg-end">
              {p.installed || installedIds.has(p.id) ? (
                <span className="plg-muted" tabIndex={-1} data-installed={p.id}>
                  Installed
                </span>
              ) : (
                renderInstall(p)
              )}
            </span>
          </div>
          {p.description && <p className="plg-sub plg-clamp">{p.description}</p>}
        </>
      )}
    />
  );
}
