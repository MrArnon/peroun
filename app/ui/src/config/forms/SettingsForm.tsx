import { type ComponentType, type ReactNode, useRef, useState } from "react";
import { configOverview, configPreview } from "../configApi";
import type { ConfigOverview, ConfigTarget, Level, SettingsEdit, SettingsView } from "../types";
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

const viewAt = (overview: ConfigOverview, level: Level): SettingsView =>
  overview.settings.find((s) => s.level === level) ?? {
    level,
    itemId: null,
    baseHash: null,
    rows: [],
    problem: null,
    secret: false,
  };

export function SettingsForm(props: Props) {
  const levels = ordered(writableLevels(props.overview), props.target.level);
  if (levels.length === 0) return <p className="cfg-line">No level can be written here</p>;
  return <LevelForm {...props} levels={levels} />;
}

// The body's edits are made on the view it started from, so they go out with that view's hash;
// only "Review again" moves to the latest one, read afresh since the poll may not have run yet.
function LevelForm({ target, overview, onDone, Body, levels }: Props & { levels: Level[] }) {
  const [start, setStart] = useState(() => {
    const view = viewAt(overview, levels[0]);
    return { view, hash: view.baseHash };
  });
  const level = start.view.level;
  const live = viewAt(overview, level);
  const latest = useRef(live);
  latest.current = live;
  if (start.view.problem !== null && live.problem === null) {
    setStart({ view: live, hash: live.baseHash });
  }
  const review = useReview(onDone);
  const to: ConfigTarget = { level, folder: target.folder };
  const footer: Footer = (edits, blocked, sent) => (
    <ReviewBar
      review={review}
      disabled={blocked || edits.length === 0}
      onReview={() => {
        const fresh = () =>
          Promise.resolve()
            .then(() => configOverview(target.folder))
            .then(
              (o) => (o ? viewAt(o, level) : latest.current).baseHash,
              () => latest.current.baseHash,
            );
        const again = () =>
          fresh().then((hash) => {
            setStart((s) => ({ ...s, hash }));
            return configPreview(to, edits, hash);
          });
        if (review.run(() => configPreview(to, edits, start.hash), again)) sent?.();
      }}
    />
  );
  const shown = start.view.problem !== null ? live : start.view;
  return (
    <div className="cfg-form">
      <LevelSelect
        levels={levels}
        level={level}
        onChange={(l) => {
          const view = viewAt(overview, l);
          setStart({ view, hash: view.baseHash });
        }}
      />
      {shown.problem !== null ? (
        <p className="cfg-warn">
          <Text text={shown.problem} />
        </p>
      ) : (
        <Body key={level} view={shown} overview={overview} footer={footer} />
      )}
    </div>
  );
}
