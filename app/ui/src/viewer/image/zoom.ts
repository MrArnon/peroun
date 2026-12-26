export const ZOOM_STEPS: readonly number[] = [0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4, 8];

const EPS = 1e-6;

export function nextZoom(current: number, direction: 1 | -1): number {
  if (direction > 0) return ZOOM_STEPS.find((s) => s > current + EPS) ?? ZOOM_STEPS.at(-1) ?? 1;
  return [...ZOOM_STEPS].reverse().find((s) => s < current - EPS) ?? ZOOM_STEPS[0];
}

export function fitScale(
  natural: { w: number; h: number },
  view: { w: number; h: number },
): number {
  if (natural.w <= 0 || natural.h <= 0 || view.w <= 0 || view.h <= 0) return 1;
  return Math.min(1, view.w / natural.w, view.h / natural.h);
}

export const percent = (scale: number) => `${Math.round(scale * 100)}%`;
