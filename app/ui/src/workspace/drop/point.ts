// Drop positions come in CSS pixels on macOS and Linux and in device pixels on Windows.
export function dropPoint(p: { x: number; y: number }): { x: number; y: number } {
  const s = /Win/.test(navigator.platform || navigator.userAgent)
    ? window.devicePixelRatio || 1
    : 1;
  return { x: p.x / s, y: p.y / s };
}
