import { cleanup, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, type Mock, test, vi } from "vitest";
import type { AuthMethod } from "../../src/agent-types";
import { click, emitExit, OWN, resetAll, TERMINAL } from "./harness";

vi.mock("../../src/agents/agentsApi", async () => (await import("./harness")).agentsApiMock());
vi.mock("../../src/api", async (importOriginal) =>
  (await import("./harness")).apiMock(importOriginal as () => Promise<Record<string, unknown>>),
);
vi.mock("@tauri-apps/api/event", async (importOriginal) =>
  (await import("./harness")).eventMock(importOriginal as () => Promise<Record<string, unknown>>),
);
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

beforeEach(() => resetAll());
afterEach(cleanup);

type Opened = { ptyId: string; title: string } | null;
type CardProps = {
  methods: AuthMethod[];
  onSignIn(methodId: string): Promise<void> | void;
  onRetry(): void;
  onSignInTerminal(methodId: string): Promise<Opened>;
};

const SECOND: AuthMethod = {
  id: "fake-terminal-2",
  name: "Fake second terminal sign-in",
  description: null,
  terminal: true,
};

const RETRY_LINE = /^Or sign in with the agent.s own command in a terminal, then try again\.$/;
const TITLE = "Sign in: fake-alpha --acp";

async function renderCard(
  methods: AuthMethod[],
  onSignInTerminal: Mock = vi.fn(() =>
    Promise.resolve<Opened>({ ptyId: "pty-fake-9", title: TITLE }),
  ),
  slot = false,
) {
  const open = vi.fn();
  const onRetry = vi.fn();
  const onSignIn = vi.fn(() => new Promise<void>(() => {}));
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  const Card = slot
    ? (
        (await import("../../src/agents/SignInSlot")) as unknown as {
          SignInSlot: ComponentType<CardProps>;
        }
      ).SignInSlot
    : (
        (await import("../../src/agents/SignInCard")) as unknown as {
          default: ComponentType<CardProps>;
        }
      ).default;
  render(
    <TerminalOpener.Provider value={{ open, focus() {} }}>
      <Card
        methods={methods}
        onSignIn={onSignIn}
        onRetry={onRetry}
        onSignInTerminal={onSignInTerminal}
      />
    </TerminalOpener.Provider>,
  );
  await screen.findByRole("button", { name: "Try again" });
  return { open, onRetry, onSignIn, onSignInTerminal };
}

const terminalButtons = () => screen.queryAllByRole("button", { name: /\bin a terminal\b/ });
const ownButtons = () =>
  screen
    .queryAllByRole("button", { name: /^Sign in\b/ })
    .filter((b) => !terminalButtons().includes(b));

const startTerminal = async (card: Awaited<ReturnType<typeof renderCard>>) => {
  await click(terminalButtons()[0]);
  expect(card.onSignInTerminal).toHaveBeenCalledWith(TERMINAL.id);
  await waitFor(() => expect(card.open).toHaveBeenCalledWith("pty-fake-9", TITLE));
};

test("card_offers_sign_in_in_a_terminal", async () => {
  let card = await renderCard([OWN, TERMINAL, SECOND]);
  expect(ownButtons()).toHaveLength(1);
  expect(terminalButtons()).toHaveLength(2);
  expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(1);

  await click(ownButtons()[0]);
  expect(card.onSignIn).toHaveBeenCalledWith(OWN.id);
  expect(card.onSignInTerminal).not.toHaveBeenCalled();

  await click(terminalButtons()[1]);
  expect(card.onSignInTerminal).toHaveBeenCalledWith(SECOND.id);
  await waitFor(() => expect(card.open).toHaveBeenCalledWith("pty-fake-9", TITLE));
  expect(card.open).toHaveBeenCalledTimes(1);
  cleanup();

  card = await renderCard(
    [OWN, TERMINAL],
    vi.fn(() => Promise.resolve<Opened>(null)),
  );
  await click(terminalButtons()[0]);
  expect(card.onSignInTerminal).toHaveBeenCalledWith(TERMINAL.id);
  await new Promise((r) => setTimeout(r, 50));
  expect(card.open).not.toHaveBeenCalled();
  expect(card.onRetry).not.toHaveBeenCalled();
  expect(document.body.textContent).not.toContain("Signing in did not finish");
  cleanup();

  await renderCard([OWN]);
  expect(terminalButtons()).toEqual([]);
  expect(screen.getByText(RETRY_LINE)).toBeInTheDocument();
  cleanup();

  card = await renderCard([OWN, TERMINAL], undefined, true);
  expect(terminalButtons()).toHaveLength(1);
  await startTerminal(card);
});

test("terminal_method_opens_a_focused_tab", async () => {
  const card = await renderCard([TERMINAL]);
  await startTerminal(card);
  expect(card.open).toHaveBeenCalledTimes(1);
  expect(card.onSignIn).not.toHaveBeenCalled();
});

test("exit_zero_restarts_the_session", async () => {
  const card = await renderCard([OWN, TERMINAL]);
  await startTerminal(card);
  await emitExit("pty-fake-unrelated", 0);
  expect(card.onRetry).not.toHaveBeenCalled();
  await emitExit("pty-fake-9", 0);
  await waitFor(() => expect(card.onRetry).toHaveBeenCalledTimes(1));
  expect(document.body.textContent).not.toContain("Signing in did not finish");
});

test("another_exit_offers_try_again", async () => {
  const card = await renderCard([OWN, TERMINAL]);
  await startTerminal(card);
  await emitExit("pty-fake-9", 3);
  await waitFor(() =>
    expect(document.body.textContent).toContain("Signing in did not finish (exit code 3)"),
  );
  expect(card.onRetry).not.toHaveBeenCalled();
  const retry = screen.getByRole("button", { name: "Try again" });
  await click(retry);
  expect(card.onRetry).toHaveBeenCalledTimes(1);
});
