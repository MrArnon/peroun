import type { AgentState } from "../api";
import { moveQueue } from "./queue";
import { type ChatAction, type ChatState, initialChatState, reduce } from "./reducer";

export type HistoryEntry = { seq: number; event: ChatAction };

type Logged = { seq: number | undefined; action: ChatAction };

type Entry = {
  state: ChatState;
  lastSeq: number;
  // Kept until the host's history is in, so events seen meanwhile are applied after it.
  log: Logged[] | null;
  listeners: Set<() => void>;
  /** The unsent message, kept here so a view remounted elsewhere keeps it. */
  draft: string;
};

const LOG_LIMIT = 2000;

/** Chat state per session key, kept above the pane tree so a remounted view loses nothing. */
export type ChatStore = {
  get(key: string): ChatState;
  dispatch(key: string, action: ChatAction, seq?: number): void;
  /**
   * Rebuilds a session from the host's history, then reapplies newer events seen meanwhile.
   * `seed` comes first, for what the host knows of the start but did not record as an event.
   */
  hydrate(key: string, history: HistoryEntry[], hostState?: AgentState, seed?: ChatAction[]): void;
  /** Stops waiting for history: the session started in this window, or history is unavailable. */
  settle(key: string, hostState?: AgentState): void;
  /** Starts `to` from `from`'s transcript, as when a closed session is restarted. */
  carry(from: string, to: string, notice: string, fresh?: boolean): void;
  subscribe(key: string, listener: () => void): () => void;
  draft(key: string): string;
  setDraft(key: string, text: string): void;
};

const busy = (s: AgentState | undefined) => s === "running" || s === "waiting";

export function createChatStore(): ChatStore {
  const entries = new Map<string, Entry>();

  const entry = (key: string): Entry => {
    let e = entries.get(key);
    if (!e) {
      e = { state: initialChatState(), lastSeq: 0, log: [], listeners: new Set(), draft: "" };
      entries.set(key, e);
    }
    return e;
  };

  const notify = (e: Entry) => {
    for (const l of [...e.listeners]) l();
  };

  const withHostState = (state: ChatState, hostState?: AgentState): ChatState =>
    busy(hostState) && !state.running && !state.closed ? { ...state, running: true } : state;

  return {
    get: (key) => entry(key).state,
    dispatch(key, action, seq) {
      const e = entry(key);
      if (seq !== undefined && seq <= e.lastSeq) return;
      if (seq !== undefined) e.lastSeq = seq;
      if (e.log) {
        e.log.push({ seq, action });
        if (e.log.length > LOG_LIMIT) e.log.shift();
      }
      e.state = reduce(e.state, action);
      notify(e);
    },
    hydrate(key, history, hostState, seed = []) {
      const e = entry(key);
      const sorted = [...history].sort((a, b) => a.seq - b.seq);
      let state = seed.reduce(reduce, initialChatState());
      let last = 0;
      for (const h of sorted) {
        if (h.seq <= last) continue;
        state = reduce(state, h.event);
        last = h.seq;
      }
      // Returned texts in the history were already handed to a message box.
      state = { ...state, returnedTexts: undefined };
      // Without its prompt the history was cut short, so the host's word on running counts.
      if (!sorted.some((h) => h.event.kind === "userPrompt"))
        state = withHostState(state, hostState);
      for (const l of e.log ?? []) {
        if (l.seq === undefined || l.seq > last) state = reduce(state, l.action);
      }
      e.lastSeq = Math.max(e.lastSeq, last);
      e.log = null;
      e.state = state;
      notify(e);
    },
    settle(key, hostState) {
      const e = entry(key);
      e.log = null;
      const next = withHostState(e.state, hostState);
      if (next !== e.state) {
        e.state = next;
        notify(e);
      }
    },
    carry(from, to, notice, fresh) {
      const source = entry(from);
      const old = source.state;
      const e = entry(to);
      if (!e.draft) e.draft = source.draft;
      source.draft = "";
      const lost = moveQueue(from, to);
      // The mode is the new agent's to report; the old one would show a mode it may not be in.
      e.state = reduce(
        {
          ...(fresh ? e.state : old),
          items: fresh ? e.state.items : [...old.items, ...e.state.items],
          running: false,
          closed: false,
          mode: e.state.mode,
          modeFromSettings: e.state.modeFromSettings,
          modeNote: e.state.modeNote,
          requestedMode: e.state.requestedMode,
          commands: e.state.commands,
          models: e.state.models,
          model: e.state.model,
          effort: e.state.effort,
          context: e.state.context,
        },
        {
          kind: "notice",
          text: lost ? `${notice}. Queued attachments were dropped; attach them again.` : notice,
        },
      );
      notify(e);
    },
    draft: (key) => entry(key).draft,
    // A shown composer follows a draft set elsewhere.
    setDraft(key, text) {
      const e = entry(key);
      if (e.draft === text) return;
      e.draft = text;
      notify(e);
    },
    subscribe(key, listener) {
      const e = entry(key);
      e.listeners.add(listener);
      return () => {
        e.listeners.delete(listener);
      };
    },
  };
}
