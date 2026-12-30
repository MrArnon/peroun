import { type JSX, useEffect, useRef, useState } from "react";
import { NOTICE_MS } from "../../releaseLimits";
import { addNotices, noticeTitle, STATE_WORD } from "./notices";
import type { ShownAsk } from "./signal";
import "./toast.css";

// A title that already says the state (a terminal's "… needs you") gets no state word after it.
const SAID: Record<ShownAsk["state"], RegExp> = {
  needsYou: / needs you(?:r input)?$/,
  finished: / finished$/,
  failed: / failed$/,
};

function Notice(props: {
  ask: ShownAsk;
  onShow: (key: string) => void;
  onClose: (el?: HTMLElement | null) => void;
}) {
  const { ask } = props;
  const root = useRef<HTMLDivElement>(null);
  const title = noticeTitle(ask.title);
  const close = useRef(props.onClose);
  close.current = props.onClose;
  const left = useRef(NOTICE_MS);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const paused = hovered || focused;
  useEffect(() => {
    if (paused) return;
    const start = Date.now();
    const timer = setTimeout(() => close.current(), left.current);
    return () => {
      clearTimeout(timer);
      left.current -= Date.now() - start;
    };
  }, [paused]);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: hover or focus anywhere on the notice holds it
    <div
      ref={root}
      className="notice"
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
      onFocus={() => setFocused(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setFocused(false);
      }}
    >
      <p className="notice-text">
        <strong>{title}</strong>
        {ask.plain || SAID[ask.state].test(title) ? null : ` ${STATE_WORD[ask.state]}`}
      </p>
      {ask.sessionKey !== "" && (
        <button
          type="button"
          className="dialog-button"
          aria-label={`Show ${title}`}
          onClick={() => {
            props.onShow(ask.sessionKey);
            props.onClose(root.current);
          }}
        >
          Show
        </button>
      )}
      <button
        type="button"
        className="notice-close"
        aria-label={`Dismiss ${title}`}
        onClick={() => props.onClose(root.current)}
      >
        ×
      </button>
    </div>
  );
}

export default function NoticeSlot(props: {
  asks: ShownAsk[];
  onShow: (sessionKey: string) => void;
}): JSX.Element | null {
  const [list, setList] = useState<ShownAsk[]>([]);
  const lastSeq = useRef(0);
  const before = useRef<HTMLElement | null>(null);
  const close = (seq: number, el?: HTMLElement | null) => {
    if (el?.contains(document.activeElement)) {
      const next = (el.nextElementSibling ?? el.previousElementSibling)?.querySelector("button");
      (next ?? before.current)?.focus();
    }
    setList((l) => l.filter((n) => n.seq !== seq));
  };
  useEffect(() => {
    const fresh = props.asks.filter((a) => a.seq > lastSeq.current);
    if (fresh.length === 0) return;
    lastSeq.current = Math.max(...fresh.map((a) => a.seq));
    setList((l) => addNotices(l, fresh));
  }, [props.asks]);
  return (
    <div
      className="notices"
      role="status"
      onFocus={(e) => {
        const from = e.relatedTarget;
        if (from instanceof HTMLElement && !e.currentTarget.contains(from)) before.current = from;
      }}
    >
      {list.map((a) => (
        <Notice key={a.seq} ask={a} onShow={props.onShow} onClose={(el) => close(a.seq, el)} />
      ))}
    </div>
  );
}
