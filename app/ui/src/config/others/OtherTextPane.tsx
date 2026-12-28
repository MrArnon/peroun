import { useEffect, useRef, useState } from "react";
import { visibleLines, withMarks } from "../../changes/visible";
import { configOtherText } from "../configApi";
import type { OtherFile, OtherText } from "../types";
import { Code, errorText, Text } from "../view/text";
import { OTHER_LEVEL_WORDS, TEXT_OTHERS_READ_ONLY } from "./words";

const hiddenLine = (n: number) => (n === 1 ? "1 value hidden" : `${n} values hidden`);

const TextBlock = ({ label, text }: { label: string; text: string }) => (
  // biome-ignore lint/a11y/useSemanticElements: the region is the scroll container, and a pre keeps the spacing
  <pre
    className="cfg-other-text"
    // biome-ignore lint/a11y/noNoninteractiveTabindex: the webview gives a scroll container no focus, so keys could not scroll it
    tabIndex={0}
    role="region"
    aria-label={`Text of ${withMarks(label)}`}
  >
    {visibleLines(text)}
  </pre>
);

/** An other agent's file as masked text, read-only, with hidden characters shown as marks. */
export function OtherTextPane({ file, onBack }: { file: OtherFile; onBack(): void }) {
  const heading = useRef<HTMLHeadingElement>(null);
  const [text, setText] = useState<OtherText | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => heading.current?.focus(), []);
  useEffect(() => {
    let alive = true;
    configOtherText(file.id).then(
      (t) => alive && setText(t),
      (e: unknown) => alive && setError(errorText(e)),
    );
    return () => {
      alive = false;
    };
  }, [file.id]);
  return (
    <div className="cfg-drill">
      <button type="button" className="cfg-button" onClick={onBack}>
        Back
      </button>
      <h2 ref={heading} tabIndex={-1}>
        <Text text={file.label} />
      </h2>
      <p className="cfg-line">
        {OTHER_LEVEL_WORDS[file.level]} <Code text={file.path} />
      </p>
      <p className="cfg-line">{TEXT_OTHERS_READ_ONLY}</p>
      {error !== null && (
        <p className="cfg-error" role="alert">
          <Text text={error} />
        </p>
      )}
      {text === null
        ? error === null && <p role="status">Reading the file…</p>
        : [
            text.masked > 0 && (
              <p key="masked" className="cfg-line">
                {hiddenLine(text.masked)}
              </p>
            ),
            text.cut && (
              <p key="cut" className="cfg-warn">
                Cut at 1 MiB
              </p>
            ),
            <TextBlock key="text" label={file.label} text={text.text} />,
          ]}
    </div>
  );
}
