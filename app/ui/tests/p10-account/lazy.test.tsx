// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";
import { listeners, mocks, resetApi } from "../workspace/helpers";

const loads = vi.hoisted(() => ({ accountSignIn: 0 }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", () => ({
  agentsPickProgram: vi.fn(),
  agentsClearProgram: vi.fn(),
  agentsAddCustom: vi.fn(),
  agentsUpdateCustom: vi.fn(),
  agentsRemoveCustom: vi.fn(),
  agentsForget: vi.fn(),
  agentsDescribe: vi.fn(),
}));
vi.mock("../../src/profiles/accountApi", async () => (await import("./helpers")).accountApiMock());
vi.mock("../../src/profiles/AccountSignIn", () => {
  loads.accountSignIn += 1;
  return { default: () => <p>Fake account sign-in</p> };
});

await import("../../src/api");

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const budgets: string = fileURLToPath(new URL("../../lazy-chunks.d/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

const IMPORT =
  /(?:^|\n)\s*(?:import|export)\s+(type\s+)?([^;'"]*?)\s*from\s*["']([^"']+)["']|(?:^|\n)\s*import\s+["']([^"']+)["']/g;

const resolve = (from: string, spec: string): string | null => {
  if (!spec.startsWith(".")) return null;
  const dir = from.slice(0, from.lastIndexOf("/") + 1);
  const parts: string[] = [];
  for (const part of `${dir}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  for (const c of [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`]) {
    if (/\.tsx?$/.test(c) && existsSync(`${src}${c}`)) return c;
  }
  return null;
};

// Modules `from` reaches through static value imports.
const reached = (from: string): Set<string> => {
  const seen = new Set<string>();
  const todo = [from];
  while (todo.length > 0) {
    const file = todo.pop() as string;
    if (seen.has(file)) continue;
    seen.add(file);
    for (const m of read(file).matchAll(IMPORT)) {
      const [, typeOnly, names, spec, bare] = m;
      if (typeOnly) continue;
      const list = (names ?? "")
        .replace(/[{}]/g, "")
        .split(",")
        .map((s) => s.trim());
      if (!bare && names?.startsWith("{") && list.every((s) => s === "" || s.startsWith("type ")))
        continue;
      const next = resolve(file, (spec ?? bare) as string);
      if (next) todo.push(next);
    }
  }
  return seen;
};

let seq = 0;
const push = (sessionKey: string, event: Record<string, unknown>) =>
  act(() => {
    seq += 1;
    listeners.agentEvent?.({ sessionKey, event: event as never, ...{ seq } });
  });

const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 20)));

beforeEach(() => {
  resetApi();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
});

afterEach(cleanup);

test("the_panel_is_lazy", async () => {
  for (const file of ["profiles/AccountSignIn.tsx", "profiles/accountApi.ts"]) {
    expect(existsSync(`${src}${file}`), `${file} exists`).toBe(true);
  }
  const initial = reached("main.tsx");
  expect(initial.has("App.tsx"), [...initial].join(", ")).toBe(true);
  const leaked = [...initial].filter((file) =>
    ["profiles/AccountSignIn.tsx", "profiles/accountApi.ts", "profiles/ProfileForm.tsx"].includes(
      file,
    ),
  );
  expect(leaked, "the first chunk imports none of the sign-in modules").toEqual([]);
  for (const [name, kb] of [
    ["AccountSignIn", 5],
    ["ProfileForm", 6],
  ] as const) {
    const budget = JSON.parse(readFileSync(`${budgets}${name}.json`, "utf8")) as { kb: number };
    expect(budget.kb, `${name}'s budget`).toBe(kb);
  }

  const KEY = "k-lazy-account";
  render(<ChatView sessionKey={KEY} title="Fake chat" cwd="/fake/work" />);
  push(KEY, {
    kind: "ready",
    agentSessionId: "fake-agent-session-1",
    model: "",
    permissionMode: "",
    cwd: "/fake/work",
    mcpServers: [],
    slashCommands: [],
  });
  push(KEY, { kind: "notice", text: "fake notice" });
  push(KEY, {
    kind: "authRequired",
    methods: [{ id: "fake-key", name: "Fake key sign-in", description: null, terminal: false }],
  });
  await screen.findByRole("heading", { name: "Sign in to the agent" });
  await settle();
  expect(loads.accountSignIn).toBe(0);

  push(KEY, { kind: "authRequired", methods: [], account: "inherit" });
  expect(await screen.findByText("Fake account sign-in")).toBeInTheDocument();
  expect(loads.accountSignIn).toBe(1);
});
