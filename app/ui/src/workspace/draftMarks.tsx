import { hasDraft } from "../chat/drafts";
import { Icon } from "../ui/icons";

export type DraftMarkProps = { draftKey: string; id: string };

const MARK = "Unsent draft";

/** The pencil on a session row with a kept draft; its text is the row's description. */
export function DraftMark({ draftKey, id }: DraftMarkProps) {
  if (!hasDraft(draftKey)) return null;
  return (
    <span id={id} className="draft-mark" title={MARK}>
      <Icon name="pencil" />
      <span className="visually-hidden">{MARK}</span>
    </span>
  );
}
