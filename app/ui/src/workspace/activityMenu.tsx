// The activity bar's checklist of the buttons it shows.
import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { ContextMenu } from "../explorer/ContextMenu";
import "../explorer/explorer.css";
import { type MenuAt, VIEW_TITLE, type View } from "./ActivityBar";
import { HIDEABLE, setActivityHidden } from "./activityPrefs";
import { problems } from "./mcpWatch";

const NOTE_MS = 8000;
const LABEL = "Activity bar buttons";

type Props = { at: MenuAt | null; hidden: readonly View[]; close: (none: null) => void };

export default function ActivityMenu({ at, hidden, close }: Props) {
  const [note, setNote] = useState<{ x: number; y: number } | null>(null);
  const box = at?.x === undefined ? at?.back?.getBoundingClientRect() : undefined;
  const y = at?.y ?? box?.top ?? 0;
  // Low on the bar the menu would pass the window's bottom; it is lifted to fit.
  const [fit, setFit] = useState<{ at: MenuAt; top: number } | null>(null);
  useLayoutEffect(() => {
    const menu = at && document.querySelector(`[role="menu"][aria-label="${LABEL}"]`);
    if (menu)
      setFit({ at, top: Math.min(y, innerHeight - menu.getBoundingClientRect().height - 4) });
  }, [at, y]);
  const place = { x: at?.x ?? box?.right ?? 0, y: fit?.at === at ? fit.top : y };
  const onClose = useCallback(
    (refocus: boolean) => {
      if (refocus && at?.back instanceof HTMLElement) at.back.focus();
      close(null);
    },
    [at, close],
  );

  useEffect(() => {
    if (!note) return;
    const t = setTimeout(() => setNote(null), NOTE_MS);
    return () => clearTimeout(t);
  }, [note]);

  const flip = (view: View) => {
    const next = hidden.includes(view) ? hidden.filter((v) => v !== view) : [...hidden, view];
    if (!setActivityHidden(next)) setNote(place);
  };

  return (
    <>
      {at && (
        <ContextMenu
          label={LABEL}
          at={place}
          choices={[...HIDEABLE, "settings" as const].map((view) => {
            const off = hidden.includes(view);
            return {
              key: view,
              label: VIEW_TITLE[view],
              kind: "checkbox",
              checked: !off,
              run: () => flip(view),
              hint:
                off && view === "extensions" && problems().length
                  ? "Shown while it has a problem"
                  : undefined,
              disabled: view === "settings" ? "Settings always stays" : undefined,
            };
          })}
          onClose={onClose}
        />
      )}
      {note && (
        <p
          role="status"
          aria-live="polite"
          className="explorer-menu"
          style={{ left: note.x, top: note.y, margin: 0 }}
        >
          Peroun could not save this choice.
        </p>
      )}
    </>
  );
}
