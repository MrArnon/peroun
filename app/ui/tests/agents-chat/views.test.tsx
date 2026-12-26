import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { AuthMethod, ConfigOption, PlanEntry } from "../../src/agent-types";
import AgentOptions from "../../src/agents/AgentOptions";
import AgentPlan from "../../src/agents/AgentPlan";
import SignInCard from "../../src/agents/SignInCard";
import { ToolCard } from "../../src/chat/ToolCard";

afterEach(cleanup);

const methods: AuthMethod[] = [
  {
    id: "fake-browser",
    name: "Fake browser sign-in",
    description: "Opens a fake page",
    terminal: false,
  },
  { id: "fake-key", name: "Fake key sign-in", description: null, terminal: false },
  {
    id: "fake-terminal",
    name: "Fake terminal sign-in",
    description: "Runs a fake command in a terminal",
    terminal: true,
  },
];

const RETRY_LINE = /^Or sign in with the agent.s own command in a terminal, then try again\.$/;

const signInButtons = () => screen.getAllByRole("button", { name: /^Sign in\b/ });

test("plans_show_entries_with_status_text", () => {
  const entries: PlanEntry[] = [
    { content: "Fake step one", priority: "high", status: "completed" },
    { content: "Fake step two", priority: "medium", status: "inProgress" },
    { content: "Fake step three", priority: "low", status: "pending" },
  ];
  render(<AgentPlan entries={entries} />);
  expect(screen.getByRole("heading", { name: "Plan" })).toBeInTheDocument();
  const items = within(screen.getByRole("list")).getAllByRole("listitem");
  expect(items).toHaveLength(3);
  const [done, doing, todo] = items;

  expect(done.textContent).toContain("Fake step one");
  expect(done.textContent).toContain("Done");
  expect(done.textContent).toContain("High");
  expect(doing.textContent).toContain("Fake step two");
  expect(doing.textContent).toContain("In progress");
  expect(doing.textContent).not.toContain("High");
  expect(todo.textContent).toContain("Fake step three");
  expect(todo.textContent).toContain("To do");
  expect(todo.textContent).not.toContain("High");

  const marks = items.map((li) => li.querySelector("svg, [aria-hidden='true']"));
  for (const mark of marks) expect(mark).not.toBeNull();
  expect(new Set(marks.map((mark) => mark?.outerHTML)).size).toBe(3);
});

test("sign_in_card_lists_methods", () => {
  const onSignIn = vi.fn();
  const onRetry = vi.fn();
  render(<SignInCard methods={methods} onSignIn={onSignIn} onRetry={onRetry} />);
  expect(screen.getByRole("heading", { name: "Sign in to the agent" })).toBeInTheDocument();
  for (const text of [
    "Fake browser sign-in",
    "Opens a fake page",
    "Fake key sign-in",
    "Fake terminal sign-in",
    "Runs a fake command in a terminal",
  ]) {
    expect(screen.getByText(text)).toBeInTheDocument();
  }
  expect(screen.getByText(RETRY_LINE)).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(1);

  const buttons = signInButtons();
  expect(buttons).toHaveLength(2);
  for (const button of buttons) {
    expect(button.textContent).not.toContain("Fake terminal sign-in");
  }
  const terminalRow = screen.getByText("Fake terminal sign-in").closest("li, [role='listitem']");
  if (terminalRow) {
    expect(within(terminalRow as HTMLElement).queryByRole("button")).toBeNull();
  }

  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(onRetry).toHaveBeenCalledTimes(1);
  expect(onSignIn).not.toHaveBeenCalled();

  ["fake-browser", "fake-key"].forEach((id, index) => {
    cleanup();
    const each = vi.fn();
    render(<SignInCard methods={methods} onSignIn={each} onRetry={vi.fn()} />);
    fireEvent.click(signInButtons()[index]);
    expect(each).toHaveBeenCalledTimes(1);
    expect(each).toHaveBeenCalledWith(id);
  });
});

const SCRIPT = "<script>alert(1)</script>";
const IMG = "<img src=x onerror=alert(1)>";
const nasty = (label: string) => `${label} ${SCRIPT} ${IMG} \u001b[31mred\u001b[0m a\u202Eb`;

function expectInert(root: HTMLElement, label: string) {
  const text = root.textContent ?? "";
  expect(root.querySelector("script"), label).toBeNull();
  expect(root.querySelector("img"), label).toBeNull();
  expect(text, label).toContain(label);
  expect(text, label).toContain(SCRIPT);
  expect(text, label).toContain(IMG);
  expect(text, label).toContain("[31mred");
  expect(text, label).toContain("<U+202E>");
  expect(text, label).not.toContain("\u202E");
  expect(root.querySelector(".text-control"), label).not.toBeNull();
}

test("agent_text_is_inert", () => {
  render(
    <AgentPlan entries={[{ content: nasty("Fake entry"), priority: "high", status: "pending" }]} />,
  );
  expectInert(document.body, "Fake entry");
  cleanup();

  render(
    <SignInCard
      methods={[
        {
          id: "fake-method",
          name: nasty("Fake method"),
          description: nasty("Fake description"),
          terminal: false,
        },
      ]}
      onSignIn={vi.fn()}
      onRetry={vi.fn()}
    />,
  );
  expectInert(document.body, "Fake method");
  expectInert(document.body, "Fake description");
  cleanup();

  const options: ConfigOption[] = [
    {
      type: "select",
      id: "fake-select",
      name: nasty("Fake option"),
      description: null,
      category: null,
      current: "one",
      values: [{ value: "one", name: nasty("Fake value"), description: null }],
    },
    {
      type: "boolean",
      id: "fake-flag",
      name: nasty("Fake flag"),
      description: null,
      category: null,
      current: false,
    },
  ];
  render(<AgentOptions options={options} onChange={vi.fn()} />);
  fireEvent.click(screen.getByRole("button", { name: "Options" }));
  expect(screen.getByRole("menu")).toBeInTheDocument();
  expectInert(document.body, "Fake option");
  expectInert(document.body, "Fake value");
  expectInert(document.body, "Fake flag");
  cleanup();

  render(
    <ToolCard
      item={{
        kind: "tool",
        toolUseId: "t-fake",
        name: "Tool",
        input: { title: nasty("Fake title"), kind: "other" },
        result: null,
      }}
    />,
  );
  expectInert(document.body, "Fake title");
});
