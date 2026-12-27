import type { ConfigOverview, LevelInfo } from "../types";
import { Code, LEVEL_WORDS, TEXT_OTHER_AGENTS, TEXT_SET_EACH_SESSION, Text } from "./text";

const SETTINGS_NAME: Partial<Record<LevelInfo["level"], string>> = {
  local: "settings.local.json",
  project: "settings.json",
  user: "settings.json",
};

function CommandLine({ line }: { line: ConfigOverview["commandLine"] }) {
  if (line === null) return <p className="cfg-line">{TEXT_SET_EACH_SESSION}</p>;
  const parts: [string, string | null][] = [
    ["Model", line.model],
    ["mode", line.mode],
    ["profile", line.profile],
  ];
  return (
    <p className="cfg-line">
      {parts
        .filter((p): p is [string, string] => p[1] !== null)
        .map(([word, value], i) => (
          <span key={word}>
            {i > 0 ? ", " : ""}
            {word} <Code text={value} />
          </span>
        ))}
    </p>
  );
}

function LevelRow({ info, overview }: { info: LevelInfo; overview: ConfigOverview }) {
  const files = info.items.filter((i) => i.kind === "settings" || i.kind === "instructions");
  const settingsName = SETTINGS_NAME[info.level];
  const settingsMissing = settingsName && !info.items.some((i) => i.kind === "settings");
  const problem = overview.settings.find((s) => s.level === info.level)?.problem ?? null;
  return (
    <li className="cfg-level">
      <span className="cfg-level-name">{LEVEL_WORDS[info.level]}</span>{" "}
      {info.root !== null && <Code text={info.root} />}
      {info.level === "commandLine" && <CommandLine line={overview.commandLine} />}
      {(files.length > 0 || settingsMissing) && (
        <ul className="cfg-files">
          {files.map((f) => (
            <li key={f.id}>
              <Code text={f.name} />
            </li>
          ))}
          {settingsMissing && (
            <li>
              <Code text={settingsName} />, not present
            </li>
          )}
        </ul>
      )}
      {info.readOnly !== null && (
        <p className="cfg-line">
          <Text text={info.readOnly} />
        </p>
      )}
      {problem !== null && (
        <p className="cfg-warn">
          <Text text={problem} />
        </p>
      )}
      {info.truncated > 0 && <p className="cfg-line">{info.truncated} more not listed</p>}
      {info.unreadable > 0 && <p className="cfg-line">{info.unreadable} could not be read</p>}
    </li>
  );
}

export function Levels({ overview }: { overview: ConfigOverview }) {
  return (
    <>
      <ul className="cfg-levels" aria-label="Levels">
        {overview.levels.map((info) => (
          <LevelRow key={info.level} info={info} overview={overview} />
        ))}
      </ul>
      <p className="cfg-line">{TEXT_OTHER_AGENTS}</p>
    </>
  );
}
