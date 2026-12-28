import { useId, useState } from "react";
import { configNew, configOpen } from "../configApi";
import type { ConfigItem, ConfigOverview, ItemKind } from "../types";
import { forLevel, type OpenDrill } from "./drill";
import { FileRow, type Rows } from "./FileRow";
import {
  Code,
  errorText,
  LEVEL_WORDS,
  ruledOut,
  rulings,
  Text,
  targetOf,
  writableLevels,
} from "./text";

type Props = {
  overview: ConfigOverview;
  open: OpenDrill;
  openEditor(path: string): void;
  plugins: ConfigItem[];
};

const GROUPS: { kind: ItemKind; title: string; one: string }[] = [
  { kind: "instructions", title: "Instructions", one: "instructions file" },
  { kind: "memory", title: "Memory", one: "memory file" },
  { kind: "agent", title: "Agents", one: "agent" },
  { kind: "command", title: "Commands", one: "command" },
  { kind: "skill", title: "Skills", one: "skill" },
  { kind: "outputStyle", title: "Output styles", one: "output style" },
  { kind: "keybindings", title: "Keyboard", one: "keyboard settings file" },
];

const KEYS_FILE = "keybindings.json";

export function FilesTab({ overview, open, openEditor, plugins }: Props) {
  const [errors, setErrors] = useState<Record<string, string>>({});
  const own = overview.levels.flatMap((l) => l.items);
  const all = [...own, ...plugins];
  const writable = writableLevels(overview);
  const ruled = rulings(overview);

  const rows: Rows = {
    onSelect: (item) => {
      setErrors(({ [item.id]: _, ...rest }) => rest);
      configOpen(item.id).then(openEditor, (e: unknown) =>
        setErrors((errs) => ({ ...errs, [item.id]: errorText(e) })),
      );
    },
    errorOf: (id) => errors[id],
    childrenOf: (id) => all.filter((i) => i.parent === id),
  };

  const levelsFor = (kind: ItemKind) =>
    kind === "instructions"
      ? writable
      : kind === "memory" && overview.folder === null
        ? []
        : writable.filter((l) => l !== "local");
  const newIn = (g: (typeof GROUPS)[number]) => () =>
    open(
      forLevel(`New ${g.one}`, levelsFor(g.kind), (level) => ({
        kind: "form",
        title: `New ${g.one} at ${LEVEL_WORDS[level]} level`,
        form: { kind: "new", target: targetOf(overview, level), itemKind: g.kind },
      })),
    );
  // The keyboard settings live at the user level only, in one file with a fixed name.
  const newKeys = () =>
    open({
      kind: "review",
      title: "New keyboard settings file",
      what: (
        <>
          Creates <Code text={KEYS_FILE} /> at User level
        </>
      ),
      make: () => configNew("user", overview.folder, "keybindings", ""),
    });

  const lines = useId();
  return (
    <div className="cfg-tab">
      {GROUPS.map((g) => {
        const of = (items: ConfigItem[]) => items.filter((i) => i.kind === g.kind && !i.parent);
        const shown = [...of(own), ...of(plugins)];
        const keys = g.kind === "keybindings";
        const memoryEverywhere = g.kind === "memory" && overview.folder === null;
        const blocked = memoryEverywhere
          ? null
          : ruledOut(
              overview,
              levelsFor(g.kind),
              g.kind === "instructions" ? undefined : ["project", "user"],
            );
        const offered = keys
          ? overview.levels.some((l) => l.level === "user") && of(own).length === 0
          : levelsFor(g.kind).length > 0 || blocked !== null;
        const why = keys ? ruled.user : (blocked ?? undefined);
        return (
          <section key={g.kind} className="cfg-group">
            <div className="cfg-section-head">
              <h3>
                {g.title} <span className="cfg-count">{shown.length}</span>
              </h3>
              {offered && (
                <button
                  type="button"
                  className="cfg-button"
                  aria-label={`New ${g.one}`}
                  disabled={why !== undefined}
                  aria-describedby={why === undefined ? undefined : `${lines}-${g.kind}`}
                  onClick={keys ? newKeys : newIn(g)}
                >
                  New…
                </button>
              )}
            </div>
            {offered && why !== undefined && (
              <p className="cfg-line" id={`${lines}-${g.kind}`}>
                <Text text={why} />
              </p>
            )}
            {shown.length > 0 && (
              <ul className="cfg-files">
                {shown.map((item) => (
                  <FileRow
                    key={item.id}
                    item={item}
                    rows={rows}
                    open={open}
                    ruled={item.plugin ? null : (ruled[item.level] ?? null)}
                  />
                ))}
              </ul>
            )}
          </section>
        );
      })}
      <button
        type="button"
        className="cfg-button"
        onClick={() => open({ kind: "deleted", title: "Deleted files" })}
      >
        Deleted files…
      </button>
    </div>
  );
}
