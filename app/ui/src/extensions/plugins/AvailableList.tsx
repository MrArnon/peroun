import { type ReactNode, type Ref, useState } from "react";
import { type ItemProps, type ListProps, Virtuoso } from "react-virtuoso";
import type { AvailablePlugin } from "../api";

const INITIAL_ROWS = 30;
const ROW_ESTIMATE = 56;
const MAX_HEIGHT = 480;
// Rows past the edge exist before Tab reaches them.
const OVERSCAN_PX = 200;

const List = ({ ref, ...props }: ListProps<HTMLUListElement> & { ref?: Ref<HTMLUListElement> }) => (
  <ul {...props} ref={ref} aria-label="Available plugins" className="plg-list" />
);

const Item = ({ item: _item, ...props }: ItemProps<AvailablePlugin>) => (
  <li {...props} className="plg-row" />
);

const COMPONENTS = { List, Item };

type Props = {
  plugins: AvailablePlugin[];
  installedIds: ReadonlySet<string>;
  renderInstall: (plugin: AvailablePlugin) => ReactNode;
};

export function AvailableList({ plugins, installedIds, renderInstall }: Props) {
  const [total, setTotal] = useState<number | null>(null);
  if (plugins.length === 0) return <p className="plg-empty">No plugins match.</p>;
  const height = Math.min(MAX_HEIGHT, total || plugins.length * ROW_ESTIMATE);
  return (
    <Virtuoso
      className="plg-scroll"
      style={{ height }}
      data={plugins}
      totalListHeightChanged={setTotal}
      initialItemCount={Math.min(plugins.length, INITIAL_ROWS)}
      increaseViewportBy={OVERSCAN_PX}
      components={COMPONENTS as never}
      computeItemKey={(_, p) => p.id}
      itemContent={(_, p) => (
        <>
          <div className="plg-line">
            <span className="plg-name">{p.name}</span>
            <span className="plg-muted">{`from ${p.marketplace}`}</span>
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
          {p.description && <p className="plg-sub">{p.description}</p>}
        </>
      )}
    />
  );
}
