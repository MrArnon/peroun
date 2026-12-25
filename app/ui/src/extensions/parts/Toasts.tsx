import { Icon } from "../../ui/icons";
import { focusAfterDismiss, openPanelControl } from "./announce";
import type { Toast } from "./jobs";

// The shared live region speaks for these; the stack itself stays quiet.
export function Toasts({ toasts }: { toasts: Toast[] }) {
  const dismiss = (t: Toast, button: HTMLButtonElement) => {
    t.dismiss();
    focusAfterDismiss(t.opener, () => openPanelControl(button));
  };
  return (
    <div className="ext-toasts" role="status" aria-live="off">
      {toasts.map((t) => (
        <div key={t.id} className="ext-toast" data-tone={t.tone} data-toast={t.id}>
          <span className="ext-toast-text">{t.message}</span>
          <button
            type="button"
            className="ext-icon-button"
            aria-label="Dismiss"
            onClick={(e) => dismiss(t, e.currentTarget)}
          >
            <Icon name="close" />
          </button>
        </div>
      ))}
    </div>
  );
}
