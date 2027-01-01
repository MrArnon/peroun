import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AgentEvent } from "../../src/agent-types";
import * as api from "../../src/api";
import { ChatView } from "../../src/chat/ChatView";
import { ProfileForm } from "../../src/profiles/ProfileForm";
import { sameCss } from "../helpers/sameCss";

vi.mock("../../src/api", () => ({
  agentStart: vi.fn(),
  agentPrompt: vi.fn(),
  agentInterrupt: vi.fn(),
  agentSetMode: vi.fn(),
  agentSetModel: vi.fn(),
  agentSetEffort: vi.fn(),
  agentRespond: vi.fn(),
  agentClose: vi.fn(),
  agentList: vi.fn(),
  onAgentEvent: vi.fn(),
}));

type Listener = (p: { sessionKey: string; event: AgentEvent }) => void;

let listener: Listener | null = null;

function push(event: unknown, sessionKey = "k1") {
  act(() => {
    listener?.({ sessionKey, event: event as AgentEvent });
  });
}

const ready = {
  kind: "ready",
  agentSessionId: "s1",
  model: "sonnet-test",
  permissionMode: "default",
  cwd: "/tmp/project",
  mcpServers: [],
  slashCommands: [],
};

const modelsEvent = (over: Record<string, unknown> = {}) => ({
  kind: "models",
  models: [
    {
      value: "opus-test",
      displayName: "Opus Test",
      description: "Largest synthetic model",
      effortLevels: ["low", "high"],
    },
    {
      value: "sonnet-test",
      displayName: "Sonnet Test",
      description: "Balanced synthetic model",
      effortLevels: [],
    },
  ],
  current: "sonnet-test",
  effort: null,
  ...over,
});

function mount() {
  render(<ChatView sessionKey="k1" title="My chat" profileName="Work" cwd="/tmp/project" />);
  push(ready);
}

beforeEach(() => {
  listener = null;
  vi.mocked(api.agentSetModel).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentSetEffort).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.agentSetMode).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.onAgentEvent)
    .mockReset()
    .mockImplementation((cb: Listener) => {
      listener = cb;
      return () => {
        listener = null;
      };
    });
});

afterEach(cleanup);

test("picker_marks_current_and_sets_model", () => {
  mount();
  push(modelsEvent());

  fireEvent.click(screen.getByRole("button", { name: "Model: Sonnet Test" }));
  expect(screen.getByRole("menu")).toBeInTheDocument();
  const current = screen.getByRole("menuitemradio", { name: "Sonnet Test" });
  const other = screen.getByRole("menuitemradio", { name: "Opus Test" });
  expect(current).toHaveAttribute("aria-checked", "true");
  expect(other).toHaveAttribute("aria-checked", "false");

  fireEvent.click(other);
  expect(api.agentSetModel).toHaveBeenCalledTimes(1);
  expect(api.agentSetModel).toHaveBeenCalledWith("k1", "opus-test");
});

test("effort_picker_only_when_supported", () => {
  mount();
  push(modelsEvent());
  expect(screen.queryByRole("button", { name: /^Effort:/ })).not.toBeInTheDocument();

  push(modelsEvent({ current: "opus-test", effort: "high" }));
  const button = screen.getByRole("button", { name: "Effort: High" });
  fireEvent.click(button);
  expect(screen.getByRole("menuitemradio", { name: "Low" })).toBeInTheDocument();
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Low" }));
  expect(api.agentSetEffort).toHaveBeenCalledWith("k1", "low");
});

test("effort_levels_read_as_words_and_the_pill_says_effort", () => {
  mount();
  const levels = ["low", "xhigh", "max", "turbo"];
  const models = [
    { value: "opus-test", displayName: "Opus Test", description: "", effortLevels: levels },
  ];
  push(modelsEvent({ models, current: "opus-test", effort: null }));
  const pill = screen.getByRole("button", { name: "Effort: not reported" });
  expect(pill).toHaveTextContent(/^Effort$/);
  fireEvent.click(pill);
  const names = screen.getAllByRole("menuitemradio").map((i) => i.getAttribute("aria-label"));
  expect(names).toEqual(["Low", "Extra high", "Max", "Turbo"]);
  fireEvent.click(screen.getByRole("menuitemradio", { name: "Extra high" }));
  expect(api.agentSetEffort).toHaveBeenCalledWith("k1", "xhigh");
  push(modelsEvent({ models, current: "opus-test", effort: "xhigh" }));
  expect(screen.getByRole("button", { name: "Effort: Extra high" })).toHaveTextContent(
    /^Extra high\s*effort$/,
  );
});

