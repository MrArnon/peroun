import { useEffect, useRef, useState } from "react";

type Props = { count: number; onGo: (index: number) => void; onClose: () => void };

export function GoToLine({ count, onGo, onClose }: Props) {
  const [value, setValue] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const label = `Line (1–${count.toLocaleString("en-US")})`;

  useEffect(() => field.current?.focus(), []);

  return (
    <div className="code-goto">
      <input
        ref={field}
        type="text"
        inputMode="numeric"
        aria-label={label}
        placeholder={label}
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            const line = Number(value.trim());
            if (Number.isInteger(line) && line >= 1 && line <= count) onGo(line - 1);
          } else if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            onClose();
          }
        }}
      />
    </div>
  );
}
