import { Icon } from "../ui/icons";
import "./context-bar.css";

export const NEAR_LIMIT_PERCENT = 80;

export function contextPercent(usedTokens: number, windowTokens: number): number {
  return Math.round((usedTokens * 100) / windowTokens);
}

const count = (n: number) => n.toLocaleString("en-US");

export function ContextBar({
  usedTokens,
  windowTokens,
}: {
  usedTokens: number;
  windowTokens: number;
}) {
  const percent = contextPercent(usedTokens, windowTokens);
  const shown = Math.min(percent, 100);
  const near = percent >= NEAR_LIMIT_PERCENT;
  const tokens = `${count(usedTokens)} of ${count(windowTokens)} tokens`;
  return (
    <div
      className="context-bar"
      title={`Context: ${tokens} (${percent}%)`}
      data-near={near ? "" : undefined}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: a native meter cannot be styled the same in all three webviews */}
      <div
        className="context-track"
        role="meter"
        aria-label="Context window"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={shown}
        aria-valuetext={`${percent}% used, ${tokens}${near ? ", nearly full" : ""}`}
      >
        <div className="context-fill" style={{ width: `${shown}%` }} />
      </div>
      {near && (
        <span className="context-note">
          <Icon name="warning" />
          <span>{`${percent}% context`}</span>
        </span>
      )}
    </div>
  );
}
