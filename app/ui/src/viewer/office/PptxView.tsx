import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { SlideDeck } from "../../api";
import type { KindViewProps } from "../types";
import { slidesRead } from "../viewerApi";
import { SlideCard } from "./SlideCard";
import "./office.css";

type Saved = { top: number; height: number };

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this deck";
}

export function PptxView({ file, reloadKey }: KindViewProps) {
  const [deck, setDeck] = useState<SlideDeck | null>(null);
  const [error, setError] = useState<string | null>(null);
  const scroller = useRef<HTMLElement>(null);
  const saved = useRef<Saved | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new reloadKey reads the file again
  useEffect(() => {
    let live = true;
    slidesRead(file.id).then(
      (next) => {
        if (!live) return;
        const el = scroller.current;
        saved.current = el ? { top: el.scrollTop, height: el.scrollHeight } : null;
        setDeck(next);
        setError(null);
      },
      (e) => {
        if (!live) return;
        setDeck(null);
        setError(readError(e));
      },
    );
    return () => {
      live = false;
    };
  }, [file.id, reloadKey]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: each new deck restores the saved offset
  useLayoutEffect(() => {
    const el = scroller.current;
    const was = saved.current;
    if (!el || !was) return;
    saved.current = null;
    const now = el.scrollHeight;
    el.scrollTop = was.height > 0 && now !== was.height ? (was.top / was.height) * now : was.top;
  }, [deck]);

  return (
    <div className="office-view">
      {error !== null && <p role="alert">{error}</p>}
      {deck?.truncated && (
        <p className="office-cut">Parts of this deck are too large to show here</p>
      )}
      <section
        ref={scroller}
        className="office-slides"
        aria-label={file.name}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the webview gives a scroll container no focus, so keys could not scroll it
        tabIndex={0}
      >
        {deck?.thumbnail && (
          <img
            className="deck-thumbnail"
            alt="Deck thumbnail"
            src={`data:${deck.thumbnail.mediaType};base64,${deck.thumbnail.dataBase64}`}
          />
        )}
        {deck?.slides.map((slide) => (
          <SlideCard key={slide.number} slide={slide} />
        ))}
      </section>
    </div>
  );
}

export default PptxView;
