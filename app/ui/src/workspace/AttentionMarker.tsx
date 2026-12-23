import { Icon, type IconName } from "../ui/icons";
import { ATTENTION_LABEL, type Attention } from "./attention";

const ICON: Record<Attention, IconName> = {
  needsYou: "warning",
  finished: "check",
  failed: "error",
};

type Props = {
  state: Attention;
  id?: string;
  title?: string;
  hidden?: boolean;
  /** Icon only on screen; the label stays in the text for descriptions and in the tooltip. */
  compact?: boolean;
};

export function AttentionMarker({ state, id, title, hidden, compact }: Props) {
  return (
    <span
      id={id}
      className={`attention-marker attention-${state}${compact ? " attention-compact" : ""}`}
      aria-hidden={hidden || undefined}
      title={title ?? (compact ? ATTENTION_LABEL[state] : undefined)}
    >
      <Icon name={ICON[state]} />
      <span className={compact ? "visually-hidden" : undefined}>{ATTENTION_LABEL[state]}</span>
    </span>
  );
}
