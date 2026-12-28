type Props = {
  reason: string | null;
  counts: { added: number; removed: number } | null;
  // changes accepted of all
  accepted?: [number, number];
  onShowDiff: (() => void) | null;
  untracked?: boolean;
};

export function SummaryLine({ reason, counts, accepted, onShowDiff, untracked }: Props) {
  if (reason) {
    return (
      <div className="code-summary">
        <span>{reason}</span>
      </div>
    );
  }
  if (untracked) {
    return (
      <div className="code-summary">
        <span>Not committed yet</span>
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
        {accepted && accepted[0] > 0 ? ` · ${accepted[0]} of ${accepted[1]} accepted` : null}
      </span>
      {onShowDiff ? (
        <button type="button" onClick={onShowDiff}>
          Show diff
        </button>
      ) : null}
    </div>
  );
}
