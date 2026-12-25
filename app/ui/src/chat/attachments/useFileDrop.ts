import { type RefObject, useEffect, useRef, useState } from "react";

type Dropping = typeof import("./dropping");
let loaded: Dropping | undefined;

/** Listens for files dropped on `box`; also hands back the attach glyph from the same chunk. */
export function useFileDrop(
  box: RefObject<HTMLElement | null>,
  onDrop: (paths: string[]) => void,
): [boolean, Dropping | undefined] {
  const [over, setOver] = useState(false);
  const [mod, setMod] = useState(loaded);
  const drop = useRef(onDrop);
  drop.current = onDrop;

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    // Outside the app shell the webview API fails, and drops are simply not heard.
    import("./dropping")
      .then((m) => {
        loaded = m;
        setMod(m);
        return m.listenDrop(box, setOver, (paths) => drop.current(paths));
      })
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

  return [over, mod];
}
