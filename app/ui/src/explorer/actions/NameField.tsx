import { useEffect, useId, useRef, useState } from "react";
import { MAX_NAME_BYTES } from "../../editor/editorApi";
import { messageOf } from "../useFolders";

const RESERVED = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i;

export const onWindows = () => /Win/.test(navigator.platform || navigator.userAgent);

// The core checks again; this mirror only explains early.
export function nameProblem(name: string, windows = onWindows()): string | null {
  if (name === "") return null;
  if (new TextEncoder().encode(name).length > MAX_NAME_BYTES)
    return `A name has at most ${MAX_NAME_BYTES} bytes`;
  if (name === "." || name === "..") return "This name is taken by the system";
  if (/[/\\]/.test(name)) return "A name has no / or \\";
  // biome-ignore lint/suspicious/noControlCharactersInRegex: control characters are refused
  if (/[\u0000-\u001f\u007f-\u009f]/.test(name)) return "A name has no control characters";
  if (name.toLowerCase() === ".git") return "Peroun leaves .git to git";
  if (windows) {
    if (/[<>:"|?*]/.test(name)) return 'A name here has none of < > : " | ? *';
    if (/[. ]$/.test(name)) return "A name here does not end with a dot or a space";
    if (RESERVED.test(name)) return "The system keeps this name for a device";
  }
  return null;
}

type Props = {
  label: string;
  value: string;
  // A folder's or a dot file's whole name is selected, else up to its last dot.
  whole: boolean;
  depth: number;
  submit: (name: string) => Promise<unknown>;
  // `left` when focus went elsewhere, which keeps it there.
  cancel: (left?: boolean) => void;
};

export function NameField(p: Props) {
  const [value, setValue] = useState(p.value);
  const [refused, setRefused] = useState<string | null>(null);
  const [tried, setTried] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const busy = useRef(false);
  const line = useId();
  const problem = nameProblem(value);
  const shown = refused ?? problem ?? (tried && value === "" ? "A name cannot be empty" : null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: once, when the field opens
  useEffect(() => {
    const el = input.current;
    if (!el) return;
    el.focus();
    const dot = p.value.lastIndexOf(".");
    el.setSelectionRange(0, p.whole || dot <= 0 ? p.value.length : dot);
  }, []);

  const send = () => {
    if (value === "") return setTried(true);
    if (busy.current || problem) return;
    if (value === p.value) return p.cancel();
    busy.current = true;
    // After a success the field is closing, so a late blur cancels nothing.
    p.submit(value).then(
      () => {},
      (e) => {
        busy.current = false;
        setRefused(messageOf(e));
        input.current?.focus();
      },
    );
  };

  return (
    <fieldset className="explorer-field" style={{ paddingInlineStart: `${p.depth - 1}em` }}>
      <input
        ref={input}
        type="text"
        aria-label={p.label}
        aria-invalid={shown ? true : undefined}
        aria-describedby={shown ? line : undefined}
        spellCheck={false}
        value={value}
        onChange={(e) => {
          setRefused(null);
          setValue(e.target.value);
        }}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") {
            e.preventDefault();
            send();
          } else if (e.key === "Escape") {
            e.preventDefault();
            p.cancel();
          }
        }}
        onBlur={() => {
          if (!busy.current) p.cancel(true);
        }}
      />
      {shown && (
        <p id={line} className="explorer-field-line">
          {shown}
        </p>
      )}
    </fieldset>
  );
}
