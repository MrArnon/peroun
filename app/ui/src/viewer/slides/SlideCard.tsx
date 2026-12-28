import { useId, useState } from "react";
import type { SlideLayout, SlideLayoutDeck } from "../../api";
import { ShapeBox } from "./ShapeBox";
import { colour, num } from "./TextBody";
import { type MediaRequest, usePicture } from "./usePicture";

type Props = { slide: SlideLayout; deck: SlideLayoutDeck; k: number; request: MediaRequest };

function Background({ part, request }: { part: string; request: MediaRequest }) {
  const picture = usePicture(request, part);
  return picture && picture !== "failed" ? (
    <img className="slide-background" alt="" src={picture.url} />
  ) : null;
}

export function SlideCard({ slide, deck, k, request }: Props) {
  const [open, setOpen] = useState(false);
  const notesId = useId();
  const bg = slide.background;
  return (
    <article className="slide-card slide-drawn" aria-label={`Slide ${slide.number}`}>
      <header className="slide-head">
        <span className="slide-number">{slide.number}</span>
        {slide.hidden && <span className="slide-hidden">Hidden</span>}
      </header>
      <div
        className="slide-box"
        style={{
          width: num(deck.width) * k,
          height: num(deck.height) * k,
          backgroundColor: (bg && "colour" in bg && colour(bg.colour)) || undefined,
        }}
      >
        {bg && "part" in bg && <Background part={bg.part} request={request} />}
        {slide.shapes.map((shape, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: shapes have no identity of their own
          <ShapeBox key={i} shape={shape} k={k} ox={0} oy={0} request={request} />
        ))}
      </div>
      {slide.notes !== null && (
        <div className="slide-notes">
          <button
            type="button"
            aria-expanded={open}
            aria-controls={notesId}
            onClick={() => setOpen((o) => !o)}
          >
            Notes
          </button>
          <p id={notesId} className="slide-notes-text" hidden={!open}>
            {slide.notes}
          </p>
        </div>
      )}
    </article>
  );
}
