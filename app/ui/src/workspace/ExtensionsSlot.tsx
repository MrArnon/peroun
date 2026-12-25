import { Component, createContext, lazy, type ReactNode, Suspense, useState } from "react";
import type { ExtensionsViewProps } from "../extensions/ExtensionsView";

/** Whether the manager's view is on screen; panels pause their work while it is not. */
export const ExtensionsShown = createContext(true);

const load = () => import("../extensions/ExtensionsView");
const ExtensionsView = lazy(load);

type GuardProps = { onRetry: () => void; children: ReactNode };

// A failure inside the manager must not take the chats down with it.
class Guard extends Component<GuardProps, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="ext-failed" role="alert">
        <p>Plugins and MCP could not load.</p>
        <button
          type="button"
          className="dialog-button"
          onClick={() => {
            this.props.onRetry();
            this.setState({ failed: false });
          }}
        >
          Try again
        </button>
      </div>
    );
  }
}

export function ExtensionsSlot(props: ExtensionsViewProps) {
  // A failed import stays failed in its lazy wrapper, so a retry loads through a new one.
  const [View, setView] = useState(() => ExtensionsView);
  return (
    <Guard onRetry={() => setView(() => lazy(load))}>
      <Suspense fallback={<p role="status">Loading…</p>}>
        <View {...props} />
      </Suspense>
    </Guard>
  );
}
