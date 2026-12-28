import { PANE_MIN_PX } from "../../releaseLimits";

export const DIVIDER_PX = 4;

export const sumOf = (xs: number[]) => xs.reduce((a, b) => a + b, 0);

export const paneMinimum = (rowPx: number, count: number) => Math.min(PANE_MIN_PX, rowPx / count);

export const normalised = (sizes: number[]) => {
  const total = sumOf(sizes);
  return sizes.map((s) => (s / total) * sizes.length);
};

/** Raises every pane below the minimum to it, taking the width from the panes above it. */
export function clampWeights(sizes: number[], rowPx: number): number[] {
  if (sizes.length < 2 || !(rowPx > 0)) return sizes;
  const min = paneMinimum(rowPx, sizes.length);
  const total = sumOf(sizes);
  const widths = sizes.map((s) => (s / total) * rowPx);
  const short = sumOf(widths.map((w) => Math.max(0, min - w)));
  if (short < 0.01) return sizes;
  const spare = sumOf(widths.map((w) => Math.max(0, w - min)));
  const fitted = widths.map((w) => (w < min ? min : w - ((w - min) * short) / spare));
  return normalised(fitted);
}
