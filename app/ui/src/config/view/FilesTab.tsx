import { useState } from "react";
import { configOpen } from "../configApi";
import type { ConfigItem, ConfigOverview, ItemKind } from "../types";
import { forLevel, type OpenDrill } from "./drill";
import { FileRow } from "./FileRow";
import { errorText, LEVEL_WORDS, targetOf, writableLevels } from "./text";

type Props = { overview: ConfigOverview; open: OpenDrill; openEditor(path: string): void };

const GROUPS: { kind: ItemKind; title: string; one: string }[] = [
  { kind: "instructions", title: "Instructions", one: "instructions file" },
  { kind: "memory", title: "Memory", one: "memory file" },
  { kind: "agent", title: "Agents", one: "agent" },
  { kind: "command", title: "Commands", one: "command" },
  { kind: "skill", title: "Skills", one: "skill" },
  { kind: "outputStyle", title: "Output styles", one: "output style" },
];

export function FilesTab({ overview, open, openEditor }: Props) {
  const [errors, setErrors] = useState<Record<string, string>>({});
  const items = overview.levels.flatMap((l) => l.items);
  const writable = writableLevels(overview);

  const select = (item: ConfigItem) => {
    setErrors(({ [item.id]: _, ...rest }) => rest);
    configOpen(item.id).then(openEditor, (e: unknown) =>
      setErrors((all) => ({ ...all, [item.id]: errorText(e) })),
    );
  };

  return (
    <div className="cfg-tab">
      {GROUPS.map((g) => {
        const rows = items.filter((i) => i.kind === g.kind);
        // Memory belongs to a project folder, so Everywhere has nowhere to put it.
        const levels =
          g.kind === "instructions"
            ? writable
            : g.kind === "memory" && overview.folder === null
              ? []
              : writable.filter((l) => l !== "local");
        const create = () =>
          open(
            forLevel(`New ${g.one}`, levels, (level) => ({
              kind: "form",
              title: `New ${g.one} at ${LEVEL_WORDS[level]} level`,
              form: { kind: "new", target: targetOf(overview, level), itemKind: g.kind },
            })),
          );
        return (
          <section key={g.kind} className="cfg-group">
            <div className="cfg-section-head">
              <h3>
                {g.title} <span className="cfg-count">{rows.length}</span>
              </h3>
              {levels.length > 0 && (
                <button
                  type="button"
                  className="cfg-button"
                  aria-label={`New ${g.one}`}
                  onClick={create}
                >
                  New…
                </button>
              )}
            </div>
            {rows.length > 0 && (
              <ul className="cfg-files">
                {rows.map((item) => (
                  <FileRow
                    key={item.id}
                    item={item}
                    error={errors[item.id]}
                    onSelect={select}
                    open={open}
                  />
                ))}
              </ul>
            )}
          </section>
        );
      })}
    </div>
  );
}
