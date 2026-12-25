import { type RefObject, useEffect, useRef, useState } from "react";

export function useFileDrop(
  box: RefObject<HTMLElement | null>,
  onDrop: (paths: string[]) => void,
): boolean {
  const [over, setOver] = useState(false);
  const drop = useRef(onDrop);
  drop.current = onDrop;

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    // Loaded apart so the webview API stays out of the first chunk; outside the app shell it fails.
    import("./listenDrop")
      .then((m) => m.listenDrop(box, setOver, (paths) => drop.current(paths)))
      .then(
        (u) => {
          if (gone) u();
          else off = u;
        },
        () => {},
      );
    return () => {
      gone = true;
      off?.();
    };
  }, [box]);

  return over;
}
