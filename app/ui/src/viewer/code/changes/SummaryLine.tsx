type Props = {
  reason: string | null;
  counts: { added: number; removed: number } | null;
  onShowDiff: (() => void) | null;
};

export function SummaryLine({ reason, counts, onShowDiff }: Props) {
  if (reason) {
    return (
      <div className="code-summary">
        <span>{reason}</span>
      </div>
    );
  }
  if (!counts) return null;
  if (counts.added + counts.removed === 0) {
    return (
      <div className="code-summary">
        <span>No changes against the last commit</span>
      </div>
    );
  }
  return (
    <div className="code-summary">
      <span>
        Changes against the last commit: <span className="code-summary-plus">+{counts.added}</span>{" "}
        <span className="code-summary-minus">−{counts.removed}</span>
      </span>
      {onShowDiff ? (
        <button type="button" onClick={onShowDiff}>
          Show diff
        </button>
      ) : null}
    </div>
  );
}
