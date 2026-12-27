import { useCallback, useEffect, useRef, useState } from "react";
import { configOverview, configStamps } from "../configApi";
import { STAMP_POLL_MS } from "../limits";
import type { ConfigOverview } from "../types";
import { errorText } from "./text";

export type OverviewState = {
  overview: ConfigOverview | null;
  reading: boolean;
  error: string | null;
  readAt: number | null;
  read(): void;
};

function useDocumentShown() {
  const [shown, setShown] = useState(() => !document.hidden);
  useEffect(() => {
    const on = () => setShown(!document.hidden);
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return shown;
}

export function useOverview(folder: string | null, visible: boolean): OverviewState {
  const [overview, setOverview] = useState<ConfigOverview | null>(null);
  const [reading, setReading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [readAt, setReadAt] = useState<number | null>(null);
  const seq = useRef(0);
  const busy = useRef(false);
  const stamp = useRef<string | null>(null);
  const docShown = useDocumentShown();

  const read = useCallback(() => {
    const at = ++seq.current;
    busy.current = true;
    setReading(true);
    // The stamp is taken first, so a write during the read shows as a change at the next poll.
    const stamps = configStamps(folder).catch(() => null);
    const answer = stamps.then(() =>
      configOverview(folder).then(
        (value) => ({ value, error: null }),
        (e: unknown) => ({ value: null, error: errorText(e) }),
      ),
    );
    Promise.all([stamps, answer]).then(([s, { value, error: failed }]) => {
      if (at !== seq.current) return;
      stamp.current = s;
      if (value === null) {
        setError(failed);
      } else {
        setOverview(value);
        setError(null);
        setReadAt(Date.now());
      }
      busy.current = false;
      setReading(false);
    });
  }, [folder]);

  useEffect(() => {
    read();
  }, [read]);

  useEffect(() => {
    if (!visible || !docShown) return;
    let alive = true;
    const timer = setInterval(() => {
      if (busy.current) return;
      configStamps(folder).then(
        (s) => {
          if (alive && !busy.current && s !== stamp.current) read();
        },
        () => {},
      );
    }, STAMP_POLL_MS);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [visible, docShown, folder, read]);

  return { overview, reading, error, readAt, read };
}
