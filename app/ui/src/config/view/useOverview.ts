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
    const stamps = configStamps(folder).catch(() => null);
    Promise.all([stamps, configOverview(folder)])
      .then(
        ([s, next]) => {
          if (at !== seq.current) return;
          stamp.current = s;
          setOverview(next);
          setError(null);
          setReadAt(Date.now());
        },
        (e: unknown) => {
          if (at === seq.current) setError(errorText(e));
        },
      )
      .finally(() => {
        if (at !== seq.current) return;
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
