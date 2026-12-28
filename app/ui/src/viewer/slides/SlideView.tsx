import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { Virtuoso } from "react-virtuoso";
import { SlideCard } from "./SlideCard";
import type { SlideViewSlotProps } from "./SlideViewSlot";
import { mediaGate, mediaQueue } from "./usePicture";
import "./slides.css";

type Fit = "width" | "slide";

export function SlideView({ file, deck }: SlideViewSlotProps) {
  const [fit, setFit] = useState<Fit>("width");
  const root = useRef<HTMLDivElement>(null);
  const [scroller, setScroller] = useState<HTMLElement | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [gate] = useState(mediaGate);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each reload starts the deck's picture count again
  const request = useMemo(() => mediaQueue(file.id, gate), [file.id, deck, gate]);

  useLayoutEffect(() => {
    const el = scroller ?? root.current;
    if (!el) return;
    if (el.clientWidth > 0) setSize({ w: el.clientWidth, h: el.clientHeight });
    if (typeof ResizeObserver === "undefined") return;
    // A hidden tab measures 0 wide; keeping the last size keeps the cards and the offset.
    const observer = new ResizeObserver(([entry]) => {
      if (entry && entry.contentRect.width > 0) {
        setSize({ w: entry.contentRect.width, h: entry.contentRect.height });
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [scroller]);

  const valid = deck.width > 0 && deck.height > 0;
  const across = valid ? size.w / deck.width : 0;
  const k = fit === "width" || !valid ? across : Math.min(across, size.h / deck.height);

  return (
    <div ref={root} className="slide-view">
      <fieldset className="office-toolbar" aria-label="Fit">
        <button type="button" aria-pressed={fit === "width"} onClick={() => setFit("width")}>
          Fit width
        </button>
        <button type="button" aria-pressed={fit === "slide"} onClick={() => setFit("slide")}>
          Fit slide
        </button>
      </fieldset>
      {deck.truncated && (
        <p className="office-cut">Parts of this deck are too large to show here</p>
      )}
      <Virtuoso
        className="slide-list-view"
        aria-label={file.name}
        tabIndex={0}
        totalCount={deck.slides.length}
        scrollerRef={(el) => setScroller(el instanceof HTMLElement ? el : null)}
        increaseViewportBy={Math.max(size.h, 1)}
        defaultItemHeight={Math.max(deck.height * k, 1)}
        itemContent={(index) => (
          <SlideCard slide={deck.slides[index]} deck={deck} k={k} request={request} />
        )}
      />
    </div>
  );
}

export default SlideView;
