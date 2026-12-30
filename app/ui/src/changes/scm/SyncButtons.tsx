import type { RepoState } from "../../api";
import { visibleText, withMarks } from "../visible";
import { Act, Item, useMenu } from "./menu";

const NO_REMOTE = "This repository has no remote";

// Why Push (or Publish) cannot run now, or null.
function pushProblem(s: RepoState, held: string | null): string | null {
  if (held) return held;
  if (s.branch === null) return "Not on a branch";
  if (s.unborn) return "No commits yet";
  return s.remotes.length === 0 ? NO_REMOTE : null;
}

function pullProblem(s: RepoState, held: string | null): string | null {
  if (held) return held;
  if (s.branch === null) return "Not on a branch";
  if (s.unborn) return "No commits yet";
  return s.upstream ? null : "This branch has no upstream";
}

type Props = {
  state: RepoState;
  held: string | null;
  pushFirst: boolean;
  onPush: (remote: string | null) => void;
  onPull: () => void;
  onFetch: () => void;
};

export function SyncButtons({ state: s, held, pushFirst, onPush, onPull, onFetch }: Props) {
  const more = useMenu();
  const remotes = useMenu();
  const pushWhy = pushProblem(s, held);
  const up = s.upstream;
  const several = !up && s.remotes.length > 1;
  const picked = (remote: string | null) => {
    remotes.close(true);
    onPush(remote);
  };
  return (
    <span className="scm-sync">
      {up && (
        <span
          className="scm-counts"
          title={`${s.ahead} to push, ${s.behind} to pull, against ${withMarks(up)} as of the last fetch`}
        >
          ↑{s.ahead} ↓{s.behind}
        </span>
      )}
      {up ? (
        <Act
          className={pushFirst ? "scm-primary" : undefined}
          aria-label={s.ahead > 0 ? `Push, ${s.ahead} to push` : undefined}
          reason={pushWhy}
          onRun={() => onPush(null)}
        >
          Push{s.ahead > 0 && ` ↑${s.ahead}`}
        </Act>
      ) : several ? (
        <span className="scm-anchor">
          <button
            type="button"
            {...remotes.trigger}
            aria-disabled={pushWhy ? true : undefined}
            aria-description={pushWhy ?? undefined}
            onClick={pushWhy ? undefined : remotes.trigger.onClick}
            onKeyDown={pushWhy ? undefined : remotes.trigger.onKeyDown}
          >
            Publish branch
          </button>
          {remotes.open && (
            <div {...remotes.list} role="menu" aria-label="Publish to">
              {s.remotes.map((r) => (
                <Item key={r} onRun={() => picked(r)}>
                  {visibleText(r)}
                </Item>
              ))}
            </div>
          )}
        </span>
      ) : (
        <Act reason={pushWhy} onRun={() => onPush(s.remotes[0] ?? null)}>
          Publish branch
        </Act>
      )}
      <Act
        aria-label={up && s.behind > 0 ? `Pull, ${s.behind} to pull` : undefined}
        reason={pullProblem(s, held)}
        onRun={onPull}
      >
        Pull{up && s.behind > 0 && ` ↓${s.behind}`}
      </Act>
      <span className="scm-anchor">
        <button type="button" aria-label="More sync actions" {...more.trigger}>
          ⋯
        </button>
        {more.open && (
          <div {...more.list} role="menu" aria-label="Sync actions">
            <Item
              reason={held ?? (s.remotes.length === 0 ? NO_REMOTE : null)}
              onRun={() => {
                more.close(true);
                onFetch();
              }}
            >
              Fetch
            </Item>
          </div>
        )}
      </span>
    </span>
  );
}
