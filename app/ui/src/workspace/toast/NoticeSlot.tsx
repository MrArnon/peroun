import { type JSX, useEffect, useRef, useState } from "react";
import { NOTICE_MS } from "../../releaseLimits";
import { addNotices, noticeTitle, STATE_WORD } from "./notices";
import type { ShownAsk } from "./signal";
import "./toast.css";

function Notice(props: { ask: ShownAsk; onShow: (key: string) => void; onClose: () => void }) {
  const { ask } = props;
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
      className="notice"
      onPointerEnter={() => setHovered(true)}
      onPointerLeave={() => setHovered(false)}
      onFocus={() => setFocused(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setFocused(false);
      }}
    >
      <p className="notice-text">
        <strong>{noticeTitle(ask.title)}</strong> {STATE_WORD[ask.state]}
      </p>
      {ask.sessionKey !== "" && (
        <button
          type="button"
          className="dialog-button"
          onClick={() => {
            props.onShow(ask.sessionKey);
            props.onClose();
          }}
        >
          Show
        </button>
      )}
      <button type="button" className="notice-close" aria-label="Dismiss" onClick={props.onClose}>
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
  useEffect(() => {
    const fresh = props.asks.filter((a) => a.seq > lastSeq.current);
    if (fresh.length === 0) return;
    lastSeq.current = Math.max(...fresh.map((a) => a.seq));
    setList((l) => addNotices(l, fresh));
  }, [props.asks]);
  return (
    <div className="notices" role="status">
      {list.map((a) => (
        <Notice
          key={a.seq}
          ask={a}
          onShow={props.onShow}
          onClose={() => setList((l) => l.filter((n) => n.seq !== a.seq))}
        />
      ))}
    </div>
  );
}
