import { useEffect, useReducer } from "react";
import type { Interrupted } from "../agent-types";
import { interruptedDismiss, interruptedList } from "../api";

export type InterruptedMarkProps = {
  agentId: string;
  folder: string;
  agentSessionId: string;
  id: string;
};

type Key = Omit<InterruptedMarkProps, "id">;

let asked = false;
let records: Interrupted[] = [];
const told = new Set<() => void>();
const tell = () => {
  for (const f of told) f();
};
const same = (r: Key, k: Key) =>
  r.agentId === k.agentId && r.folder === k.folder && r.agentSessionId === k.agentSessionId;

/** This window's record for one listed session; the list is asked once per window. */
export function useInterrupted(k: Key): Interrupted | undefined {
  const [, bump] = useReducer((n: number) => n + 1, 0);
  useEffect(() => {
    told.add(bump);
    if (!asked) {
      asked = true;
      interruptedList().then(
        (r) => {
          records = r;
          tell();
        },
        () => {},
      );
    }
    return () => {
      told.delete(bump);
    };
  }, []);
  return records.find((r) => same(r, k));
}

export function dismissInterrupted(k: Key): void {
  records = records.filter((r) => !same(r, k));
  tell();
  void interruptedDismiss(k.agentId, k.folder, k.agentSessionId).catch(() => {});
}

/** A new window's start, for the demo that shows several in one page. */
export function forgetInterrupted(): void {
  asked = false;
  records = [];
}

export function InterruptedMark({ id, ...k }: InterruptedMarkProps) {
  return useInterrupted(k) ? (
    <span id={id} className="interrupted-mark">
      Interrupted
    </span>
  ) : null;
}
