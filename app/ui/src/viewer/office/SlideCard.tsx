import { useId, useState } from "react";
import type { Slide, SlideBlock } from "../../api";

type Paragraph = Extract<SlideBlock, { kind: "text" }>["paragraphs"][number];
type Item = { text: string; children: Item[] };
type Run = { bullet: true; items: Item[] } | { bullet: false; text: string };

function nest(paragraphs: Paragraph[]): Item[] {
  const roots: Item[] = [];
  const stack: { level: number; item: Item }[] = [];
  for (const p of paragraphs) {
    const item: Item = { text: p.text, children: [] };
    while (stack.length > 0 && stack[stack.length - 1].level >= p.level) stack.pop();
    (stack.length > 0 ? stack[stack.length - 1].item.children : roots).push(item);
    stack.push({ level: p.level, item });
  }
  return roots;
}

function runs(paragraphs: Paragraph[]): Run[] {
  const out: Run[] = [];
  let bullets: Paragraph[] = [];
  const flush = () => {
    if (bullets.length > 0) out.push({ bullet: true, items: nest(bullets) });
    bullets = [];
  };
  for (const p of paragraphs) {
    if (p.bullet) {
      bullets.push(p);
    } else {
      flush();
      out.push({ bullet: false, text: p.text });
    }
  }
  flush();
  return out;
}

function List({ items }: { items: Item[] }) {
  return (
    <ul className="slide-list">
      {items.map((item, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: paragraphs have no identity of their own
        <li key={i}>
          {item.text}
          {item.children.length > 0 && <List items={item.children} />}
        </li>
      ))}
    </ul>
  );
}

function Block({ block }: { block: SlideBlock }) {
  if (block.kind === "picture") {
    return <p className="slide-picture">{block.name ? `Picture: ${block.name}` : "Picture"}</p>;
  }
  if (block.kind === "table") {
    return (
      <table className="slide-table">
        <tbody>
          {block.rows.map((row, r) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: rows have no identity of their own
            <tr key={r}>
              {row.map((cell, c) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: cells have no identity of their own
                <td key={c}>{cell}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    );
  }
  return (
    <div className="slide-text">
      {runs(block.paragraphs).map((run, i) =>
        run.bullet ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: paragraphs have no identity of their own
          <List key={i} items={run.items} />
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: paragraphs have no identity of their own
          <p key={i} className="slide-line">
            {run.text}
          </p>
        ),
      )}
    </div>
  );
}

export function SlideCard({ slide }: { slide: Slide }) {
  const [open, setOpen] = useState(false);
  const notesId = useId();
  return (
    <article className="slide-card" aria-label={`Slide ${slide.number}`}>
      <header className="slide-head">
        <span className="slide-number">{slide.number}</span>
        {slide.hidden && <span className="slide-hidden">Hidden</span>}
      </header>
      <h2 className={slide.title === null ? "slide-title slide-untitled" : "slide-title"}>
        {slide.title ?? "Untitled slide"}
      </h2>
      {slide.blocks.map((block, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: blocks have no identity of their own
        <Block key={i} block={block} />
      ))}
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
