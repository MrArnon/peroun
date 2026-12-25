import { type RefObject, useEffect, useRef, useState } from "react";
import { loadAttaching } from "./load";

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
    // Outside the app shell the webview API fails, and drops are simply not heard.
    loadAttaching()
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
