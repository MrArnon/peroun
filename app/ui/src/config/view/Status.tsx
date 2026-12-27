import { useEffect, useState } from "react";

const MINUTE = 60_000;

function ago(ms: number) {
  const min = Math.floor(ms / MINUTE);
  if (min < 1) return "Read just now";
  if (min < 60) return `Read ${min} min ago`;
  return `Read ${Math.floor(min / 60)} h ago`;
}

type Props = { reading: boolean; error: string | null; readAt: number | null; onRefresh(): void };

export function Status({ reading, error, readAt, onRefresh }: Props) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (readAt === null) return;
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      const t = Date.now();
      setNow(t);
      timer = setTimeout(tick, MINUTE - ((t - readAt) % MINUTE));
    };
    tick();
    return () => clearTimeout(timer);
  }, [readAt]);

  const line = reading
    ? "Reading…"
    : error !== null
      ? error
      : readAt !== null
        ? ago(Math.max(0, now - readAt))
        : "";
  return (
    <div className="cfg-status">
      <span role="status" className={error !== null && !reading ? "cfg-error" : undefined}>
        {line}
      </span>
      <button type="button" className="cfg-button" onClick={onRefresh}>
        Refresh
      </button>
    </div>
  );
}
