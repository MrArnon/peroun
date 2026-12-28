import { useSyncExternalStore } from "react";
import type { Change } from "../../api";

export type Side = "new" | "old";
export type ReviewComment = {
  id: string;
  side: Side;
  from: number;
  to: number;
  text: string;
  quoted: string[];
};
// id: the comment being edited
export type Draft = { side: Side; from: number; to: number; id: string | null };
// pending: a reject waits for its answer, then for the reload after it
export type ReviewState = {
  comments: ReviewComment[];
  draft: Draft | null;
  reject: Change | null;
  pending: "answer" | "reload" | null;
};

type Store = {
  state: ReviewState;
  listeners: Set<() => void>;
  anchors: Map<string, HTMLElement>;
  refs: Map<string, (el: HTMLElement | null) => void>;
  placed: number;
  placedListeners: Set<() => void>;
  used: boolean;
  sub: (l: () => void) => () => void;
  subPlaced: (l: () => void) => () => void;
};

// Per open file: the view draws the lines, the lazy parts draw the comments under them.
const stores = new Map<string, Store>();
const EMPTY: ReviewState = { comments: [], draft: null, reject: null, pending: null };

const listen = (set: Set<() => void>) => (l: () => void) => {
  set.add(l);
  return () => {
    set.delete(l);
  };
};

// A store nobody listens to any more and that holds nothing goes when another is made.
const idle = (s: Store) =>
  s.used &&
  s.listeners.size === 0 &&
  s.placedListeners.size === 0 &&
  s.state.comments.length === 0 &&
  s.state.draft == null &&
  s.state.reject == null &&
  s.state.pending == null;

function storeFor(id: string): Store {
  let s = stores.get(id);
  if (!s) {
    for (const [key, old] of stores) if (idle(old)) stores.delete(key);
    const listeners = new Set<() => void>();
    const placedListeners = new Set<() => void>();
    const store: Store = {
      state: EMPTY,
      listeners,
      anchors: new Map(),
      refs: new Map(),
      placed: 0,
      placedListeners,
      used: false,
      sub: (l) => {
        store.used = true;
        return listen(listeners)(l);
      },
      subPlaced: listen(placedListeners),
    };
    s = store;
    stores.set(id, s);
  }
  return s;
}

export const reviewStoreCount = () => stores.size;

const notify = (set: Set<() => void>) => {
  for (const l of [...set]) l();
};

export const reviewState = (id: string) => stores.get(id)?.state ?? EMPTY;

export function updateReview(id: string, patch: Partial<ReviewState>) {
  const s = storeFor(id);
  s.state = { ...s.state, ...patch };
  notify(s.listeners);
}

export function useReview(id: string): ReviewState {
  const s = storeFor(id);
  return useSyncExternalStore(s.sub, () => s.state);
}

/** A stable ref for the place under a line ("n12", "o13") where its comments go. */
export function anchorRef(id: string, key: string) {
  const s = storeFor(id);
  let ref = s.refs.get(key);
  if (!ref) {
    ref = (el) => {
      if (el) s.anchors.set(key, el);
      else if (s.anchors.get(key)) s.anchors.delete(key);
      s.placed++;
      notify(s.placedListeners);
    };
    s.refs.set(key, ref);
  }
  return ref;
}

/** The places drawn now; changes whenever one comes or goes. */
export function useAnchors(id: string): Map<string, HTMLElement> {
  const s = storeFor(id);
  useSyncExternalStore(s.subPlaced, () => s.placed);
  return s.anchors;
}
