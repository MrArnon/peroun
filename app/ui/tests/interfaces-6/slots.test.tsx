import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AuthMethod, ConfigOption, PlanEntry } from "../../src/agent-types";
import type { SessionRow } from "../../src/api";

const state = vi.hoisted(() => {
  const gate = () => {
    let open: () => void = () => {};
    const wait = new Promise<void>((resolve) => {
      open = resolve;
    });
    return { wait, open: () => open() };
  };
  return {
    gates: {
      settings: gate(),
      plan: gate(),
      signIn: gate(),
      options: gate(),
      listed: gate(),
    },
    loads: { settings: 0, plan: 0, signIn: 0, options: 0, listed: 0 },
  };
});

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

vi.mock("../../src/agents/AgentSettings", async () => {
  state.loads.settings++;
  await state.gates.settings.wait;
  const AgentSettings = () => <p>Fake agent settings</p>;
  return { AgentSettings, default: AgentSettings };
});
vi.mock("../../src/agents/AgentPlan", async () => {
  state.loads.plan++;
  await state.gates.plan.wait;
  const AgentPlan = ({ entries }: { entries: PlanEntry[] }) => (
    <p>Fake plan of {entries.map((e) => e.content).join(", ")}</p>
  );
  return { AgentPlan, default: AgentPlan };
});
vi.mock("../../src/agents/SignInCard", async () => {
  state.loads.signIn++;
  await state.gates.signIn.wait;
  const SignInCard = (p: {
    methods: AuthMethod[];
    onSignIn(methodId: string): void;
    onRetry(): void;
  }) => (
    <div>
      <button type="button" onClick={() => p.onSignIn(p.methods[0]?.id ?? "")}>
        Fake sign in with {p.methods[0]?.name}
      </button>
      <button type="button" onClick={() => p.onRetry()}>
        Fake try again
      </button>
    </div>
  );
  return { SignInCard, default: SignInCard };
});
vi.mock("../../src/agents/AgentOptions", async () => {
  state.loads.options++;
  await state.gates.options.wait;
  const AgentOptions = (p: {
    options: ConfigOption[];
    onChange(configId: string, value: string | boolean): void;
  }) => (
    <button type="button" onClick={() => p.onChange(p.options[0]?.id ?? "", true)}>
      Fake option {p.options[0]?.name}
    </button>
  );
  return { AgentOptions, default: AgentOptions };
});
vi.mock("../../src/agents/ListedSession", async () => {
  state.loads.listed++;
  await state.gates.listed.wait;
  const ListedSession = (p: { row: SessionRow; onResume(): void }) => (
    <button type="button" onClick={() => p.onResume()}>
      Fake resume {p.row.title}
    </button>
  );
  return { ListedSession, default: ListedSession };
});

type Name = keyof typeof state.loads;

beforeEach(() => {
  vi.resetModules();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

async function expectLazy(name: Name, show: () => void, loaded: string) {
  for (const other of Object.keys(state.loads) as Name[]) {
    expect(state.loads[other], `${other} before rendering`).toBe(0);
  }
  show();
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  await waitFor(() => expect(state.loads[name]).toBe(1));
  expect(screen.getByText("Loading…")).toBeInTheDocument();
  state.gates[name].open();
  expect(await screen.findByText(loaded)).toBeInTheDocument();
  expect(screen.queryByText("Loading…")).not.toBeInTheDocument();
  for (const other of Object.keys(state.loads) as Name[]) {
    if (other !== name) expect(state.loads[other], `${other} with ${name}`).toBe(0);
  }
  state.loads[name] = 0;
}

const entries: PlanEntry[] = [
  { content: "fake step one", priority: "high", status: "inProgress" },
  { content: "fake step two", priority: "low", status: "pending" },
];
const methods: AuthMethod[] = [
  { id: "fake-login", name: "Fake login", description: null, terminal: false },
];
const options: ConfigOption[] = [
  {
    type: "boolean",
    id: "fake-brief",
    name: "Fake brief",
    description: null,
    category: null,
    current: false,
  },
];
const row = {
  id: "acp:fake-agent:fake-s-1",
  parentId: null,
  title: "Fake listed title",
  cwd: "/fake/work",
  gitBranch: null,
  updatedMs: 1,
  userMessages: 0,
  childCount: 0,
  agent: "fake-agent",
  agentSessionId: "fake-s-1",
  listed: true,
} as unknown as SessionRow;

test("new_slots_are_lazy", async () => {
  const { AgentSettingsSlot } = (await import("../../src/agents/AgentSettingsSlot")) as unknown as {
    AgentSettingsSlot: ComponentType;
  };
  await expectLazy("settings", () => render(<AgentSettingsSlot />), "Fake agent settings");
  cleanup();

  const { AgentPlanSlot } = (await import("../../src/agents/AgentPlanSlot")) as unknown as {
    AgentPlanSlot: ComponentType<{ entries: PlanEntry[] }>;
  };
  await expectLazy(
    "plan",
    () => render(<AgentPlanSlot entries={entries} />),
    "Fake plan of fake step one, fake step two",
  );
  cleanup();

  const { SignInSlot } = (await import("../../src/agents/SignInSlot")) as unknown as {
    SignInSlot: ComponentType<{
      methods: AuthMethod[];
      onSignIn(methodId: string): void;
      onRetry(): void;
    }>;
  };
  const onSignIn = vi.fn();
  const onRetry = vi.fn();
  await expectLazy(
    "signIn",
    () => render(<SignInSlot methods={methods} onSignIn={onSignIn} onRetry={onRetry} />),
    "Fake sign in with Fake login",
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake sign in with Fake login" }));
  fireEvent.click(screen.getByRole("button", { name: "Fake try again" }));
  expect(onSignIn.mock.calls).toEqual([["fake-login"]]);
  expect(onRetry).toHaveBeenCalledTimes(1);
  cleanup();

  const { AgentOptionsSlot } = (await import("../../src/agents/AgentOptionsSlot")) as unknown as {
    AgentOptionsSlot: ComponentType<{
      options: ConfigOption[];
      onChange(configId: string, value: string | boolean): void;
    }>;
  };
  const onChange = vi.fn();
  await expectLazy(
    "options",
    () => render(<AgentOptionsSlot options={options} onChange={onChange} />),
    "Fake option Fake brief",
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake option Fake brief" }));
  expect(onChange.mock.calls).toEqual([["fake-brief", true]]);
  cleanup();

  const { ListedSessionSlot } = (await import("../../src/agents/ListedSessionSlot")) as unknown as {
    ListedSessionSlot: ComponentType<{ row: SessionRow; onResume(): void }>;
  };
  const onResume = vi.fn();
  await expectLazy(
    "listed",
    () => render(<ListedSessionSlot row={row} onResume={onResume} />),
    "Fake resume Fake listed title",
  );
  fireEvent.click(screen.getByRole("button", { name: "Fake resume Fake listed title" }));
  expect(onResume).toHaveBeenCalledTimes(1);
});
