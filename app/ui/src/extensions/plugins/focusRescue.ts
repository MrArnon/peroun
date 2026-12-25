import { useCallback, useEffect, useRef } from "react";

type Pick = () => HTMLElement | null;
type Plan = { anchor: Element; pick: Pick; watch: MutationObserver };

const focusLost = () => {
  const active = document.activeElement;
  return !active || active === document.body;
};

const rowTarget = (row: Element | null) =>
  row?.isConnected ? row.querySelector<HTMLElement>("[data-row-focus], button") : null;

export const neighbour = (row: Element, fallback: () => HTMLElement | null | undefined) => {
  const next = row.nextElementSibling;
  const prev = row.previousElementSibling;
  return () => rowTarget(next) ?? rowTarget(prev) ?? fallback() ?? null;
};

// React may drop the focused control in a later commit than the one that started the action.
export function useFocusRescue() {
  const plan = useRef<Plan | null>(null);

  const disarm = useCallback(() => {
    plan.current?.watch.disconnect();
    plan.current = null;
  }, []);

  const arm = useCallback(
    (anchor: Element | null | undefined, pick: Pick) => {
      disarm();
      if (!anchor) return;
      const watch = new MutationObserver(() => {
        if (anchor.isConnected || !focusLost()) return;
        disarm();
        pick()?.focus();
      });
      watch.observe(document.body, { childList: true, subtree: true });
      plan.current = { anchor, pick, watch };
    },
    [disarm],
  );

  useEffect(() => {
    const moved = (e: FocusEvent) => {
      if (plan.current && !plan.current.anchor.contains(e.target as Node)) disarm();
    };
    document.addEventListener("focusin", moved);
    return () => {
      document.removeEventListener("focusin", moved);
      disarm();
    };
  }, [disarm]);

  return { arm, disarm };
}
