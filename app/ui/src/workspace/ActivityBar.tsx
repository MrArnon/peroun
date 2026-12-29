import { useSyncExternalStore } from "react";
import { MCP_NAMES_SHOWN } from "../releaseLimits";
import { Icon } from "../ui/icons";
import { problems, request, subscribe } from "./mcpWatch";

export type View = "sessions" | "files" | "search" | "extensions" | "config" | "settings";

export const VIEW_TITLE: Record<View, string> = {
  sessions: "Sessions",
  files: "Files",
  search: "Search",
  extensions: "Plugins and MCP",
  config: "Agent configuration",
  settings: "Settings",
};

// Inline so the marker shows before the manager's own styles load.
const MARKER = {
  position: "absolute",
  top: 7,
  right: 9,
  width: 8,
  height: 8,
  borderRadius: "50%",
  background: "var(--danger-bg)",
  boxShadow: "0 0 0 2px var(--surface-2-bg)",
} as const;

type Props = { active: View | null; onSelect: (view: View) => void; problems?: number };

const TITLE = VIEW_TITLE.extensions;

const marked = () => {
  const list = problems();
  if (!list.length) return TITLE;
  const more = list.length - MCP_NAMES_SHOWN;
  const named = list.slice(0, MCP_NAMES_SHOWN).map(({ name, status, sessions: { length } }) => {
    const what = status === "failed" ? "failed" : "needs sign-in";
    return `${name} ${what} in ${length} session${length > 1 ? "s" : ""}`;
  });
  return `${TITLE}: ${named.join(", ")}${more > 0 ? `, and ${more} more` : ""}`;
};

export function ActivityBar({ active, onSelect }: Props) {
  const marker = useSyncExternalStore(subscribe, marked);
  const item = (view: View) => {
    const shown = view === "extensions" && marker !== TITLE;
    const name = view === "extensions" ? marker : VIEW_TITLE[view];
    return (
      <button
        type="button"
        className="activity-item"
        aria-label={name}
        aria-pressed={active === view}
        title={name}
        style={shown ? { position: "relative" } : undefined}
        onClick={() => {
          if (shown && active !== view) request.mcp = true;
          onSelect(view);
        }}
      >
        <Icon name={view} />
        {shown && <span style={MARKER} aria-hidden="true" />}
      </button>
    );
  };
  return (
    <nav className="activity-bar" aria-label="Activity">
      {item("sessions")}
      {item("files")}
      {item("search")}
      {item("extensions")}
      {item("config")}
      <div className="activity-end">{item("settings")}</div>
    </nav>
  );
}
