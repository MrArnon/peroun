import { useSyncExternalStore } from "react";
import type { Interrupted } from "../agent-types";
import { interruptedList } from "../api";

export type InterruptedMarkProps = {
  agentId: string;
  folder: string;
  agentSessionId: string;
  id: string;
};

export type Key = Omit<InterruptedMarkProps, "id">;

// This window's records: none until the list is first asked, empty while it is asked.
let records: Interrupted[] | undefined;
const told = new Set<() => void>();

/** Replaces this window's records and tells every mark and line. */
export function setInterrupted(f: (r?: Interrupted[]) => Interrupted[] | undefined): void {
  records = f(records);
  for (const t of told) t();
}

export const same = (r: Key, k: Key) =>
  r.agentId === k.agentId && r.folder === k.folder && r.agentSessionId === k.agentSessionId;

const watch = (f: () => void) => {
  told.add(f);
  if (!records) {
    records = [];
    Promise.resolve()
      .then(() => interruptedList())
      .then(
        (r) => setInterrupted(() => r ?? []),
        () => {},
      );
  }
  return () => {
    told.delete(f);
  };
};

/** The record as this window holds it now, without asking for the list. */
export const interruptedRecord = (k: Key) => records?.find((r) => same(r, k));

export const subscribeInterrupted = (f: () => void) => {
  told.add(f);
  return () => {
    told.delete(f);
  };
};

/** This window's record for one listed session; the list is asked once per window. */
export const useInterrupted = (k: Key): Interrupted | undefined =>
  useSyncExternalStore(watch, () => records)?.find((r) => same(r, k));

export function InterruptedMark({ id, ...k }: InterruptedMarkProps) {
  return useInterrupted(k) ? (
    <span id={id} className="interrupted-mark">
      Interrupted
    </span>
  ) : null;
}
