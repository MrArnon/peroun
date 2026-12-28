import { useEffect, useRef, useState } from "react";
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

export function ReviewBar({ count, tooLong, sessions, onSend, onCopy, onClear }: Props) {
  const [listed, setListed] = useState<ReviewSession[] | null>(null);
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (listed) menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }, [listed]);
  const why = tooLong ? REVIEW_TOO_LONG : undefined;
  const pick = (f: () => void) => () => {
    setListed(null);
    f();
  };
  return (
    <div role="toolbar" aria-label="Review" className="review-bar">
      <span>{count === 1 ? "1 comment" : `${count} comments`}</span>{" "}
      <span className="review-send">
        <button
          type="button"
          aria-haspopup="menu"
          aria-expanded={listed != null}
          disabled={tooLong}
          title={why}
          onClick={() => setListed(listed ? null : sessions())}
        >
          Send to session <span aria-hidden="true">▾</span>
        </button>
        {listed ? (
          <div
            ref={menu}
            role="menu"
            className="review-menu"
            onKeyDown={(e) => e.key === "Escape" && setListed(null)}
          >
            {listed.length === 0 ? <p>{NO_FOLDER_SESSION}</p> : null}
            {listed.map((s) => (
              <button key={s.key} type="button" role="menuitem" onClick={pick(() => onSend(s))}>
                {s.title} <span className="review-agent">{s.agentName}</span>
              </button>
            ))}
            {listed.length === 0 ? (
              <button type="button" role="menuitem" onClick={pick(onCopy)}>
                Copy
              </button>
            ) : null}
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
