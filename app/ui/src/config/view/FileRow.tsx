import { withMarks } from "../../changes/visible";
import type { ConfigItem } from "../types";
import type { OpenDrill } from "./drill";
import { Code, LEVEL_WORDS, Text } from "./text";

type Props = {
  item: ConfigItem;
  error: string | undefined;
  onSelect(item: ConfigItem): void;
  open: OpenDrill;
};

export function FileRow({ item, error, onSelect, open }: Props) {
  const ask = (kind: "delete" | "backups", title: string) =>
    open({ kind: "form", title, form: { kind, itemId: item.id } });
  const which = `${withMarks(item.name)}, ${LEVEL_WORDS[item.level]}`;
  return (
    <li className="cfg-file" data-key={item.path}>
      <button
        type="button"
        className="cfg-file-open"
        title={withMarks(item.path)}
        onClick={() => onSelect(item)}
      >
        <Code text={item.name} />
      </button>{" "}
      <span className="cfg-level-word">{LEVEL_WORDS[item.level]}</span>
      {item.shadowedBy !== null && (
        <span className="cfg-state"> Overridden by {LEVEL_WORDS[item.shadowedBy]}</span>
      )}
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
      {error !== undefined && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
      {item.readOnly === null && (
        <div className="cfg-actions">
          <button
            type="button"
            className="cfg-button"
            aria-label={`Delete ${which}`}
            onClick={() => ask("delete", "Delete file")}
          >
            Delete
          </button>
          <button
            type="button"
            className="cfg-button"
            aria-label={`Backups… of ${which}`}
            onClick={() => ask("backups", "Backups")}
          >
            Backups…
          </button>
        </div>
      )}
    </li>
  );
}
