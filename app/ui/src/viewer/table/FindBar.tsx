import { useEffect, useRef, useState } from "react";

type Props = {
  focusKey: number;
  message: string | null;
  onFind: (query: string, backwards: boolean) => void;
  onClose: () => void;
};

export function FindBar({ focusKey, message, onFind, onClose }: Props) {
  const [query, setQuery] = useState("");
  const field = useRef<HTMLInputElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: each ⌘F focuses the field again
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [focusKey]);
  const go = (backwards: boolean) => {
    if (query) onFind(query, backwards);
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: the search element is missing from older webviews
    <div role="search" className="tv-find">
      <input
        ref={field}
        type="search"
        aria-label="Find in table"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") go(e.shiftKey);
          else if (e.key === "Escape") onClose();
          else return;
          e.preventDefault();
        }}
      />
      <button type="button" onClick={() => go(true)}>
        Previous
      </button>
      <button type="button" onClick={() => go(false)}>
        Next
      </button>
      <span role="status">{message}</span>
    </div>
  );
}
