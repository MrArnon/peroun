import { useEffect, useState } from "react";
import { type IndexStatus, indexStatus, onIndexUpdated } from "./api";
import { Icon } from "./ui/icons";

const POLL_MS = 400;

export function statusText(s: IndexStatus): string {
  if (s.indexing) return `Indexing ${s.filesDone}/${s.filesTotal}`;
  return `${s.sessions} ${s.sessions === 1 ? "session" : "sessions"}`;
}

type Props = {
  mode?: string | null;
  profile?: string;
  needYou?: number;
  onShowNeedYou?: () => void;
};

export function StatusBar({ mode, profile, needYou = 0, onShowNeedYou }: Props) {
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
    <footer className="status-bar">
      <span role="status" aria-live="polite">
        {status ? statusText(status) : ""}
        {status?.lastError ? (
          <span className="status-error" title={status.lastError}>
            {" "}
            · {status.lastError}
          </span>
        ) : null}
        {needYou > 0 ? <span className="visually-hidden">{` · ${needYou} need you`}</span> : null}
      </span>
      {needYou > 0 && (
        <button
          type="button"
          className="status-attention"
          title="Show the first session that needs you"
          onClick={onShowNeedYou}
        >
          <Icon name="warning" />
          {`${needYou} need you`}
        </button>
      )}
      <span className="status-end">
        {mode ? <span>{`Mode: ${mode}`}</span> : null}
        {profile ? <span title="Profile">{profile}</span> : null}
      </span>
    </footer>
  );
}
