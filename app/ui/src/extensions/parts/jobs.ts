import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { type JobError, type JobEvent, onExtJob } from "../api";
import { type AnnounceFn, focusAfterDismiss, type Line, openPanelControl } from "./announce";

export type JobOutcome<T> = { ok: true; result: T } | { ok: false; error: JobError };

export type Jobs = {
  run<T>(start: () => Promise<string>): Promise<JobOutcome<T>>;
  toast(message: string, tone?: "info" | "error"): void;
};

export type Toast = {
  id: number;
  message: string;
  tone: "info" | "error";
  /** The control that had focus when the message arrived. */
  opener: HTMLElement | null;
  dismiss: () => void;
};

const INFO_MS = 6000;
const LINES_KEPT = 5;
// Kept so a job that ends before its start call returns is still seen.
const EARLY_LIMIT = 50;

const isJobError = (e: unknown): e is JobError =>
  typeof e === "object" &&
  e !== null &&
  typeof (e as JobError).code === "string" &&
  typeof (e as JobError).message === "string";

const asJobError = (e: unknown): JobError =>
  isJobError(e)
    ? { code: e.code, message: e.message }
    : { code: "failed", message: typeof e === "string" && e ? e : "Something went wrong" };

const outcome = <T>(e: JobEvent): JobOutcome<T> =>
  e.state === "done"
    ? { ok: true, result: e.result as T }
    : { ok: false, error: asJobError(e.error) };

const focused = () => {
  const el = document.activeElement;
  return el instanceof HTMLElement && el !== document.body ? el : null;
};

export function useJobs(): Jobs & {
  toasts: Toast[];
  lines: Line[];
  announce: AnnounceFn;
} {
  const waiting = useRef(new Map<string, (e: JobEvent) => void>());
  const early = useRef(new Map<string, JobEvent>());
  const nextId = useRef(0);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [lines, setLines] = useState<Line[]>([]);
  const nextLine = useRef(0);

  useEffect(
    () =>
      onExtJob((e) => {
        if (e.state !== "done" && e.state !== "failed") return;
        const settle = waiting.current.get(e.jobId);
        if (settle) {
          waiting.current.delete(e.jobId);
          settle(e);
          return;
        }
        early.current.set(e.jobId, e);
        if (early.current.size > EARLY_LIMIT) {
          const oldest = early.current.keys().next().value;
          if (oldest !== undefined) early.current.delete(oldest);
        }
      }),
    [],
  );

  const run = useCallback(async <T>(start: () => Promise<string>): Promise<JobOutcome<T>> => {
    let jobId: string;
    try {
      jobId = await start();
    } catch (e) {
      return { ok: false, error: asJobError(e) };
    }
    const seen = early.current.get(jobId);
    if (seen) {
      early.current.delete(jobId);
      return outcome<T>(seen);
    }
    return new Promise((resolve) => {
      waiting.current.set(jobId, (e) => resolve(outcome<T>(e)));
    });
  }, []);

  const say = useCallback((text: string, toast?: number) => {
    const line = { key: nextLine.current++, text, toast };
    const withdraw = () => setLines((all) => all.filter((l) => l !== line));
    setLines((all) => [...all, line].slice(-LINES_KEPT));
    setTimeout(withdraw, INFO_MS);
    return withdraw;
  }, []);
  const announce = useCallback((text: string) => say(text), [say]);

  const toast = useCallback(
    (message: string, tone: "info" | "error" = "info") => {
      const id = nextId.current++;
      const dismiss = () => {
        setToasts((all) => all.filter((t) => t.id !== id));
        setLines((all) => all.filter((l) => l.toast !== id));
      };
      const opener = focused();
      setToasts((all) => [...all, { id, message, tone, opener, dismiss }]);
      say(message, id);
      if (tone !== "info") return;
      setTimeout(() => {
        // A toast that fades under the keyboard must not drop focus to the page.
        const held = document.activeElement?.closest(`[data-toast="${id}"]`);
        dismiss();
        if (held) focusAfterDismiss(opener, () => openPanelControl(held));
      }, INFO_MS);
    },
    [say],
  );

  return useMemo(
    () => ({ run, toast, toasts, lines, announce }),
    [run, toast, toasts, lines, announce],
  );
}
