import { Icon } from "../ui/icons";

export type View = "sessions" | "settings";

export const VIEW_TITLE: Record<View, string> = { sessions: "Sessions", settings: "Settings" };

type Props = { active: View | null; onSelect: (view: View) => void };

export function ActivityBar({ active, onSelect }: Props) {
  const item = (view: View) => (
    <button
      type="button"
      className="activity-item"
      aria-label={VIEW_TITLE[view]}
      aria-pressed={active === view}
      title={VIEW_TITLE[view]}
      onClick={() => onSelect(view)}
    >
      <Icon name={view} />
    </button>
  );
  return (
    <nav className="activity-bar" aria-label="Activity">
      {item("sessions")}
      <div className="activity-end">{item("settings")}</div>
    </nav>
  );
}
