import type { KeyboardEvent } from "react";
import { currentPlatform } from "../../keyboard";
import { Act, Item, useMenu } from "./menu";

type Props = {
  message: string;
  onMessage: (text: string) => void;
  amend: boolean;
  onAmend: (on: boolean) => void;
  // Why each control cannot run now, or null.
  amendReason: string | null;
  commitReason: string | null;
  stageAllReason: string | null;
  pushReason: string | null;
  showStageAll: boolean;
  // After a commit with an upstream, Push leads instead.
  pushFirst: boolean;
  onCommit: () => void;
  onStageAllCommit: () => void;
  onCommitPush: () => void;
};

export function CommitBox(p: Props) {
  const m = useMenu();
  const onKey = (e: KeyboardEvent) => {
    const mod = currentPlatform() === "mac" ? e.metaKey : e.ctrlKey;
    if (e.key !== "Enter" || !mod) return;
    e.preventDefault();
    if (!p.commitReason) p.onCommit();
  };
  return (
    <div className="scm-commit">
      <textarea
        aria-label="Commit message"
        placeholder="Commit message"
        rows={3}
        value={p.message}
        onChange={(e) => p.onMessage(e.target.value)}
        onKeyDown={onKey}
      />
      <div className="scm-row">
        <label className="scm-amend">
          <input
            type="checkbox"
            checked={p.amend}
            aria-disabled={p.amendReason ? true : undefined}
            aria-description={p.amendReason ?? undefined}
            onChange={(e) => {
              if (!p.amendReason) p.onAmend(e.target.checked);
            }}
          />
          Amend the last commit
        </label>
        <span className="scm-split">
          <Act
            className={p.pushFirst ? undefined : "scm-primary"}
            reason={p.commitReason}
            onRun={p.onCommit}
            onContextMenu={(e) => {
              e.preventDefault();
              m.show();
            }}
          >
            Commit
          </Act>
          <button type="button" aria-label="More commit actions" {...m.trigger}>
            ▾
          </button>
          {m.open && (
            <div {...m.list} role="menu" aria-label="Commit actions">
              <Item
                reason={p.commitReason ?? p.pushReason}
                onRun={() => {
                  m.close(true);
                  p.onCommitPush();
                }}
              >
                Commit and push
              </Item>
            </div>
          )}
        </span>
        {p.showStageAll && (
          <Act reason={p.stageAllReason} onRun={p.onStageAllCommit}>
            Stage all and commit
          </Act>
        )}
      </div>
    </div>
  );
}
