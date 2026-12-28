import { useCallback, useEffect, useRef, useState } from "react";

export const NOTICE_MS = 6000;

export const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function useNotice(): {
  notice: string | null;
  run: (call: () => Promise<unknown>) => void;
  show: (text: string) => void;
} {
  const [notice, setNotice] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const show = useCallback((text: string) => {
    clearTimeout(timer.current);
    setNotice(text);
    timer.current = setTimeout(() => setNotice(null), NOTICE_MS);
  }, []);
  const run = useCallback(
    (call: () => Promise<unknown>) => {
      call().catch((e: unknown) => show(messageOf(e)));
    },
    [show],
  );
  return { notice, run, show };
}
