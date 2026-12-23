import { type ReactNode, useId } from "react";

export type FieldText = {
  /** For the control's `aria-describedby`: the help, then the error while there is one. */
  describedBy: string;
  invalid: true | undefined;
  note: ReactNode;
};

export function useFieldText(help: string, error: string | null, extra?: string): FieldText {
  const id = useId();
  const helpId = `${id}-help`;
  const errorId = `${id}-error`;
  return {
    describedBy: [helpId, extra, error ? errorId : null].filter(Boolean).join(" "),
    invalid: error ? true : undefined,
    note: (
      <>
        <span id={helpId} className="field-help">
          {help}
        </span>
        {error && (
          <span id={errorId} className="field-error">
            {error}
          </span>
        )}
      </>
    ),
  };
}
