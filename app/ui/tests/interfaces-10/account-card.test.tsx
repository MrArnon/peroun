import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, expect, test, vi } from "vitest";
import SignInCard from "../../src/agents/SignInCard";
import { type ChatItem, initialChatState, reduce } from "../../src/chat/reducer";
import { read } from "./source";

const slot = vi.hoisted(() => ({ loads: 0, props: [] as Record<string, unknown>[] }));

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/profiles/AccountSignIn", async () => {
  slot.loads += 1;
  const { createElement } = await import("react");
  const Fake = (p: Record<string, unknown>) => {
    slot.props.push(p);
    return createElement("p", null, `Fake account sign-in for ${String(p.connection)}`);
  };
  return { default: Fake, AccountSignIn: Fake };
});

afterEach(cleanup);

const method = { id: "fake-login", name: "Fake login", description: null, terminal: false };
type Card = ComponentType<Record<string, unknown>>;

test("account_events_reach_the_card", async () => {
  const state = reduce(initialChatState(), {
    kind: "authRequired",
    methods: [],
    account: "acct-fake-1",
  } as never);
  const item = state.items.find(
    (i): i is Extract<ChatItem, { kind: "signIn" }> => i.kind === "signIn",
  );
  expect(item, "the card keeps its place in the conversation").toBeDefined();
  expect((item as unknown as { account?: string }).account).toBe("acct-fake-1");

  const Shown = SignInCard as unknown as Card;
  const onSignIn = vi.fn();
  const onSignedIn = vi.fn();
  render(
    <Shown
      methods={[]}
      account="acct-fake-1"
      onSignIn={onSignIn}
      onRetry={vi.fn()}
      onSignedIn={onSignedIn}
    />,
  );
  expect(await screen.findByText("Fake account sign-in for acct-fake-1")).toBeInTheDocument();
  expect(slot.loads).toBe(1);
  expect(slot.props.at(-1)).toMatchObject({ connection: "acct-fake-1", place: "card" });
  expect(screen.queryByRole("button", { name: /^Sign in\b/ })).toBeNull();
  cleanup();

  slot.props.length = 0;
  render(<Shown methods={[method]} onSignIn={onSignIn} onRetry={vi.fn()} />);
  expect(screen.getByRole("button", { name: /^Sign in\b/ })).toBeInTheDocument();
  expect(slot.props, "no account, the method list").toEqual([]);

  const chat = read("app/ui/src/chat/ChatView.tsx");
  expect(chat, "ChatView restarts the session on a finished sign-in").toContain("onSignedIn");
});
