import { type ReactNode, useEffect, useState } from "react";
import {
  configBackups,
  configDelete,
  configForgetBackups,
  configNew,
  configRestore,
} from "../configApi";
import type { Backup, ConfigOverview, ConfigTarget, ItemKind } from "../types";
import { Code, errorText, LEVEL_WORDS, Text, writableLevels } from "../view/text";
import { checkNewName, ordered } from "./checks";
import { type Done, LevelSelect, ReviewBar, useReview } from "./review";

type Common = { overview: ConfigOverview; onDone: Done };

export function NewForm({
  overview,
  onDone,
  target,
  itemKind,
}: Common & {
  target: ConfigTarget;
  itemKind: ItemKind;
}) {
  const levels = ordered(
    writableLevels(overview).filter((l) => l !== "local" || itemKind === "instructions"),
    target.level,
  );
  const [level, setLevel] = useState(levels[0]);
  const [name, setName] = useState("");
  const review = useReview(onDone);
  // Instructions have fixed names, so only the level is asked.
  const fixed = itemKind === "instructions";
  const error = fixed || name === "" ? null : checkNewName(itemKind)(name);
  return (
    <div className="cfg-form">
      <LevelSelect levels={levels} level={level} onChange={setLevel} />
      {fixed ? (
        level && (
          <p className="cfg-line">
            Creates <Code text={level === "local" ? "CLAUDE.local.md" : "CLAUDE.md"} /> at{" "}
            {LEVEL_WORDS[level]} level
          </p>
        )
      ) : (
        <label className="cfg-field">
          <span>Name</span>
          <input
            className="cfg-input"
            aria-label="Name"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
      )}
      {error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
      <ReviewBar
        review={review}
        disabled={level === undefined || (!fixed && name === "") || error !== null}
        onReview={() =>
          level && review.run(() => configNew(level, target.folder, itemKind, fixed ? "" : name))
        }
      />
    </div>
  );
}

const itemOf = (overview: ConfigOverview, id: string) =>
  overview.levels.flatMap((l) => l.items).find((i) => i.id === id);

function Ask({ text, onCancel, onYes }: { text: ReactNode; onCancel(): void; onYes(): void }) {
  return (
    <div className="cfg-ask">
      <p className="cfg-line">{text}</p>
      <div className="cfg-actions">
        <button type="button" className="cfg-button" onClick={onCancel}>
          Cancel
        </button>
        <button type="button" className="cfg-button" data-variant="danger" onClick={onYes}>
          Delete
        </button>
      </div>
    </div>
  );
}

export function DeleteForm({ overview, onDone, itemId }: Common & { itemId: string }) {
  const review = useReview(onDone);
  const item = itemOf(overview, itemId);
  if (!item) return <p className="cfg-line">This file is no longer listed</p>;
  return (
    <div className="cfg-form">
      <Ask
        text={
          <>
            Delete <Code text={item.name} /> from {LEVEL_WORDS[item.level]}? A backup is kept.
          </>
        }
        onCancel={() => onDone(false)}
        onYes={() => review.run(() => configDelete(itemId))}
      />
      {review.error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={review.error} />
        </p>
      )}
      {review.node}
    </div>
  );
}

const sizeOf = (bytes: number) => (bytes < 1024 ? `${bytes} B` : `${(bytes / 1024).toFixed(1)} KB`);

export function BackupsForm({ overview, onDone, itemId }: Common & { itemId: string }) {
  const review = useReview(onDone);
  const [list, setList] = useState<Backup[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const item = itemOf(overview, itemId);
  useEffect(() => {
    configBackups(itemId).then(
      (all) => setList([...all].sort((a, b) => b.ms - a.ms)),
      (e: unknown) => setError(errorText(e)),
    );
  }, [itemId]);
  const forget = () =>
    configForgetBackups(itemId).then(
      () => {
        setAsking(false);
        setList([]);
      },
      (e: unknown) => setError(errorText(e)),
    );
  const failed = error ?? review.error;
  return (
    <div className="cfg-form">
      {list === null ? (
        error === null && <p role="status">Reading backups…</p>
      ) : list.length === 0 ? (
        <p className="cfg-line">No backups</p>
      ) : (
        <ul className="cfg-list" aria-label="Backups">
          {list.map((b) => {
            const time = new Date(b.ms).toLocaleString();
            return (
              <li key={b.id} className="cfg-list-row">
                <span>{time}</span> <span className="cfg-count">{sizeOf(b.bytes)}</span>
                <button
                  type="button"
                  className="cfg-button"
                  aria-label={`Review restore of the backup from ${time}`}
                  onClick={() => review.run(() => configRestore(itemId, b.id))}
                >
                  Review restore
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {list !== null && list.length > 0 && (
        <div className="cfg-actions">
          <button type="button" className="cfg-button" onClick={() => setAsking(true)}>
            Delete backups
          </button>
        </div>
      )}
      {asking && (
        <Ask
          text={
            <>
              Delete every backup of <Code text={item?.name ?? itemId} />? They cannot be brought
              back.
            </>
          }
          onCancel={() => setAsking(false)}
          onYes={forget}
        />
      )}
      {failed !== null && (
        <p className="cfg-error" role="alert">
          <Text text={failed} />
        </p>
      )}
      {review.node}
    </div>
  );
}
