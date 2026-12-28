import type { RefObject } from "react";

export function useTreeDrop(
  _box: RefObject<HTMLElement | null>,
  _target: {
    sessionKey: string;
    cwd?: string;
    onAttach: (paths: string[]) => void;
    onInsert: (text: string) => void;
  },
): void {}
