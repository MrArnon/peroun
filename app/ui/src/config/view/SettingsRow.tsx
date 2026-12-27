import type { SettingRow } from "../types";
import type { PathRows } from "./settingsRows";
import { Code, LEVEL_WORDS, MaskedValue } from "./text";

function ListPath({ path, rows }: { path: string; rows: SettingRow[] }) {
  return (
    <li className="cfg-setting">
      <Code text={path} />
      <ul className="cfg-entries">
        {rows.flatMap((r) => {
          const word = LEVEL_WORDS[r.level];
          const v = r.value;
          if (v.kind === "plain" && Array.isArray(v.value)) {
            return v.value.map((entry, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: entries of one fixed answer
              <li key={`${r.level}-${i}`}>
                <MaskedValue value={{ kind: "plain", value: entry }} />{" "}
                <span className="cfg-level-word">{word}</span>
              </li>
            ));
          }
          return [
            <li key={r.level}>
              <MaskedValue value={v} /> <span className="cfg-level-word">{word}</span>
            </li>,
          ];
        })}
      </ul>
    </li>
  );
}

export function PathView({ rows }: { rows: PathRows }) {
  if (rows.list) return <ListPath path={rows.path} rows={rows.rows} />;
  const { path, winner, others } = rows;
  return (
    <>
      {winner && (
        <li className="cfg-setting">
          <Code text={path} /> <MaskedValue value={winner.value} /> from {LEVEL_WORDS[winner.level]}
        </li>
      )}
      {others.map((r) => (
        <li key={`${r.level}-${r.path}`} className="cfg-setting cfg-overridden">
          {LEVEL_WORDS[r.level]} sets <MaskedValue value={r.value} />; overridden
        </li>
      ))}
    </>
  );
}
