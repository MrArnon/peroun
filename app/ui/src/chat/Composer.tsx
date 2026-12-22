import { useState } from "react";

type Props = {
  disabled: boolean;
  slashCommands: string[];
  onSend: (text: string) => void;
  value: string;
  onChange: (text: string) => void;
};

export function Composer({ disabled, slashCommands, onSend, value, onChange }: Props) {
  const [dismissed, setDismissed] = useState(false);
  const word = value.startsWith("/") && !/\s/.test(value) ? value.slice(1) : null;
  const options =
    word === null || dismissed
      ? []
      : slashCommands.filter((c) => c.replace(/^\//, "").startsWith(word));

  const send = () => {
    const text = value.trim();
    if (!text || disabled) return;
    onSend(text);
    onChange("");
  };

  return (
    <div className="composer">
      {options.length > 0 && (
        <div role="listbox" aria-label="Slash commands" className="slash-list">
          {options.map((c) => (
            <div
              key={c}
              role="option"
              tabIndex={-1}
              aria-selected={false}
              onMouseDown={(e) => {
                e.preventDefault();
                onChange(`/${c.replace(/^\//, "")} `);
              }}
              onKeyDown={() => {}}
            >
              {`/${c.replace(/^\//, "")}`}
            </div>
          ))}
        </div>
      )}
      <textarea
        aria-label="Message"
        value={value}
        disabled={disabled}
        rows={3}
        onChange={(e) => {
          setDismissed(false);
          onChange(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") setDismissed(true);
          else if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            send();
          }
        }}
      />
    </div>
  );
}
