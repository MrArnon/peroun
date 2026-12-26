import { createContext, useContext, useEffect, useRef, useState } from "react";
import { type ViewerFile, viewerClose } from "../../api";
import { viewerBytes, viewerOpenRelative } from "../viewerApi";

/** Grows when the document is read again, so its images are fetched again too. */
export const ImageReload = createContext(0);

export const IMAGE_SLOTS = 4;
export const IMAGE_MOST = 64;

export type ImageQueue = {
  claim(): boolean;
  release(): void;
  acquire(): Promise<() => void>;
};

// A document loads a few images at a time and stops at a fixed count, so one file cannot exhaust memory.
export function makeImageQueue(slots = IMAGE_SLOTS, most = IMAGE_MOST): ImageQueue {
  let used = 0;
  let running = 0;
  const waiting: (() => void)[] = [];
  const free = () => {
    running--;
    const next = waiting.shift();
    if (next) {
      running++;
      next();
    }
  };
  return {
    claim: () => used < most && ++used > 0,
    release: () => {
      used--;
    },
    acquire: () =>
      new Promise((resolve) => {
        let done = false;
        const grant = () =>
          resolve(() => {
            if (done) return;
            done = true;
            free();
          });
        if (running < slots) {
          running++;
          grant();
        } else waiting.push(grant);
      }),
  };
}

export const ImageQueueContext = createContext<ImageQueue>(makeImageQueue());

type Shown =
  { kind: "loading" } | { kind: "ready"; url: string } | { kind: "alt" | "failed" | "over" };

const close = (id: string) => void viewerClose(id).catch(() => {});

export function RelativeImage({
  base,
  path,
  alt,
}: {
  base: ViewerFile;
  path: string;
  alt: string;
}) {
  const reload = useContext(ImageReload);
  const queue = useContext(ImageQueueContext);
  const [shown, setShown] = useState<Shown>({ kind: "loading" });
  const held = useRef<string | null>(null);

  useEffect(
    () => () => {
      if (held.current) URL.revokeObjectURL(held.current);
      held.current = null;
    },
    [],
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: a reload fetches the bytes again
  useEffect(() => {
    let live = true;
    if (!queue.claim()) {
      setShown({ kind: "over" });
      return;
    }
    const load = async () => {
      let probe: ViewerFile;
      try {
        probe = await viewerOpenRelative(base.id, path);
      } catch {
        if (live) setShown({ kind: "failed" });
        return;
      }
      if (!live || probe.kind !== "image") {
        close(probe.id);
        if (live) setShown({ kind: "alt" });
        return;
      }
      let bytes: ArrayBuffer;
      try {
        bytes = await viewerBytes(probe.id);
      } catch {
        if (live) setShown({ kind: "failed" });
        return;
      } finally {
        close(probe.id);
      }
      if (!live) return;
      const url = URL.createObjectURL(new Blob([bytes], { type: probe.mediaType ?? "" }));
      if (held.current) URL.revokeObjectURL(held.current);
      held.current = url;
      setShown({ kind: "ready", url });
    };
    (async () => {
      const done = await queue.acquire();
      try {
        if (live) await load();
      } finally {
        done();
      }
    })();
    return () => {
      live = false;
      queue.release();
    };
  }, [base.id, path, reload, queue]);

  if (shown.kind === "ready") return <img src={shown.url} alt={alt} />;
  if (shown.kind === "failed") return <span className="md-image-missing">{alt}</span>;
  if (shown.kind === "over")
    return (
      <span className="md-image-missing">
        {alt}
        <span className="md-image-note">Too many images to load</span>
      </span>
    );
  return <span className="md-image-alt">{alt}</span>;
}
