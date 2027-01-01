// jsdom 31 serialises `0` inside a function as `0px` and drops a translate's trailing zero.
const ZERO_ARG = /([(,]\s*)0px(?=\s*[,)])/g;
const TWO_VALUES = /^(-?[\d.]+(?:px|%|em|rem)?)\s+0(?:px)?$/;

function normal(value: string): string {
  const spaced = value.trim().replace(/\s+/g, " ");
  return spaced.replace(ZERO_ARG, "$10").replace(TWO_VALUES, "$1");
}

export function sameCss(a: string, b: string): boolean {
  return normal(a) === normal(b);
}
