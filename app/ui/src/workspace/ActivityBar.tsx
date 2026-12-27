import { Icon } from "../ui/icons";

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

const named = (view: View, problems: number) =>
  problems > 0
    ? `${VIEW_TITLE[view]}, ${problems} ${problems === 1 ? "problem" : "problems"}`
    : VIEW_TITLE[view];

export function ActivityBar({ active, onSelect, problems = 0 }: Props) {
  const item = (view: View, count = 0) => (
    <button
      type="button"
      className="activity-item"
      aria-label={named(view, count)}
      aria-pressed={active === view}
      title={named(view, count)}
      style={count > 0 ? { position: "relative" } : undefined}
      onClick={() => onSelect(view)}
    >
      <Icon name={view} />
      {count > 0 && <span style={MARKER} aria-hidden="true" />}
    </button>
  );
  return (
    <nav className="activity-bar" aria-label="Activity">
      {item("sessions")}
      {item("files")}
      {item("search")}
      {item("extensions", problems)}
      {item("config")}
      <div className="activity-end">{item("settings")}</div>
    </nav>
  );
}
