import { type ComponentType, type ReactNode, useState } from "react";
import { configPreview } from "../configApi";
import type { ConfigOverview, ConfigTarget, SettingsEdit, SettingsView } from "../types";
import { Text, writableLevels } from "../view/text";
import { ordered } from "./checks";
import { type Done, LevelSelect, ReviewBar, useReview } from "./review";

/** Renders the Review button for a body's edits; `sent` runs once they have gone out. */
export type Footer = (edits: SettingsEdit[], blocked: boolean, sent?: () => void) => ReactNode;
export type BodyProps = { view: SettingsView; overview: ConfigOverview; footer: Footer };

type Props = {
  target: ConfigTarget;
  overview: ConfigOverview;
  onDone: Done;
  Body: ComponentType<BodyProps>;
};

export function SettingsForm({ target, overview, onDone, Body }: Props) {
  const levels = ordered(writableLevels(overview), target.level);
  const [level, setLevel] = useState(levels[0]);
  const review = useReview(onDone);
  if (level === undefined) return <p className="cfg-line">No level can be written here</p>;
  const view: SettingsView = overview.settings.find((s) => s.level === level) ?? {
    level,
    itemId: null,
    baseHash: null,
    rows: [],
    problem: null,
    secret: false,
  };
  const to: ConfigTarget = { level, folder: target.folder };
  const footer: Footer = (edits, blocked, sent) => (
    <ReviewBar
      review={review}
      disabled={blocked || edits.length === 0}
      onReview={() => {
        if (review.run(() => configPreview(to, edits, view.baseHash))) sent?.();
      }}
    />
  );
  return (
    <div className="cfg-form">
      <LevelSelect levels={levels} level={level} onChange={setLevel} />
      {view.problem !== null ? (
        <p className="cfg-warn">
          <Text text={view.problem} />
        </p>
      ) : (
        <Body key={level} view={view} overview={overview} footer={footer} />
      )}
    </div>
  );
}
