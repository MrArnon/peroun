import { useEffect, useId, useRef, useState } from "react";
import type { SearchResults } from "../api";
import { visibleText } from "../changes/visible";
import { filesSearch } from "../editor/editorApi";
import { Results } from "./Results";
import "./search.css";
import type { SearchProps } from "./SearchSlot";

export const SEARCH_DELAY_MS = 300;

const TOGGLES = [
  ["matchCase", "Match case", "Aa"],
  ["wholeWord", "Whole word", "ab"],
  ["regex", "Regular expression", ".*"],
] as const;

type Flags = { matchCase: boolean; wholeWord: boolean; regex: boolean };

export function SearchPanel({ folder, openFile }: SearchProps) {
  const uid = useId();
  const [text, setText] = useState("");
  const [include, setInclude] = useState("");
  const [flags, setFlags] = useState<Flags>({ matchCase: false, wholeWord: false, regex: false });
  const [answer, setAnswer] = useState<{
    id: number;
    folder: string;
    results: SearchResults | null;
    failed: string | null;
  } | null>(null);
  const [running, setRunning] = useState(false);
  const seq = useRef(0);
  const { matchCase, wholeWord, regex } = flags;

  useEffect(() => {
    const id = ++seq.current;
    setRunning(false);
    if (!folder || !text) {
      setAnswer(null);
      return;
    }
    const query = { text, matchCase, wholeWord, regex, include: include || null };
    const timer = setTimeout(() => {
      setRunning(true);
      const done = (results: SearchResults | null, failed: string | null) => {
        if (id !== seq.current) return;
        setRunning(false);
        setAnswer({ id, folder, results, failed });
      };
      filesSearch(folder, query).then(
        (results) => done(results, null),
        (e: unknown) => done(null, e instanceof Error ? e.message : String(e)),
      );
    }, SEARCH_DELAY_MS);
    return () => clearTimeout(timer);
  }, [folder, text, matchCase, wholeWord, regex, include]);

  return (
    <section className="search" aria-label="Search">
      <div className="search-head">
        <input
          type="search"
          aria-label="Search"
          autoComplete="off"
          spellCheck={false}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        {TOGGLES.map(([key, label, glyph]) => (
          <button
            key={key}
            type="button"
            className="search-toggle"
            aria-label={label}
            title={label}
            aria-pressed={flags[key]}
            onClick={() => setFlags((f) => ({ ...f, [key]: !f[key] }))}
          >
            {glyph}
          </button>
        ))}
      </div>
      <label className="search-include" htmlFor={`${uid}i`}>
        Files to include
      </label>
      <input
        id={`${uid}i`}
        type="text"
        className="search-include-field"
        placeholder="e.g. src/**/*.ts"
        autoComplete="off"
        spellCheck={false}
        value={include}
        onChange={(e) => setInclude(e.target.value)}
      />
      {!folder && <p className="search-note">Open a session or a repository first</p>}
      {running && (
        <p role="status" className="search-note">
          Searching…
        </p>
      )}
      {answer?.folder === folder && answer.failed !== null && (
        <div className="search-summary">
          <div role="status">
            <p>Search failed</p>
            {answer.failed ? <p>{visibleText(answer.failed)}</p> : null}
          </div>
        </div>
      )}
      {answer?.folder === folder && answer.results && (
        <Results
          key={answer.id}
          results={answer.results}
          onOpen={(path, hit) =>
            openFile(`${answer.folder}/${path}`, {
              edit: true,
              line: hit.line,
              column: hit.column + 1,
            })
          }
        />
      )}
    </section>
  );
}

export default SearchPanel;
