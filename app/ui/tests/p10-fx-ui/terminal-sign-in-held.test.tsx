import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import SignInCard from "../../src/agents/SignInCard";
import { TerminalOpener } from "../../src/workspace/terminalOpener";
import { click, emitExit, resetAll, TERMINAL } from "../p10-sign-in/harness";

vi.mock("../../src/agents/agentsApi", async () =>
  (await import("../p10-sign-in/harness")).agentsApiMock(),
);
vi.mock("../../src/api", async (importOriginal) =>
  (await import("../p10-sign-in/harness")).apiMock(
    importOriginal as () => Promise<Record<string, unknown>>,
  ),
);
vi.mock("@tauri-apps/api/event", async (importOriginal) =>
  (await import("../p10-sign-in/harness")).eventMock(
    importOriginal as () => Promise<Record<string, unknown>>,
  ),
);
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));

beforeEach(() => resetAll());
afterEach(cleanup);

test("one_terminal_sign_in_at_a_time", async () => {
  let n = 0;
  const onSignInTerminal = vi.fn(() =>
    Promise.resolve({ ptyId: `pty-fake-${++n}`, title: "Sign in: fake-alpha" }),
  );
  const onRetry = vi.fn();
  const open = vi.fn();
  render(
    <TerminalOpener.Provider value={{ open, focus() {} }}>
      <SignInCard
        methods={[TERMINAL]}
        onSignIn={() => {}}
        onRetry={onRetry}
        onSignInTerminal={onSignInTerminal}
      />
    </TerminalOpener.Provider>,
  );
  const button = await screen.findByRole("button", { name: /\bin a terminal\b/ });
  await click(button);
  await waitFor(() => expect(open).toHaveBeenCalledTimes(1));
  expect(button).toHaveAttribute("aria-disabled", "true");
  expect(button.getAttribute("aria-description")).toMatch(/terminal tab/);
  await click(button);
  expect(onSignInTerminal).toHaveBeenCalledTimes(1);

  await emitExit("pty-fake-1", 0);
  await waitFor(() => expect(onRetry).toHaveBeenCalledTimes(1));
  expect(button).not.toHaveAttribute("aria-disabled");
  await click(button);
  expect(onSignInTerminal).toHaveBeenCalledTimes(2);
});
