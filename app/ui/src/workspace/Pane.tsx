import type { ReactNode } from "react";
import { Icon } from "../ui/icons";
import type { Attention } from "./attention";
import type { Pane as PaneState, Tab } from "./store";
import { TabStrip } from "./TabStrip";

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
};

export function Pane(props: Props) {
  const { pane, index, tabs } = props;
  const name = `Pane ${index + 1}`;
  return (
    <section
      aria-label={name}
      className={props.focused ? "pane pane-focused" : "pane"}
      onMouseDown={props.onFocus}
      onFocusCapture={props.onFocus}
    >
      {(tabs.length > 0 || props.closable) && (
        <div className="pane-bar">
          {tabs.length > 0 && (
            <TabStrip
              label={`${name} tabs`}
              tabs={tabs}
              active={pane.active}
              unseen={props.unseen}
              attention={props.attention}
              onActivate={props.onActivate}
              onClose={props.onCloseTab}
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
          id={`panel-${t.id}`}
          role="tabpanel"
          aria-labelledby={`tab-${t.id}`}
          className="panel"
          hidden={pane.active !== t.id}
        >
          {props.renderPanel(t)}
        </div>
      ))}
    </section>
  );
}
