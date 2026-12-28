export { clampWeights } from "./clampWeights";

export function paneColumns(sizes: number[]): string {
  return sizes.map((w) => `minmax(0, ${w}fr)`).join(" 4px ");
}
