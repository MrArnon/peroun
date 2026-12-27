import { useState } from "react";
import { configOpen } from "../configApi";
import type { ConfigOverview, Level } from "../types";
import { errorText, LEVEL_WORDS, TEXT_SECRET_FILE, Text, writableLevels } from "./text";

type Props = { overview: ConfigOverview; openEditor(path: string): void };

/** Per writable level with a settings file, "Open as text", or why it opens only in the forms. */
export function OtherKeysText({ overview, openEditor }: Props) {
  const [errors, setErrors] = useState<Partial<Record<Level, string>>>({});
  const writable = writableLevels(overview);
  const files = overview.settings.filter((s) => s.itemId !== null && writable.includes(s.level));
  if (files.length === 0) return null;

  const openText = (level: Level, itemId: string) => {
    setErrors((e) => ({ ...e, [level]: undefined }));
    configOpen(itemId).then(openEditor, (e: unknown) =>
      setErrors((all) => ({ ...all, [level]: errorText(e) })),
    );
  };

  return (
    <ul className="cfg-as-text">
      {files.map((s) => {
        const word = LEVEL_WORDS[s.level];
        const error = errors[s.level];
        return (
          <li key={s.level}>
            <span className="cfg-level-word">{word}</span>
            {s.secret ? ": " : " "}
            {s.secret ? (
              <span className="cfg-line">{TEXT_SECRET_FILE}</span>
            ) : (
              <button
                type="button"
                className="cfg-button"
                aria-label={`Open as text, ${word} level`}
                onClick={() => openText(s.level, s.itemId as string)}
              >
                Open as text
              </button>
            )}
            {error && (
              <span className="cfg-error">
                {" "}
                <Text text={error} />
              </span>
            )}
          </li>
        );
      })}
    </ul>
  );
}
