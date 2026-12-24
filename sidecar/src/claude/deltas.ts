import type { AgentEvent } from "../protocol.js";

export const DELTA_FLUSH_MS = 50;

export type DeltaBuffer = { push(e: AgentEvent): void; flush(): void };

type TextDelta = Extract<AgentEvent, { kind: "textDelta" }>;

const sameBlock = (a: TextDelta, b: TextDelta) =>
  a.messageId === b.messageId && a.index === b.index && a.thinking === b.thinking;

// Joins a block's deltas so the UI re-renders at most once per block per interval; anything else
// that comes along releases what is held first, so the order of events never changes.
export function createDeltaBuffer(
  emit: (e: AgentEvent) => void,
  flushMs = DELTA_FLUSH_MS,
): DeltaBuffer {
  let held: TextDelta | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const flush = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
    const out = held;
    held = undefined;
    if (out) emit(out);
  };

  return {
    push(e) {
      if (e.kind === "textDelta") {
        if (held && sameBlock(held, e)) {
          held = { ...held, text: held.text + e.text };
          return;
        }
        flush();
        held = { ...e };
        timer = setTimeout(flush, flushMs);
        return;
      }
      flush();
      emit(e);
    },
    flush,
  };
}
