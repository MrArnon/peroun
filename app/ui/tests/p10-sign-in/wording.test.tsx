import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { AuthMethod } from "../../src/agent-types";
import {
  ACCOUNT,
  agents,
  choice,
  click,
  describeAs,
  describeCheck,
  emitExit,
  naming,
  OWN,
  ROW_A,
  ROW_G,
  renderAgents,
  resetAll,
  rowOf,
  setStatus,
  shared,
  signInOpener,
  TERMINAL,
} from "./harness";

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

const BRAND =
  /Claude|Anthropic|Opus|Sonnet|Haiku|OpenAI|ChatGPT|Codex|Gemini|Copilot|Cursor|Mistral|Qwen|Bedrock/;

const texts: string[] = [];
const collect = () => {
  texts.push(document.body.textContent ?? "");
  for (const el of Array.from(document.body.querySelectorAll("*"))) {
    for (const attr of ["aria-label", "title", "placeholder", "aria-description"]) {
      const value = el.getAttribute(attr);
      if (value) texts.push(value);
    }
  }
};

test("texts_name_no_brand", async () => {
  texts.length = 0;
  shared.descriptions[ROW_A.id] = describeAs({ authStatus: true, logout: true });
  shared.descriptions[ROW_G.id] = describeAs({ logout: false });
  setStatus(ROW_A.id, "authenticated", ACCOUNT);
  setStatus(ROW_G.id, "notDeclared");
  const open = vi.fn();
  await renderAgents(open);
  await click(describeCheck(ROW_A));
  await click(describeCheck(ROW_G));
  await waitFor(() =>
    within(rowOf(ROW_A)).getByRole("button", { name: naming("Sign out", ROW_A) }),
  );
  collect();

  agents.agentsSignIn.mockReturnValueOnce(new Promise<void>(() => {}));
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake browser sign-in/));
  collect();
  await click(choice(/Fake browser sign-in/));
  await waitFor(() => within(rowOf(ROW_A)).getByRole("button", { name: /^Stop waiting\b/ }));
  collect();
  await click(within(rowOf(ROW_A)).getByRole("button", { name: /^Stop waiting\b/ }));

  agents.agentsSignInTerminal.mockResolvedValueOnce({
    ptyId: "pty-fake-w1",
    title: "Sign in: fake-alpha --acp",
  });
  await click(signInOpener(ROW_A));
  await waitFor(() => choice(/Fake terminal sign-in/));
  await click(choice(/Fake terminal sign-in/));
  await waitFor(() => expect(open).toHaveBeenCalled());
  await emitExit("pty-fake-w1", 7);
  await waitFor(() => expect(document.body.textContent).toContain("Signing in did not finish"));
  collect();

  agents.agentsSignOut.mockResolvedValueOnce({ supported: true, done: true });
  await click(within(rowOf(ROW_A)).getByRole("button", { name: naming("Sign out", ROW_A) }));
  await waitFor(() => expect(document.body.textContent).toContain("Signed out"));
  await click(within(rowOf(ROW_G)).getByRole("button", { name: naming("How to sign out", ROW_G) }));
  await waitFor(() => expect(document.body.textContent).toContain("use its own command"));
  collect();
  cleanup();

  const methods: AuthMethod[] = [OWN, TERMINAL];
  const { TerminalOpener } = await import("../../src/workspace/terminalOpener");
  const Card = (
    (await import("../../src/agents/SignInCard")) as unknown as {
      default: ComponentType<Record<string, unknown>>;
    }
  ).default;
  const cardOpen = vi.fn();
  render(
    <TerminalOpener.Provider value={{ open: cardOpen, focus() {} }}>
      <Card
        methods={methods}
        onSignIn={() => new Promise(() => {})}
        onRetry={vi.fn()}
        onSignInTerminal={() => Promise.resolve({ ptyId: "pty-fake-w2", title: "Sign in" })}
      />
    </TerminalOpener.Provider>,
  );
  await screen.findByRole("button", { name: "Try again" });
  collect();
  await click(screen.getAllByRole("button", { name: /\bin a terminal\b/ })[0]);
  await waitFor(() => expect(cardOpen).toHaveBeenCalled());
  await emitExit("pty-fake-w2", 2);
  await waitFor(() => expect(document.body.textContent).toContain("Signing in did not finish"));
  collect();

  for (const text of texts) expect(text).not.toMatch(BRAND);
});
