import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { SlideDeck, SlideLayoutDeck } from "../../api";
import { SLIDES_NOT_DRAWN } from "../slides/limits";
import { SlideViewSlot } from "../slides/SlideViewSlot";
import type { KindViewProps } from "../types";
import { slidesLayout, slidesRead } from "../viewerApi";
import { SlideCard } from "./SlideCard";
import "./office.css";

type Saved = { top: number; height: number };
type Mode = "slides" | "outline";
// null while the layout is read, false when it failed
type Layout = SlideLayoutDeck | null | false;

const MODE_KEY = "peroun.viewer.slidesMode";

function readMode(): Mode {
  try {
    return localStorage.getItem(MODE_KEY) === "outline" ? "outline" : "slides";
  } catch {
    return "slides";
  }
}

function readError(e: unknown): string {
  if (typeof e === "string") return e;
  return e instanceof Error ? e.message : "Peroun cannot read this deck";
}

export function PptxView({ file, reloadKey, visible }: KindViewProps) {
  const [deck, setDeck] = useState<SlideDeck | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [layout, setLayout] = useState<Layout>(null);
  const [mode, setMode] = useState<Mode>(readMode);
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
    Promise.resolve()
      .then(() => slidesLayout(file.id))
      .then(
        (next) => live && setLayout(Array.isArray(next?.slides) ? next : false),
        () => live && setLayout(false),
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

  const choose = (next: Mode) => {
    setMode(next);
    try {
      localStorage.setItem(MODE_KEY, next);
    } catch {
      // Without storage the choice lasts until the view closes.
    }
  };
  const slides = layout && mode === "slides" ? layout : null;

  return (
    <div className="office-view">
      {layout && (
        <fieldset className="office-toolbar" aria-label="Show">
          <button type="button" aria-pressed={mode === "slides"} onClick={() => choose("slides")}>
            Slides
          </button>
          <button type="button" aria-pressed={mode === "outline"} onClick={() => choose("outline")}>
            Outline
          </button>
        </fieldset>
      )}
      {layout === false && <p className="office-cut">{SLIDES_NOT_DRAWN}</p>}
      {error !== null && <p role="alert">{error}</p>}
      {layout === null && mode === "slides" && error === null && <p role="status">Loading…</p>}
      {slides ? (
        <SlideViewSlot file={file} deck={slides} visible={visible} />
      ) : (
        (layout === false || mode === "outline") && (
          <>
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
          </>
        )
      )}
    </div>
  );
}

export default PptxView;