const gateway = {
  id: "g1",
  name: "Work gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: true,
};

const direct = {
  id: "k1",
  name: "Direct",
  kind: { type: "anthropicApiKey" as const },
  models: null,
  hasSecret: true,
};

test("profile_default_model_round_trip", () => {
  const onSave = vi.fn();
  const { unmount } = render(<ProfileForm profile={gateway} onSave={onSave} />);
  const field = screen.getByLabelText("Default model") as HTMLInputElement;
  fireEvent.change(field, { target: { value: "model-test-1" } });
  fireEvent.click(screen.getByRole("button", { name: /save/i }));
  expect(onSave).toHaveBeenCalledTimes(1);
  expect(onSave.mock.calls[0][0]).toEqual(
    expect.objectContaining({ defaultModel: "model-test-1" }),
  );
  expect(JSON.stringify(onSave.mock.calls[0][0])).not.toMatch(/sk-/);
  unmount();

  render(<ProfileForm profile={{ ...gateway, defaultModel: "model-test-2" }} onSave={vi.fn()} />);
  expect((screen.getByLabelText("Default model") as HTMLInputElement).value).toBe("model-test-2");
});

test("advanced_tiers_only_for_gateway", () => {
  const { unmount } = render(<ProfileForm profile={gateway} onSave={vi.fn()} />);
  const advanced = screen.getByRole("button", { name: "Advanced" });
  expect(advanced).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByLabelText("Large tier model")).not.toBeInTheDocument();
  fireEvent.click(advanced);
  expect(advanced).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByLabelText("Large tier model")).toBeInTheDocument();
  expect(screen.getByLabelText("Medium tier model")).toBeInTheDocument();
  expect(screen.getByLabelText("Small tier model")).toBeInTheDocument();
  unmount();

  render(<ProfileForm profile={direct} onSave={vi.fn()} />);
  expect(screen.queryByRole("button", { name: "Advanced" })).not.toBeInTheDocument();
  expect(screen.queryByLabelText("Large tier model")).not.toBeInTheDocument();
});

test("old_profiles_keep_tiers", () => {
  const onSave = vi.fn();
  const old = {
    ...gateway,
    models: { opus: "opus-test", sonnet: "sonnet-test", haiku: "haiku-test" },
  };
  render(<ProfileForm profile={old} onSave={onSave} />);
  fireEvent.click(screen.getByRole("button", { name: "Advanced" }));
  expect((screen.getByLabelText("Large tier model") as HTMLInputElement).value).toBe("opus-test");
  expect((screen.getByLabelText("Medium tier model") as HTMLInputElement).value).toBe(
    "sonnet-test",
  );
  expect((screen.getByLabelText("Small tier model") as HTMLInputElement).value).toBe("haiku-test");

  fireEvent.click(screen.getByRole("button", { name: /save/i }));
  expect(onSave.mock.calls[0][0]).toEqual(
    expect.objectContaining({
      models: expect.objectContaining({
        opus: "opus-test",
        sonnet: "sonnet-test",
        haiku: "haiku-test",
      }),
    }),
  );
});

test("an_open_picker_moves_left_to_stay_inside_a_narrow_pane", () => {
  const rect = (left: number, right: number) =>
    ({ left, right, top: 0, bottom: 0, width: right - left, height: 0, x: left, y: 0 }) as DOMRect;
  const spy = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (
    this: Element,
  ) {
    if (this.classList.contains("chat-view")) return rect(0, 300);
    if (this.classList.contains("mode-list")) return rect(200, 450);
    return rect(0, 0);
  });
  try {
    mount();
    push(modelsEvent());
    fireEvent.click(screen.getByRole("button", { name: "Model: Sonnet Test" }));
    expect(screen.getByRole("menu", { name: "Model" }).style.translate).toSatisfy((v: string) =>
      sameCss(v, "-158px 0"),
    );
  } finally {
    spy.mockRestore();
  }
});
