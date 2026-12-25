import { type ReactNode, useEffect, useRef } from "react";
import { ExtIcon } from "../icons";

type Props = {
  title: string;
  backLabel: string;
  onBack: () => void;
  children: ReactNode;
  focusOnOpen?: boolean;
};

export function DetailsFrame({ title, backLabel, onBack, children, focusOnOpen = true }: Props) {
  const heading = useRef<HTMLHeadingElement>(null);
  const takeFocus = useRef(focusOnOpen);
  useEffect(() => {
    if (takeFocus.current) heading.current?.focus();
  }, []);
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
