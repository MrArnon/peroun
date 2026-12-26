import type { LineKind } from "./model";

export type GutterKind = LineKind | "removed";

type Props = { kind: GutterKind; deletion: boolean; folded: boolean };

// Shapes differ per kind, so colour is never the only signal.
export function ChangeGutter({ kind, deletion, folded }: Props) {
  const word = kind ?? (deletion && folded ? "lines removed" : null);
  return (
    <>
      <span className="code-change" aria-hidden="true">
        {kind === "added" || kind === "changed" ? (
          <span className={`code-change-bar code-change-bar-${kind}`} />
        ) : null}
        {deletion ? <span className="code-change-triangle" title="Lines removed" /> : null}
      </span>
      {word ? <span className="visually-hidden">{word}</span> : null}
    </>
  );
}
