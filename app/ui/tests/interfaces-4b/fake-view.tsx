import type { ComponentType } from "react";

// Stand-ins for lazily loaded views and mounted slots: each records its props and names itself.
export const seen: { props: Record<string, Record<string, unknown>> } = { props: {} };

type Props = Record<string, unknown>;

const shown = (name: string, p: Props) => {
  seen.props[name] = p;
  return <p>{`Fake ${name}`}</p>;
};

const ReviewParts = (p: Props) => shown("ReviewParts", p);
const SlideView = (p: Props) => shown("SlideView", p);
const SqlBar = (p: Props) => shown("SqlBar", p);
const SystemPreview = (p: Props) => shown("SystemPreview", p);
const SystemPreviewSlot = (p: Props) => shown("SystemPreviewSlot", p);
const QueryToolSetting = (p: Props) => shown("QueryToolSetting", p);

const VIEWS: Record<string, ComponentType<Props>> = {
  ReviewParts,
  SlideView,
  SqlBar,
  SystemPreview,
  SystemPreviewSlot,
  QueryToolSetting,
};

export const fakeView = (name: string) => {
  const View = VIEWS[name];
  if (!View) throw new Error(`no fake view named ${name}`);
  return { [name]: View, default: View };
};
