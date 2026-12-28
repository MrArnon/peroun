export function paneColumns(sizes: number[]): string {
  return `repeat(${sizes.length}, minmax(0, 1fr))`;
}
