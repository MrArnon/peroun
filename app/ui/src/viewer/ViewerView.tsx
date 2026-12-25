import type { ViewerTabProps } from "./types";

export function ViewerView(_props: ViewerTabProps) {
  return null;
}

// Keeps each kind's chunk built, and the lazy-only wrappers in this chunk, before the views use them.
export { VIEWS } from "./kinds";
export * as viewerApi from "./viewerApi";

export default ViewerView;
