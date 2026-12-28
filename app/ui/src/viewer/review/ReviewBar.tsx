import {
  type KeyboardEvent,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { ReviewSession } from "../openFile";
import { NO_FOLDER_SESSION, REVIEW_TOO_LONG } from "./limits";

type Props = {
  count: number;
  tooLong: boolean;
  sessions: () => ReviewSession[];
  onSend: (session: ReviewSession) => void;
  onCopy: () => void;
  onClear: () => void;
};

// null: Copy, offered when no session works in the folder
type Item = { session: ReviewSession | null };

// The menu pattern: arrows, Home and End move; Escape, Tab and a press outside close it.
function useMenu(
  count: number,
  onChoose: (i: number) => void,
  area: RefObject<HTMLElement | null>,
) {
  const [at, setAt] = useState<number | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const menuId = useId();
  const open = at !== null;
  useLayoutEffect(() => {
    if (at !== null) menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]')[at]?.focus();
  }, [at]);
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => {
      if (!area.current?.contains(e.target as Node)) setAt(null);
    };
    document.addEventListener("pointerdown", outside);
    return () => document.removeEventListener("pointerdown", outside);
  }, [open, area]);
  const close = () => {
    setAt(null);
    button.current?.focus();
  };
  const choose = (i: number) => {
    close();
    onChoose(i);
  };
  const onMenuKey = (e: KeyboardEvent) => {
    if (at === null) return;
    const last = count - 1;
    if (e.key === "ArrowDown") setAt(at === last ? 0 : at + 1);
    else if (e.key === "ArrowUp") setAt(at === 0 ? last : at - 1);
    else if (e.key === "Home") setAt(0);
    else if (e.key === "End") setAt(last);
    else if (e.key === "Escape") close();
    else if (e.key === "Tab") {
      // Tab goes on from the button, Shift+Tab stops on it.
      close();
      if (e.shiftKey) e.preventDefault();
      return;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return { open, setAt, button, menu, menuId, dismiss: () => setAt(null), choose, onMenuKey };
}

export function ReviewBar({ count, tooLong, sessions, onSend, onCopy, onClear }: Props) {
  const [listed, setListed] = useState<ReviewSession[]>([]);
  const area = useRef<HTMLSpanElement>(null);
  const items = useMemo<Item[]>(
    () => (listed.length > 0 ? listed.map((session) => ({ session })) : [{ session: null }]),
    [listed],
  );
  const m = useMenu(
    items.length,
    (i) => {
      const session = items[i]?.session;
      if (session) onSend(session);
      else onCopy();
    },
    area,
  );
  const why = tooLong ? REVIEW_TOO_LONG : undefined;
  const open = (at: "first" | "last") => {
    const now = sessions();
    setListed(now);
    m.setAt(at === "first" ? 0 : Math.max(now.length - 1, 0));
  };
  const onButtonKey = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    open(e.key === "ArrowDown" ? "first" : "last");
  };
  return (
    <div role="toolbar" aria-label="Review" className="review-bar">
      <span>{count === 1 ? "1 comment" : `${count} comments`}</span>{" "}
      <span ref={area} className="review-send">
        <button
          ref={m.button}
          type="button"
          aria-haspopup="menu"
          aria-expanded={m.open}
          aria-controls={m.open ? m.menuId : undefined}
          disabled={tooLong}
          title={why}
          onClick={() => (m.open ? m.dismiss() : open("first"))}
          onKeyDown={onButtonKey}
        >
          Send to session <span aria-hidden="true">▾</span>
        </button>
        {m.open ? (
          <div className="review-menu">
            {listed.length === 0 ? <p>{NO_FOLDER_SESSION}</p> : null}
            <div
              ref={m.menu}
              id={m.menuId}
              role="menu"
              aria-label="Send to session"
              className="review-items"
              onKeyDown={m.onMenuKey}
            >
              {items.map((item, i) => (
                <button
                  key={item.session?.key ?? ""}
                  type="button"
                  role="menuitem"
                  tabIndex={-1}
                  onClick={() => m.choose(i)}
                >
                  {item.session ? (
                    <>
                      {item.session.title}{" "}
                      <span className="review-agent">{item.session.agentName}</span>
                    </>
                  ) : (
                    "Copy"
                  )}
                </button>
              ))}
            </div>
          </div>
        ) : null}
      </span>
      <button type="button" disabled={tooLong} title={why} onClick={onCopy}>
        Copy
      </button>
      <button type="button" onClick={onClear}>
        Clear
      </button>
      {tooLong ? <span>{REVIEW_TOO_LONG}</span> : null}
    </div>
  );
}
