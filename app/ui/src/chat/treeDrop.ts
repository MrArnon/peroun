import { type RefObject, useEffect, useRef } from "react";

export type TreeDropBox = {
  sessionKey: string;
  cwd?: string;
  onAttach: (paths: string[]) => void;
  onInsert: (text: string) => void;
};

// Read by the tree drag when it looks for the box under the pointer.
export const treeBoxes = new Map<RefObject<HTMLElement | null>, RefObject<TreeDropBox>>();

export function useTreeDrop(box: RefObject<HTMLElement | null>, target: TreeDropBox): void {
  const latest = useRef(target);
  latest.current = target;
  useEffect(() => {
    treeBoxes.set(box, latest);
    return () => {
      treeBoxes.delete(box);
    };
  }, [box]);
}
