import type { FileMatch } from "../../api";
import { Icon } from "../../ui/icons";
import { mentionPath } from "./mentionToken";

type Props = {
  id: string;
  matches: FileMatch[];
  active: number;
  truncated: boolean;
  optionId: (n: number) => string;
  onPick: (m: FileMatch) => void;
};

export function MentionList({ id, matches, active, truncated, optionId, onPick }: Props) {
  return (
    <div className="mention-list">
      <div role="listbox" id={id} aria-label="Files and folders">
        {matches.map((m, n) => (
          <div
            key={m.path}
            id={optionId(n)}
            role="option"
            tabIndex={-1}
            aria-selected={n === active}
            ref={n === active ? (el) => el?.scrollIntoView?.({ block: "nearest" }) : undefined}
            onMouseDown={(e) => {
              e.preventDefault();
              onPick(m);
            }}
          >
            <Icon name={m.kind} />
            <span>{mentionPath(m)}</span>
          </div>
        ))}
      </div>
      {truncated && <p>More match; keep typing.</p>}
    </div>
  );
}
