import { useId, useState } from "react";
import { withMarks } from "../../changes/visible";
import type { ConfigItem } from "../types";
import type { OpenDrill } from "./drill";
import { Code, FromPlugin, LEVEL_WORDS, Text } from "./text";

/** What every row of the Files tab shares: opening an item, its errors and its children. */
export type Rows = {
  onSelect(item: ConfigItem): void;
  errorOf(id: string): string | undefined;
  childrenOf(id: string): ConfigItem[];
};

function Lines({ item, error }: { item: ConfigItem; error: string | undefined }) {
  return (
    <>
      {item.description !== null && (
        <p className="cfg-line">
          <Text text={item.description} />
        </p>
      )}
      {item.problem !== null && (
        <p className="cfg-warn">
          <Text text={item.problem} />
        </p>
      )}
      {item.readOnly !== null && (
        <p className="cfg-line">
          <Text text={item.readOnly} />
        </p>
      )}
      {item.plugin && <FromPlugin id={item.plugin} />}
      {error !== undefined && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
    </>
  );
}

// A skill's files, or an instruction file's imports, shown on request.
function Children({ item, rows, above }: { item: ConfigItem; rows: Rows; above: string[] }) {
  const [shown, setShown] = useState(false);
  const list = useId();
  const kids = rows.childrenOf(item.id).filter((k) => !above.includes(k.id));
  if (kids.length === 0) return null;
  const word = item.kind === "skill" ? "Files" : "Imports";
  const path = [...above, item.id];
  return (
    <>
      <button
        type="button"
        className="cfg-button"
        aria-expanded={shown}
        aria-controls={shown ? list : undefined}
        aria-label={`${word} of ${withMarks(item.name)}`}
        onClick={() => setShown((s) => !s)}
      >
        {word} <span className="cfg-count">{kids.length}</span>
      </button>
      {shown && (
        <ul id={list} className="cfg-files cfg-children">
          {kids.map((k) => (
            <ChildRow key={k.id} item={k} rows={rows} above={path} />
          ))}
        </ul>
      )}
    </>
  );
}

// An import outside the agent's folders, or one repeated, never opens from here.
function ChildRow({ item, rows, above }: { item: ConfigItem; rows: Rows; above: string[] }) {
  const own = !item.id.startsWith("imp-");
  const opens = own && (item.kind === "skillFile" || item.readOnly === null);
  return (
    <li className="cfg-file" data-key={item.path}>
      {opens ? (
        <button
          type="button"
          className="cfg-file-open"
          title={withMarks(item.path)}
          onClick={() => rows.onSelect(item)}
        >
          <Code text={item.name} />
        </button>
      ) : (
        <Code text={item.name} />
      )}
      {item.importSpec && (
        <>
          {" "}
          <Code text={item.importSpec} />
        </>
      )}
      <Lines item={item} error={rows.errorOf(item.id)} />
      {own && <Children item={item} rows={rows} above={above} />}
    </li>
  );
}

type Props = { item: ConfigItem; rows: Rows; open: OpenDrill; ruled: string | null };

export function FileRow({ item, rows, open, ruled }: Props) {
  const ask = (kind: "delete" | "backups", title: string) =>
    open({ kind: "form", title, form: { kind, itemId: item.id } });
  const which = `${withMarks(item.name)}, ${LEVEL_WORDS[item.level]}`;
  const line = useId();
  const why = ruled === null ? undefined : line;
  return (
    <li className="cfg-file" data-key={item.path}>
      <button
        type="button"
        className="cfg-file-open"
        title={withMarks(item.path)}
        onClick={() => rows.onSelect(item)}
      >
        <Code text={item.name} />
      </button>{" "}
      <span className="cfg-level-word">{LEVEL_WORDS[item.level]}</span>
      {item.shadowedBy !== null && (
        <span className="cfg-state"> Overridden by {LEVEL_WORDS[item.shadowedBy]}</span>
      )}
      <Lines item={item} error={rows.errorOf(item.id)} />
      {item.readOnly === null && !item.plugin && ruled !== null && (
        <p className="cfg-line" id={line}>
          <Text text={ruled} />
        </p>
      )}
      {item.readOnly === null && !item.plugin && (
        <div className="cfg-actions">
          <button
            type="button"
            className="cfg-button"
            aria-label={`Delete ${which}`}
            disabled={why !== undefined}
            aria-describedby={why}
            onClick={() => ask("delete", "Delete file")}
          >
            Delete
          </button>
          <button
            type="button"
            className="cfg-button"
            aria-label={`Backups… of ${which}`}
            disabled={why !== undefined}
            aria-describedby={why}
            onClick={() => ask("backups", "Backups")}
          >
            Backups…
          </button>
        </div>
      )}
      <Children item={item} rows={rows} above={[]} />
    </li>
  );
}
