import { UNFOLDED_KEY } from "./ToolCard";

export { unfoldedByDefault } from "./ToolCard";
export { useTurnFold } from "./turnFold";

export function setUnfoldedByDefault(on: boolean): void {
  try {
    localStorage.setItem(UNFOLDED_KEY, String(on));
  } catch {}
}
