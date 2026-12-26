import { useEffect, useState } from "react";
import type { LanguageInfo } from "../../api";
import {
  lspClearProgram,
  lspFolders,
  lspLanguages,
  lspPickProgram,
  lspSetFolder,
} from "../editorApi";

export function LanguageSettings() {
  const [languages, setLanguages] = useState<LanguageInfo[] | null>(null);
  const [folders, setFolders] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const run = (work: Promise<unknown>) =>
    work.catch((e) => setError(e instanceof Error ? e.message : String(e)));
  const load = () => {
    run(lspLanguages().then((l) => setLanguages(l ?? [])));
    run(lspFolders().then((f) => setFolders(f ?? [])));
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: loads once
  useEffect(load, []);
  const then = (work: Promise<unknown>) => run(work.then(load));

  return (
    <section className="settings-section">
      <h3>Language servers</h3>
      {error ? <p role="alert">{error}</p> : null}
      {languages === null ? (
        <p className="settings-hint">Loading…</p>
      ) : (
        <ul className="settings-list">
          {languages.map((l) => {
            const program = l.chosen ?? l.found;
            return (
              <li key={l.group}>
                <strong>{l.name}</strong>{" "}
                {program ? (
                  <span>{program}</span>
                ) : (
                  <span>
                    Not found. Install with <code>{l.hint}</code>
                  </span>
                )}{" "}
                <button
                  type="button"
                  aria-label={`Choose program… for ${l.name}`}
                  onClick={() => then(lspPickProgram(l.group))}
                >
                  Choose program…
                </button>
                {l.chosen ? (
                  <button type="button" onClick={() => then(lspClearProgram(l.group))}>
                    Use the default
                  </button>
                ) : null}
              </li>
            );
          })}
        </ul>
      )}
      <h4>Folders with language features</h4>
      {folders.length === 0 ? (
        <p className="settings-hint">None yet</p>
      ) : (
        <ul className="settings-list">
          {folders.map((folder) => (
            <li key={folder}>
              <span>{folder}</span>{" "}
              <button
                type="button"
                aria-label={`Turn off ${folder}`}
                onClick={() => then(lspSetFolder(folder, false))}
              >
                Turn off
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export default LanguageSettings;
