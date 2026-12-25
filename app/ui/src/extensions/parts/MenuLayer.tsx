import {
  type CSSProperties,
  type ReactNode,
  type ReactPortal,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useState,
} from "react";
import { createPortal } from "react-dom";

type Props = {
  open: boolean;
  button: RefObject<HTMLButtonElement | null>;
  layer: RefObject<HTMLDivElement | null>;
  /** Where the layer is portalled; `document.body` when absent. */
  host?: Element | null;
  /** Called when a scroll or resize moves the layer away from its button. */
  onAway: () => void;
  /** The layer is placed again when this changes while it is open. */
  watch?: unknown;
  children: ReactNode;
};

export function MenuLayer({
  open,
  button,
  layer,
  host,
  onAway,
  watch,
  children,
}: Props): ReactPortal | null {
  const [place, setPlace] = useState<CSSProperties>({});

  // biome-ignore lint/correctness/useExhaustiveDependencies: watch re-places a layer whose size changed
  useLayoutEffect(() => {
    if (!open) return;
    const b = button.current?.getBoundingClientRect();
    if (!b) return;
    const height = layer.current?.offsetHeight ?? 0;
    const width = layer.current?.offsetWidth ?? 0;
    const page = document.documentElement.clientWidth;
    const below = window.innerHeight - b.bottom;
    const up = below < height && b.top > below;
    const right = width > b.right ? page - width : page - b.right;
    setPlace({
      top: up ? Math.max(0, b.top - height) : b.bottom,
      right: Math.max(0, right),
    });
  }, [open, button, layer, watch]);

  useEffect(() => {
    if (!open) return;
    const away = (e: Event) => {
      const t = e.target;
      const moves =
        e.type === "resize" ||
        t === document ||
        t === window ||
        (t instanceof Node && t.contains(button.current));
      if (!moves) return;
      const hadFocus = layer.current?.contains(document.activeElement) ?? false;
      onAway();
      if (hadFocus) button.current?.focus({ preventScroll: true });
    };
    window.addEventListener("scroll", away, true);
    window.addEventListener("resize", away);
    return () => {
      window.removeEventListener("scroll", away, true);
      window.removeEventListener("resize", away);
    };
  }, [open, button, layer, onAway]);

  if (!open) return null;
  return createPortal(
    <div ref={layer} className="ext-menu-layer" style={place}>
      {children}
    </div>,
    host ?? document.body,
  );
}
