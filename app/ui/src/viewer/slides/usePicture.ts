import { useEffect, useState } from "react";
import { slidesMedia } from "../viewerApi";
import { MEDIA_AT_ONCE, MEDIA_MAX } from "./limits";

// Asks for a part's bytes; answers null on a failure or past the deck's cap. Returns a cancel.
export type MediaRequest = (part: string, done: (bytes: ArrayBuffer | null) => void) => () => void;

// The calls in flight; one view keeps it across reloads so a new deck waits for the old calls.
export type MediaGate = { running: number; waiting: (() => void)[] };

export const mediaGate = (): MediaGate => ({ running: 0, waiting: [] });

export function mediaQueue(id: string, gate: MediaGate = mediaGate()): MediaRequest {
  const started = new Set<string>();
  const { waiting } = gate;
  const pump = () => {
    while (gate.running < MEDIA_AT_ONCE && waiting.length > 0) (waiting.shift() as () => void)();
  };
  return (part, done) => {
    let live = true;
    const go = () => {
      if (!started.has(part) && started.size >= MEDIA_MAX) {
        done(null);
        return;
      }
      started.add(part);
      gate.running += 1;
      Promise.resolve()
        .then(() => slidesMedia(id, part))
        .then(
          (bytes) => live && done(bytes),
          () => live && done(null),
        )
        .finally(() => {
          gate.running -= 1;
          pump();
        });
    };
    waiting.push(go);
    pump();
    return () => {
      live = false;
      const at = waiting.indexOf(go);
      if (at >= 0) waiting.splice(at, 1);
    };
  };
}

export type Picture = { url: string } | "failed" | null;

export function usePicture(request: MediaRequest, part: string): Picture {
  const [picture, setPicture] = useState<Picture>(null);
  useEffect(() => {
    let url = "";
    setPicture(null);
    const cancel = request(part, (bytes) => {
      if (!bytes) {
        setPicture("failed");
        return;
      }
      url = URL.createObjectURL(new Blob([bytes]));
      setPicture({ url });
    });
    return () => {
      cancel();
      if (url) URL.revokeObjectURL(url);
    };
  }, [request, part]);
  return picture;
}
