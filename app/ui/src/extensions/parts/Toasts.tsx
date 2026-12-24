import { Icon } from "../../ui/icons";
import type { Toast } from "./jobs";

export function Toasts({ toasts }: { toasts: Toast[] }) {
  return (
    <div className="ext-toasts" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className="ext-toast" data-tone={t.tone}>
          <span className="ext-toast-text">{t.message}</span>
          <button
            type="button"
            className="ext-icon-button"
            aria-label="Dismiss"
            onClick={t.dismiss}
          >
            <Icon name="close" />
          </button>
        </div>
      ))}
    </div>
  );
}
