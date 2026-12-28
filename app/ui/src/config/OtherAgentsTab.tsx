import { useEffect, useRef, useState } from "react";
import { configOtherAgents } from "./configApi";
import { AgentList } from "./others/AgentList";
import { OtherTextPane } from "./others/OtherTextPane";
import { TEXT_OTHERS_READ_ONLY } from "./others/words";
import type { OtherAgents, OtherFile } from "./types";
import { errorText, Text } from "./view/text";

export function OtherAgentsTab({ folder }: { folder: string | null }) {
  const [answer, setAnswer] = useState<OtherAgents | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chosen, setChosen] = useState<OtherFile | null>(null);
  const opener = useRef<HTMLElement | null>(null);

  useEffect(() => {
    let alive = true;
    setAnswer(null);
    setError(null);
    setChosen(null);
    configOtherAgents(folder).then(
      (a) => alive && setAnswer(a),
      (e: unknown) => alive && setError(errorText(e)),
    );
    return () => {
      alive = false;
    };
  }, [folder]);

  useEffect(() => {
    if (chosen !== null || !opener.current) return;
    opener.current.focus();
    opener.current = null;
  }, [chosen]);

  return (
    <>
      {chosen !== null && <OtherTextPane file={chosen} onBack={() => setChosen(null)} />}
      <div className="cfg-tab" hidden={chosen !== null}>
        <p className="cfg-line">{TEXT_OTHERS_READ_ONLY}</p>
        {error !== null && (
          <p className="cfg-error" role="alert">
            <Text text={error} />
          </p>
        )}
        {answer === null ? (
          error === null && <p role="status">Reading other agents' files…</p>
        ) : (
          <AgentList
            agents={answer.agents}
            onChoose={(file, from) => {
              opener.current = from;
              setChosen(file);
            }}
          />
        )}
      </div>
    </>
  );
}
