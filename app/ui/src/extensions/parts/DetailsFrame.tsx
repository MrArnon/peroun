import { type ReactNode, useEffect, useRef } from "react";
import { ExtIcon } from "../icons";

type Props = { title: string; backLabel: string; onBack: () => void; children: ReactNode };

export function DetailsFrame({ title, backLabel, onBack, children }: Props) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  return (
    <section className="ext-details" aria-label={title}>
      <button type="button" className="ext-back" onClick={onBack}>
        <ExtIcon name="back" />
        {backLabel}
      </button>
      <h3 ref={heading} tabIndex={-1} className="ext-details-title">
        {title}
      </h3>
      {children}
    </section>
  );
}
