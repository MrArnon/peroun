import { act, fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";
import { mocks } from "../workspace/helpers";

export const DRAFTS_KEY = "peroun.drafts";
export const AGENT = "claude-code";
export const ALPHA = "/work/alpha";
export const BETA = "/work/beta";
export const NOW = new Date(2027, 0, 5, 12, 0, 0);
export const DAY = 24 * 60 * 60 * 1000;
export const NOT_KEPT = "Attachments were not kept";

export type Entry = { text: string; at: number; attachments: boolean };
export type Ref = { agent: string; folder: string; id: string };

export const agentKey = (r: Ref) => `a:${r.agent}|${r.folder}|${r.id}`;

export const ref = (id: string, folder = ALPHA, agent = AGENT): Ref => ({ agent, folder, id });

export const stored = (): Record<string, Entry> => {
  const raw = localStorage.getItem(DRAFTS_KEY);
  if (!raw) return {};
  try {
    return JSON.parse(raw) as Record<string, Entry>;
  } catch {
    return {};
  }
};

export const seed = (entries: Record<string, Partial<Entry> & { text: string }>) => {
  const full: Record<string, Entry> = {};
  for (const [key, e] of Object.entries(entries)) {
    full[key] = { at: NOW.getTime() - 60_000, attachments: false, ...e };
  }
  localStorage.setItem(DRAFTS_KEY, JSON.stringify(full));
};

// Whether any session storage entry holds the text, whatever its key.
export const sessionHolds = (text: string): boolean => {
  for (let i = 0; i < sessionStorage.length; i++) {
    const key = sessionStorage.key(i);
    if (key !== null && (sessionStorage.getItem(key) ?? "").includes(text)) return true;
  }
  return false;
};

export const row = (r: Ref, title: string, updatedMs = 900) => ({
  id: r.agent === AGENT ? r.id : `acp:${r.agent}:${r.id}`,
  parentId: null,
  title,
  cwd: r.folder,
  projectCwd: r.folder,
  gitBranch: null,
  updatedMs,
  userMessages: 1,
  childCount: 0,
  agent: r.agent,
  agentSessionId: r.id,
  listed: r.agent !== AGENT,
});

// The session list holds these sessions, so no draft of theirs counts as gone.
export const listed = (refs: Ref[]) => {
  mocks.listSessions.mockResolvedValue(
    refs.map((r, i) => row(r, `Fake session ${i + 1}`, 900 - i)),
  );
};

export const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

export const type = (text: string) =>
  act(() => {
    fireEvent.change(box(), { target: { value: text } });
  });

export const wait = (ms: number) =>
  act(() => {
    vi.advanceTimersByTime(ms);
  });

export const flush = async () => {
  await act(async () => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  });
};

export type Loaded = Awaited<ReturnType<typeof load>>;

// Fresh modules for each test, so no draft kept in memory leaks between tests.
export async function load() {
  const { ChatView } = await import("../../src/chat/ChatView");
  const { createChatStore } = await import("../../src/chat/sessionStore");
  const drafts = await import("../../src/chat/drafts");
  const store = createChatStore();
  const keyOf = (args: { agent: string; folder: string; id: string | null; liveKey?: string }) => {
    const key = drafts.draftKeyOf(args);
    if (key === null) throw new Error(`no draft key for ${JSON.stringify(args)}`);
    return key;
  };
  const chat = (sessionKey: string, draftKey: string, cwd = ALPHA) => (
    <ChatView
      sessionKey={sessionKey}
      title="Fake chat"
      cwd={cwd}
      store={store}
      draftKey={draftKey}
    />
  );
  const mount = (sessionKey: string, draftKey: string, cwd = ALPHA) => {
    const view = render(chat(sessionKey, draftKey, cwd));
    return {
      ...view,
      rekey: (next: string) => view.rerender(chat(sessionKey, next, cwd)),
    };
  };
  return { drafts, store, keyOf, mount };
}
