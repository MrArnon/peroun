import type { ViewerTabProps } from "./types";

export function ViewerView(_props: ViewerTabProps) {
  return null;
}

// Keeps each kind's chunk built before the views use them.
export { VIEWS } from "./kinds";

export default ViewerView;
