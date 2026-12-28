import type { MouseEvent, ReactNode } from "react";
import type { ViewerFile } from "../api";
import { Icon } from "../ui/icons";
import type { Attention } from "./attention";
import { PaneDropTarget } from "./drop/PaneDrop";
import { domId, type Pane as PaneState, type Tab } from "./store";
import { TabStrip } from "./TabStrip";
import type { DropTarget } from "./tabDrag";
import "./tab-drag.css";

type Props = {
  pane: PaneState;
  index: number;
  focused: boolean;
  closable: boolean;
  tabs: Tab[];
  unseen: ReadonlySet<string>;
  attention: Readonly<Record<string, Attention>>;
  empty: ReactNode;
  renderPanel: (tab: Tab) => ReactNode;
  onFocus: () => void;
  onClosePane: () => void;
  onDismissError: () => void;
  onActivate: (tabId: string) => void;
  onCloseTab: (tab: Tab) => void;
  dragging?: string | null;
  /** Where a dragged tab would land, when that is in this pane. */
  drop?: DropTarget | null;
  /** Height of the tab bar, where body markers start. */
  dropTop?: number;
  onTabMouseDown?: (tabId: string, e: MouseEvent) => void;
  onMoveTab?: (tabId: string, by: -1 | 1) => void;
  onOpenDropped?: (files: ViewerFile[], paneId: string) => void;
};

function BodyMarker({ drop, top }: { drop: DropTarget; top: number }) {
  const kind = drop.kind === "edge" ? `edge-${drop.side}` : drop.kind;
  return (
    <div
      className={`pane-drop-marker pane-drop-${kind}`}
      data-drop-marker={kind}
      aria-hidden="true"
      style={{ top }}
    />
  );
}

export function Pane(props: Props) {
  const { pane, index, tabs, drop = null } = props;
  const name = `Pane ${index + 1}`;
  const dropIndex = drop?.kind === "tab" ? drop.index : null;
  return (
    <section
      data-pane-id={pane.id}
      aria-label={name}
      className={props.focused ? "pane pane-focused" : "pane"}
      // Placed here, not by the grid, so a pane never falls into a divider's column.
      style={{ gridColumn: 2 * index + 1, gridRow: 1 }}
      onMouseDown={props.onFocus}
      onFocusCapture={props.onFocus}
    >
      {(tabs.length > 0 || props.closable) && (
        <div className="pane-bar" data-pane-bar>
          {tabs.length === 0 && dropIndex !== null && (
            <span className="tab-drop-marker" data-drop-marker="tab" aria-hidden="true" />
          )}
          {tabs.length > 0 && (
            <TabStrip
              label={`${name} tabs`}
              tabs={tabs}
              active={pane.active}
              unseen={props.unseen}
              attention={props.attention}
              onActivate={props.onActivate}
              onClose={props.onCloseTab}
              dragging={props.dragging}
              dropIndex={dropIndex}
              onTabMouseDown={props.onTabMouseDown}
              onMoveTab={props.onMoveTab}
            />
          )}
          {props.closable && (
            <button
              type="button"
              className="pane-close icon-button"
              aria-label={`Close pane ${index + 1}`}
              title={`Close pane ${index + 1}`}
              onClick={props.onClosePane}
            >
              <Icon name="close" />
            </button>
          )}
        </div>
      )}
      {pane.error && (
        <p role="alert" className="pane-error">
          {pane.error}{" "}
          <button type="button" onClick={props.onDismissError}>
            Dismiss
          </button>
        </p>
      )}
      {pane.active === null && props.empty}
      {tabs.map((t) => (
        <div
          key={t.id}
          id={`panel-${domId(t.id)}`}
          role="tabpanel"
          aria-labelledby={`tab-${domId(t.id)}`}
          className="panel"
          hidden={pane.active !== t.id}
        >
          {props.renderPanel(t)}
        </div>
      ))}
      {drop && drop.kind !== "tab" && <BodyMarker drop={drop} top={props.dropTop ?? 0} />}
      <PaneDropTarget paneId={`${pane.id}`} onOpen={props.onOpenDropped ?? (() => {})} />
    </section>
  );
}
