import { useCallback, useEffect, useRef, useState } from "react";
import type { FileStamp } from "../api";
import { viewerStat } from "./viewerApi";

export const STAMP_EVERY_MS = 2000;

const same = (a: FileStamp, b: FileStamp) => a.bytes === b.bytes && a.modifiedMs === b.modifiedMs;

export function useStamp(
  id: string | null,
  visible: boolean,
): { reloadKey: number; gone: boolean; bump: () => void } {
  const [reloadKey, setReloadKey] = useState(0);
  const [gone, setGone] = useState(false);
  const last = useRef<{ id: string | null; stamp: FileStamp | null; gone: boolean }>({
    id: null,
    stamp: null,
    gone: false,
  });
  const check = useRef<() => void>(() => {});

  const bump = useCallback(() => {
    setReloadKey((k) => k + 1);
    check.current();
  }, []);

  useEffect(() => {
    if (last.current.id !== id) {
      last.current = { id, stamp: null, gone: false };
      setGone(false);
    }
    check.current = () => {};
    if (!id || !visible) return;
    let live = true;
    let busy = false;
    check.current = () => {
      if (busy) return;
      busy = true;
      viewerStat(id)
        .then((stamp) => {
          if (!live) return;
          const seen = last.current;
          if (!stamp) {
            seen.gone = true;
            setGone(true);
            return;
          }
          if (seen.gone || (seen.stamp && !same(seen.stamp, stamp))) setReloadKey((k) => k + 1);
          seen.stamp = stamp;
          seen.gone = false;
          setGone(false);
        })
        .catch(() => {})
        .finally(() => {
          busy = false;
        });
    };
    check.current();
    const timer = setInterval(() => check.current(), STAMP_EVERY_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [id, visible]);

  return { reloadKey, gone, bump };
}
