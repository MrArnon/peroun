import type { JSX } from "react";
import type { ShownAsk } from "./signal";

export default function NoticeSlot(_props: {
  asks: ShownAsk[];
  onShow: (sessionKey: string) => void;
}): JSX.Element | null {
  return null;
}
