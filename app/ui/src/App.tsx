import { useEffect, useState } from "react";
import "./App.css";
import { ptyClose, ptyOpenResume, sessionParent } from "./api";
import { SessionSidebar } from "./SessionSidebar";
import { StatusBar } from "./StatusBar";
import { TerminalTab } from "./TerminalTab";
import { TranscriptView } from "./TranscriptView";

type Tab = { ptyId: string; sessionId: string };

export default function App() {
  const [selected, setSelected] = useState<string | null>(null);
  const [parentId, setParentId] = useState<string | null>(null);
  const [terminals, setTerminals] = useState<Tab[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setParentId(null);
    if (selected) sessionParent(selected).then(setParentId, () => {});
  }, [selected]);

  const open = (sessionId: string) =>
    ptyOpenResume(sessionId, { cols: 120, rows: 30 }).then(
      (ptyId) => {
        setTerminals((t) => [...t, { ptyId, sessionId }]);
        setActive(ptyId);
      },
      (e) => setError(String(e)),
    );

  const close = (ptyId: string) => {
    ptyClose(ptyId).catch(() => {});
    setTerminals((t) => t.filter((x) => x.ptyId !== ptyId));
    setActive(null);
  };

  return (
    <div className="app">
      <header>
        <h1>Simargl</h1>
      </header>
      <SessionSidebar
        onSelect={(id) => {
          setSelected(id);
          setActive(null);
          setError(null);
        }}
      />
      <main>
        <div className="tabs" role="tablist">
          <button type="button" role="tab" aria-selected={!active} onClick={() => setActive(null)}>
            Transcript
          </button>
          {terminals.map((t) => (
            <span key={t.ptyId} className="tab">
              <button
                type="button"
                role="tab"
                aria-selected={active === t.ptyId}
                onClick={() => setActive(t.ptyId)}
              >
                Terminal {t.sessionId.slice(0, 8)}
              </button>
              <button type="button" aria-label="Close terminal" onClick={() => close(t.ptyId)}>
                ×
              </button>
            </span>
          ))}
        </div>
        {error && <p role="alert">{error}</p>}
        <div className="tab-panels">
          <div className="panel" hidden={!!active}>
            {selected ? (
              <TranscriptView sessionId={selected} parentId={parentId} onOpenTerminal={open} />
            ) : (
              <p>Select a session</p>
            )}
          </div>
          {terminals.map((t) => (
            <div key={t.ptyId} className="panel" hidden={active !== t.ptyId}>
              <TerminalTab ptyId={t.ptyId} />
            </div>
          ))}
        </div>
      </main>
      <StatusBar />
    </div>
  );
}
