import { withMarks } from "../../changes/visible";
import type { OtherAgent, OtherFile } from "../types";
import { Code, sizeText, Text } from "../view/text";
import { OTHER_LEVEL_WORDS } from "./words";

type Props = { agents: OtherAgent[]; onChoose(file: OtherFile, from: HTMLElement): void };

// The path stays in the title here: the text pane shows it in full.
function FileLine({
  agent,
  file,
  onChoose,
}: {
  agent: string;
  file: OtherFile;
  onChoose: Props["onChoose"];
}) {
  const present = file.exists && file.bytes !== null;
  return (
    <li className="cfg-file">
      {file.exists ? (
        <button
          type="button"
          className="cfg-file-open"
          title={withMarks(file.path)}
          aria-label={`${withMarks(file.label)}, ${OTHER_LEVEL_WORDS[file.level]}, ${withMarks(agent)}`}
          onClick={(e) => onChoose(file, e.currentTarget)}
        >
          <Text text={file.label} />
        </button>
      ) : (
        <span title={withMarks(file.path)}>
          <Text text={file.label} />
        </span>
      )}{" "}
      <span className="cfg-level-word">{OTHER_LEVEL_WORDS[file.level]}</span>{" "}
      <span className="cfg-count">
        {present ? sizeText(file.bytes as number) : file.exists ? "" : "Not present"}
      </span>
      {file.problem !== null && (
        <p className="cfg-warn">
          <Text text={file.problem} />
        </p>
      )}
    </li>
  );
}

export function AgentList({ agents, onChoose }: Props) {
  if (agents.length === 0) return <p className="cfg-line">No other agents</p>;
  return (
    <>
      {agents.map((a) => (
        <section key={a.id} className="cfg-group">
          <h3>
            <Code text={a.id} />{" "}
            <span className="cfg-state">{a.installed ? "Installed" : "Not found"}</span>
          </h3>
          {a.note !== null && (
            <p className="cfg-line">
              <Text text={a.note} />
            </p>
          )}
          {a.files.length > 0 && (
            <ul className="cfg-files">
              {a.files.map((f) => (
                <FileLine key={f.id} agent={a.id} file={f} onChoose={onChoose} />
              ))}
            </ul>
          )}
        </section>
      ))}
    </>
  );
}
