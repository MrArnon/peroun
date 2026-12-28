import type { SlideLayout, SlideLayoutDeck, SlideShape } from "../../src/api";

type Text = NonNullable<Extract<SlideShape, { kind: "box" }>["text"]>;
type Paragraph = Text["paragraphs"][number];
type Run = Paragraph["runs"][number];

export const run = (text: string, over: Partial<Run> = {}): Run => ({
  text,
  size: 18,
  bold: false,
  italic: false,
  underline: false,
  colour: null,
  font: null,
  ...over,
});

export const para = (runs: Run[], over: Partial<Paragraph> = {}): Paragraph => ({
  align: "left",
  level: 0,
  indent: 0,
  bullet: null,
  runs,
  ...over,
});

export const textBody = (paragraphs: Paragraph[], over: Partial<Text> = {}): Text => ({
  insets: [91440, 45720, 91440, 45720],
  anchor: "top",
  fontScale: 1,
  paragraphs,
  ...over,
});

const frame = { x: 0, y: 0, w: 914400, h: 914400, rotation: 0, flipH: false, flipV: false };

export const box = (over: Record<string, unknown> = {}): SlideShape =>
  ({
    ...frame,
    kind: "box",
    geometry: "rect",
    fill: null,
    line: null,
    text: null,
    ...over,
  }) as SlideShape;

export const picture = (part: string, over: Record<string, unknown> = {}): SlideShape =>
  ({ ...frame, kind: "picture", part, crop: [0, 0, 0, 0], ...over }) as SlideShape;

export const layoutSlide = (number: number, over: Partial<SlideLayout> = {}): SlideLayout => ({
  number,
  hidden: false,
  background: null,
  shapes: [],
  notes: null,
  ...over,
});

export const layoutDeck = (
  slides: SlideLayout[],
  over: Partial<SlideLayoutDeck> = {},
): SlideLayoutDeck => ({
  width: 9_144_000,
  height: 6_858_000,
  slides,
  truncated: false,
  ...over,
});
