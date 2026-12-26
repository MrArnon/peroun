import { createContext, useContext, useEffect, useState } from "react";
import { type ViewerFile, viewerClose } from "../../api";
import { viewerBytes, viewerOpenRelative } from "../viewerApi";

/** Grows when the document is read again, so its images are fetched again too. */
export const ImageReload = createContext(0);

export const IMAGE_SLOTS = 4;
export const IMAGE_MOST = 64;
export const IMAGE_BUDGET = 64 * 1024 * 1024;

export type Shared = { url: Promise<string | null>; drop(): void };

export type ImageQueue = {
  claim(): boolean;
  release(): void;
  acquire(): Promise<() => void>;
  share(key: string, size: number, read: () => Promise<Blob>): Shared | null;
};

type Entry = { refs: number; size: number; url: Promise<string | null>; done?: string | null };

// A document loads a few images at a time, each file once, and stops at a fixed count and byte
// budget, so one file cannot exhaust memory.
export function makeImageQueue(
  slots = IMAGE_SLOTS,
  most = IMAGE_MOST,
  budget = IMAGE_BUDGET,
): ImageQueue {
  let used = 0;
  let running = 0;
  let spent = 0;
  const waiting: (() => void)[] = [];
  const files = new Map<string, Entry>();
  const free = () => {
    running--;
    const next = waiting.shift();
    if (next) {
      running++;
      next();
    }
  };
  const forget = (key: string, entry: Entry) => {
    if (files.get(key) === entry) files.delete(key);
    spent -= entry.size;
    if (entry.done) URL.revokeObjectURL(entry.done);
  };
  const open = (key: string, size: number, read: () => Promise<Blob>): Entry | null => {
    if (spent + size > budget) return null;
    spent += size;
    const entry: Entry = { refs: 0, size, url: Promise.resolve(null) };
    entry.url = read()
      .then((blob) => {
        const extra = Math.max(blob.size - entry.size, 0);
        if (spent + extra > budget) return null;
        spent += extra;
        entry.size += extra;
        return URL.createObjectURL(blob);
      })
      .catch(() => null)
      .then((url) => {
        entry.done = url;
        if (entry.refs === 0) forget(key, entry);
        return url;
      });
    files.set(key, entry);
    return entry;
  };
  return {
    share: (key, size, read) => {
      const entry = files.get(key) ?? open(key, size, read);
      if (!entry) return null;
      entry.refs++;
      let dropped = false;
      const drop = () => {
        if (dropped) return;
        dropped = true;
        entry.refs--;
        if (entry.refs === 0 && entry.done !== undefined) forget(key, entry);
      };
      return { url: entry.url, drop };
    },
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

  useEffect(() => {
    let live = true;
    let drop = () => {};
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
      let read = false;
      const shared = queue.share(`${reload}\n${probe.path}`, probe.bytes, () => {
        read = true;
        const type = probe.mediaType ?? "";
        return viewerBytes(probe.id)
          .then((bytes) => new Blob([bytes], { type }))
          .finally(() => close(probe.id));
      });
      if (!read) close(probe.id);
      if (!shared) {
        setShown({ kind: "over" });
        return;
      }
      drop = shared.drop;
      const url = await shared.url;
      if (live) setShown(url ? { kind: "ready", url } : { kind: "failed" });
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
      drop();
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
