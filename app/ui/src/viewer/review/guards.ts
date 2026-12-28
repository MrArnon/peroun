// The checks a viewer tab's close awaits, by path: a review asks before its comments go.
const asks = new Map<string, () => Promise<boolean>>();

export function setReviewAsk(path: string, ask: (() => Promise<boolean>) | null): void {
  if (ask) asks.set(path, ask);
  else asks.delete(path);
}

export const reviewAsk = (path: string) => asks.get(path) ?? null;
