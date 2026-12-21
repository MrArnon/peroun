import { useEffect, useState } from "react";
import { type IndexStatus, indexStatus, onIndexUpdated } from "./api";

const POLL_MS = 400;

export function statusText(s: IndexStatus): string {
  if (s.indexing) return `Indexing ${s.filesDone}/${s.filesTotal}`;
  return `${s.filesTotal} ${s.filesTotal === 1 ? "session" : "sessions"}`;
}

export function StatusBar() {
  const [status, setStatus] = useState<IndexStatus | null>(null);
  const indexing = status?.indexing ?? false;

  useEffect(() => {
    let alive = true;
    const refresh = () => {
      indexStatus()
        .then((s) => alive && setStatus(s))
        .catch(() => {});
    };
    refresh();
    const off = onIndexUpdated(refresh);
    const timer = indexing ? setInterval(refresh, POLL_MS) : null;
    return () => {
      alive = false;
      off();
      if (timer) clearInterval(timer);
    };
  }, [indexing]);

  return (
    <div className="status-bar" role="status">
      {status ? statusText(status) : ""}
      {status?.lastError ? (
        <span className="status-error" title={status.lastError}>
          {" "}
          · {status.lastError}
        </span>
      ) : null}
    </div>
  );
}
