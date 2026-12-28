import { render, within } from "@testing-library/react";
import { type RefObject, useState } from "react";
import PaneDividers from "../../src/workspace/panes/PaneDividers";
import { domRect } from "./helpers";

export type Mounted = {
  root: HTMLElement;
  calls: number[][];
  sizes: () => number[];
  divider: (n: number) => HTMLElement;
  unmount: () => void;
};

type HarnessProps = {
  initial: number[];
  root: RefObject<HTMLElement | null>;
  sent: (next: number[]) => void;
  apply: boolean;
};

function Harness({ initial, root, sent, apply }: HarnessProps) {
  const [sizes, setSizes] = useState(initial);
  const onResize = (next: number[]) => {
    sent(next);
    if (apply) setSizes(next);
  };
  return <PaneDividers sizes={sizes} onResize={onResize} root={root} />;
}

// `apply: false` keeps the props as given, so each drag starts from them and only its own call
// is read back.
export function mountDividers(
  initial: number[],
  rowWidth: number,
  { apply = true }: { apply?: boolean } = {},
): Mounted {
  const root = document.createElement("div");
  root.getBoundingClientRect = () => domRect(0, rowWidth);
  document.body.appendChild(root);
  const ref = { current: root };
  const calls: number[][] = [];
  let current = initial;
  const sent = (next: number[]) => {
    calls.push(next);
    if (apply) current = next;
  };
  const view = render(<Harness initial={initial} root={ref} sent={sent} apply={apply} />, {
    container: root,
  });
  return {
    root,
    calls,
    sizes: () => current,
    divider: (n: number) =>
      within(root).getByRole("separator", { name: `Resize panes ${n} and ${n + 1}` }),
    unmount: () => {
      view.unmount();
      root.remove();
    },
  };
}
