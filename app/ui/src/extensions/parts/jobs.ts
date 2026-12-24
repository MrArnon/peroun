import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { type JobError, type JobEvent, onExtJob } from "../api";

export type JobOutcome<T> = { ok: true; result: T } | { ok: false; error: JobError };

export type Jobs = {
  run<T>(start: () => Promise<string>): Promise<JobOutcome<T>>;
  toast(message: string, tone?: "info" | "error"): void;
};

export type Toast = {
  id: number;
  message: string;
  tone: "info" | "error";
  dismiss: () => void;
};

const INFO_MS = 6000;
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

export function useJobs(): Jobs & { toasts: Toast[] } {
  const waiting = useRef(new Map<string, (e: JobEvent) => void>());
  const early = useRef(new Map<string, JobEvent>());
  const nextId = useRef(0);
  const [toasts, setToasts] = useState<Toast[]>([]);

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

  const toast = useCallback((message: string, tone: "info" | "error" = "info") => {
    const id = nextId.current++;
    const dismiss = () => setToasts((all) => all.filter((t) => t.id !== id));
    setToasts((all) => [...all, { id, message, tone, dismiss }]);
    if (tone === "info") setTimeout(dismiss, INFO_MS);
  }, []);

  return useMemo(() => ({ run, toast, toasts }), [run, toast, toasts]);
}
