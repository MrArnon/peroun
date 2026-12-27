import { useEffect, useRef } from "react";
import { ConfigFormsSlot } from "../ConfigFormsSlot";
import { HookEditorSlot } from "../HookEditorSlot";
import type { ConfigOverview } from "../types";
import type { Drill, OpenDrill } from "./drill";
import { LEVEL_WORDS } from "./text";

type Props = {
  drill: Drill;
  overview: ConfigOverview;
  open: OpenDrill;
  onBack(): void;
  onDone(saved: boolean): void;
};

export function DrillView({ drill, overview, open, onBack, onDone }: Props) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (drill) heading.current?.focus();
  }, [drill]);
  return (
    <div className="cfg-drill">
      <button type="button" className="cfg-button" onClick={onBack}>
        Back
      </button>
      <h2 ref={heading} tabIndex={-1}>
        {drill.title}
      </h2>
      {drill.kind === "pick" && (
        <>
          <p className="cfg-line">Choose the level</p>
          <ul className="cfg-pick">
            {drill.levels.map((level) => (
              <li key={level}>
                <button
                  type="button"
                  className="cfg-button"
                  onClick={() => open(drill.make(level))}
                >
                  {LEVEL_WORDS[level]}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      {drill.kind === "form" && (
        <ConfigFormsSlot form={drill.form} overview={overview} onDone={onDone} />
      )}
      {drill.kind === "hook" && (
        <HookEditorSlot request={drill.request} overview={overview} onDone={onDone} />
      )}
    </div>
  );
}
