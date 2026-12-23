import { Icon, type IconName } from "../ui/icons";
import { ATTENTION_LABEL, type Attention } from "./attention";

const ICON: Record<Attention, IconName> = {
  needsYou: "warning",
  finished: "check",
  failed: "error",
};

type Props = { state: Attention; id?: string; title?: string; hidden?: boolean };

export function AttentionMarker({ state, id, title, hidden }: Props) {
  return (
    <span
      id={id}
      className={`attention-marker attention-${state}`}
      aria-hidden={hidden || undefined}
      title={title}
    >
      <Icon name={ICON[state]} />
      <span>{ATTENTION_LABEL[state]}</span>
    </span>
  );
}
