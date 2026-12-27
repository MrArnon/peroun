import { useEffect, useId, useRef, useState } from "react";
import { configPreview } from "../configApi";
import type { ConfigOverview, Level, SettingsEdit } from "../types";
import { joinWords, LEVEL_WORDS, targetOf, writableLevels } from "../view/text";
import { type Make, useHookReview } from "./review";

type Done = (saved: boolean) => void;

const TEXT_MANAGED = "Managed settings are read-only";
const KEY = ["disableAllHooks"];
// Highest first: the highest level that sets the key decides.
const RANK: Level[] = ["managed", "commandLine", "local", "project", "user"];

/** Opens the review of one change as soon as it is shown. */
export function ReviewNow({ make, line, onDone }: { make: Make; line: string; onDone: Done }) {
  const review = useHookReview(onDone);
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    review.start([make]);
  });
  return (
    <div className="cfg-form">
      <p className="cfg-line">{line}</p>
      {review.node}
    </div>
  );
}

const setsFalse = (overview: ConfigOverview, level: Level) =>
  overview.settings
    .find((s) => s.level === level)
    ?.rows.some(
      (r) => r.path === "disableAllHooks" && r.value.kind === "plain" && r.value.value === false,
    ) ?? false;

type AllProps = { level: Level; off: boolean; overview: ConfigOverview; onDone: Done };

export function AllHooks({ level: asked, off, overview, onDone }: AllProps) {
  const id = useId();
  const latest = useRef(overview);
  latest.current = overview;
  const review = useHookReview(onDone, true);
  const writable = writableLevels(overview);
  const first = (levels: Level[]) =>
    levels.includes(asked) ? [asked, ...levels.filter((l) => l !== asked)] : levels;
  const [level, setLevel] = useState<Level | undefined>(first(writable)[0]);
  const step =
    (at: Level, edits: SettingsEdit[]): Make =>
    () =>
      configPreview(
        targetOf(latest.current, at),
        edits,
        latest.current.settings.find((s) => s.level === at)?.baseHash ?? null,
      );
  const remove = (at: Level) => step(at, [{ op: "remove", path: KEY }]);

  if (off) {
    if (level === undefined) return <p className="cfg-line">No level can be written here</p>;
    const above = writable.filter(
      (l) => RANK.indexOf(l) < RANK.indexOf(level) && setsFalse(overview, l),
    );
    return (
      <div className="cfg-form">
        <div className="cfg-field">
          <label htmlFor={id}>Level to set it at</label>
          <select id={id} value={level} onChange={(e) => setLevel(e.target.value as Level)}>
            {first(writable).map((l) => (
              <option key={l} value={l}>
                {LEVEL_WORDS[l]}
              </option>
            ))}
          </select>
        </div>
        <p className="cfg-line">
          Turns off the hooks of every level but managed ones
          {above.length > 0 &&
            `, and removes the setting that keeps them on at ${joinWords(above.map((l) => LEVEL_WORDS[l]))}`}
        </p>
        <div className="cfg-actions">
          <button
            type="button"
            className="cfg-button"
            onClick={() =>
              review.start([
                step(level, [{ op: "set", path: KEY, value: true }]),
                ...above.map(remove),
              ])
            }
          >
            Review
          </button>
        </div>
        {review.node}
      </div>
    );
  }

  const levels = first(overview.allHooksOff.filter((l) => writable.includes(l)));
  const stays = overview.allHooksOff.filter((l) => !writable.includes(l));
  const reason = (l: Level) => overview.levels.find((i) => i.level === l)?.readOnly ?? TEXT_MANAGED;
  return (
    <div className="cfg-form">
      {levels.length > 0 ? (
        <p className="cfg-line">
          Removes the setting at {joinWords(levels.map((l) => LEVEL_WORDS[l]))}{" "}
          {levels.length > 1 ? "levels, one review after another" : "level"}
        </p>
      ) : (
        <p className="cfg-line">No level that turns hooks off can be written here</p>
      )}
      {stays.map((l) => (
        <p key={l} className="cfg-warn">
          {LEVEL_WORDS[l]} level keeps all hooks off: {reason(l)}
        </p>
      ))}
      {levels.length > 0 && (
        <div className="cfg-actions">
          <button
            type="button"
            className="cfg-button"
            onClick={() => review.start(levels.map(remove))}
          >
            Review
          </button>
        </div>
      )}
      {review.node}
    </div>
  );
}
