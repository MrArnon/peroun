import { useId, useState } from "react";

type Props = {
  disabled: boolean;
  slashCommands: string[];
  onSend: (text: string) => void;
  value: string;
  onChange: (text: string) => void;
};

const bare = (c: string) => c.replace(/^\//, "");

export function Composer({ disabled, slashCommands, onSend, value, onChange }: Props) {
  const [dismissed, setDismissed] = useState(false);
  const [active, setActive] = useState(0);
  const listId = useId();
  const word = value.startsWith("/") && !/\s/.test(value) ? value.slice(1) : null;
  const options =
    word === null || dismissed ? [] : slashCommands.filter((c) => bare(c).startsWith(word));
  const open = options.length > 0;
  const current = Math.min(active, Math.max(options.length - 1, 0));
  const optionId = (n: number) => `${listId}-opt-${n}`;

  const accept = (c: string) => {
    onChange(`/${bare(c)} `);
    setActive(0);
  };

  const send = () => {
    const text = value.trim();
    if (!text || disabled) return;
    onSend(text);
    onChange("");
  };

  return (
    <div className="composer">
      {open && (
        <div role="listbox" id={listId} aria-label="Slash commands" className="slash-list">
          {options.map((c, n) => (
            <div
              key={c}
              id={optionId(n)}
              role="option"
              tabIndex={-1}
              aria-selected={n === current}
              onMouseDown={(e) => {
                e.preventDefault();
                accept(c);
              }}
              onKeyDown={() => {}}
            >
              {`/${bare(c)}`}
            </div>
          ))}
        </div>
      )}
      {/* biome-ignore lint/a11y/useAriaPropsSupportedByRole: combobox state on the message box */}
      <textarea
        aria-label="Message"
        aria-controls={open ? listId : undefined}
        aria-expanded={open}
        aria-activedescendant={open ? optionId(current) : undefined}
        value={value}
        disabled={disabled}
        rows={3}
        onChange={(e) => {
          setDismissed(false);
          setActive(0);
          onChange(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing || e.keyCode === 229) return;
          if (open) {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              const step = e.key === "ArrowDown" ? 1 : options.length - 1;
              setActive((current + step) % options.length);
              return;
            }
            if ((e.key === "Enter" && !e.shiftKey) || e.key === "Tab") {
              e.preventDefault();
              accept(options[current]);
              return;
            }
            if (e.key === "Escape") {
              e.preventDefault();
              setDismissed(true);
              return;
            }
          }
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            send();
          }
        }}
      />
    </div>
  );
}
