import { useId } from "react";
import { NO_BYPASS_LINE } from "../limits";
import type { ConfigOverview, FormKind } from "../types";
import { forLevel, type OpenDrill } from "./drill";
import { Levels } from "./Levels";
import { OtherKeysText } from "./OtherKeysText";
import { PathView } from "./SettingsRow";
import { DEFAULT_MODE, ENV_MODEL, rowsIn, rowsOf, SECTIONS, type SectionId } from "./settingsRows";
import { Code, LEVEL_WORDS, ruledOut, Text, targetOf, writableLevels } from "./text";

type Props = { overview: ConfigOverview; open: OpenDrill; openEditor(path: string): void };

function Section({ id, title, ...props }: Props & { id: SectionId; title: string }) {
  const { overview, open } = props;
  const heading = useId();
  const paths = rowsOf(overview, id);
  const rows = rowsIn(paths);
  const bypass = rows.some(
    (r) =>
      r.path === DEFAULT_MODE && r.value.kind === "plain" && r.value.value === "bypassPermissions",
  );
  const won = (path: string) => paths.some((p) => p.path === path && !p.list && p.winner);
  const levels = writableLevels(overview);
  const ruled = ruledOut(overview, levels);
  const ruledLine = useId();
  const edit = () =>
    open(
      forLevel(`Edit ${title}`, levels, (level) => ({
        kind: "form",
        title: `${title} at ${LEVEL_WORDS[level]} level`,
        form: { kind: id as FormKind, target: targetOf(overview, level) },
      })),
    );
  return (
    <section className="cfg-section" aria-labelledby={heading}>
      <div className="cfg-section-head">
        <h3 id={heading}>{title}</h3>
        {id !== "other" && (levels.length > 0 || ruled !== null) && (
          <button
            type="button"
            className="cfg-button"
            disabled={ruled !== null}
            aria-describedby={ruled === null ? undefined : ruledLine}
            onClick={edit}
          >
            Edit
          </button>
        )}
      </div>
      {id !== "other" && ruled !== null && (
        <p className="cfg-line" id={ruledLine}>
          <Text text={ruled} />
        </p>
      )}
      {paths.length === 0 ? (
        <p className="cfg-line">Not set</p>
      ) : (
        <ul className="cfg-settings">
          {paths.map((p) => (
            <PathView key={p.path} rows={p} />
          ))}
        </ul>
      )}
      {id === "model" && won(ENV_MODEL) && won("model") && (
        <p className="cfg-line">
          <Code text={ENV_MODEL} /> wins over <Code text="model" />
        </p>
      )}
      {bypass && <p className="cfg-warn">{NO_BYPASS_LINE}</p>}
      {id === "other" && <OtherKeysText {...props} />}
    </section>
  );
}

export function SettingsTab(props: Props) {
  const { overview } = props;
  return (
    <div className="cfg-tab">
      <Levels overview={overview} />
      {overview.provenance !== null && (
        <p className="cfg-line">
          <Text text={overview.provenance} />
        </p>
      )}
      {SECTIONS.map((s) => (
        <Section key={s.id} id={s.id} title={s.title} {...props} />
      ))}
    </div>
  );
}
