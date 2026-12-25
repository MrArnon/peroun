const CHAR_PX = 7.5;
const PADDING_PX = 16;
const MIN_PX = 60;
const MAX_PX = 400;

const size = (chars: number) =>
  Math.round(Math.min(MAX_PX, Math.max(MIN_PX, chars * CHAR_PX + PADDING_PX)));

export function columnWidths(names: string[], rows: (string | null)[][]): number[] {
  return names.map((name, column) => {
    let longest = name.length;
    for (const row of rows.slice(0, 200)) longest = Math.max(longest, row[column]?.length ?? 0);
    return size(longest);
  });
}

export function cellAddress(row: number, column: number): string {
  let letters = "";
  for (let n = column + 1; n > 0; n = Math.floor((n - 1) / 26)) {
    letters = String.fromCharCode(65 + ((n - 1) % 26)) + letters;
  }
  return `${letters}${row + 1}`;
}

export const numberColumnWidth = (rows: number) => size(String(Math.max(rows, 1)).length);
