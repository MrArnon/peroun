import type { KeyboardEvent } from "react";

type Props = {
  sheets: string[];
  current: number;
  controls: string;
  onSelect: (sheet: number) => void;
};

export function SheetTabs({ sheets, current, controls, onSelect }: Props) {
  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = (current + step + sheets.length) % sheets.length;
    (e.currentTarget.children[next] as HTMLElement | undefined)?.focus();
    onSelect(next);
  };
  return (
    <div role="tablist" aria-label="Sheets" className="tv-tabs" onKeyDown={move}>
      {sheets.map((name, i) => (
        <button
          // biome-ignore lint/suspicious/noArrayIndexKey: sheet names may repeat
          key={i}
          type="button"
          role="tab"
          aria-selected={i === current}
          aria-controls={controls}
          tabIndex={i === current ? 0 : -1}
          onClick={() => onSelect(i)}
        >
          {name}
        </button>
      ))}
    </div>
  );
}
