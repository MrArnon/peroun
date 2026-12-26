import { createContext, useContext, useEffect, useRef, useState } from "react";
import { type ViewerFile, viewerClose } from "../../api";
import { viewerBytes, viewerOpenRelative } from "../viewerApi";

/** Grows when the document is read again, so its images are fetched again too. */
export const ImageReload = createContext(0);

type Shown = { kind: "loading" } | { kind: "ready"; url: string } | { kind: "alt" | "failed" };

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
    (async () => {
      let probe: ViewerFile;
      try {
        probe = await viewerOpenRelative(base.id, path);
      } catch {
        if (live) setShown({ kind: "failed" });
        return;
      }
      if (probe.kind !== "image") {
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
    })();
    return () => {
      live = false;
    };
  }, [base.id, path, reload]);

  if (shown.kind === "ready") return <img src={shown.url} alt={alt} />;
  if (shown.kind === "failed") return <span className="md-image-missing">{alt}</span>;
  return <span className="md-image-alt">{alt}</span>;
}
