import { useEffect, useState } from "react";

const MINUTE = 60_000;

function ago(ms: number) {
  const min = Math.floor(ms / MINUTE);
  if (min < 1) return "Read just now";
  if (min < 60) return `Read ${min} min ago`;
  return `Read ${Math.floor(min / 60)} h ago`;
}

type Props = { reading: boolean; error: string | null; readAt: number | null; onRefresh(): void };

// A refresh the owner asked for: waiting for its read, reading, then the readAt it ended on.
type Asked = "waiting" | "reading" | number | null;

export function Status({ reading, error, readAt, onRefresh }: Props) {
  const [now, setNow] = useState(() => Date.now());
  const [asked, setAsked] = useState<Asked>(null);
  useEffect(() => {
    if (reading && asked === "waiting") setAsked("reading");
    else if (!reading && asked === "reading") setAsked(readAt ?? -1);
  }, [reading, readAt, asked]);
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
  // Polls re-read and the age ticks, so only errors and asked refreshes are announced.
  const failed = error !== null && !reading;
  const announced =
    failed || asked === "waiting" || asked === "reading" || (asked === readAt && line === ago(0));
  const tone = failed ? "cfg-error" : undefined;
  return (
    <div className="cfg-status">
      <span role="status" className={tone}>
        {announced ? line : ""}
      </span>
      {!announced && <span className={tone}>{line}</span>}
      <button
        type="button"
        className="cfg-button"
        onClick={() => {
          setAsked("waiting");
          onRefresh();
        }}
      >
        Refresh
      </button>
    </div>
  );
}
