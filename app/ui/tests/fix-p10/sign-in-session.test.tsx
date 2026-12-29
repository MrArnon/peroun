import { cleanup, render, screen } from "@testing-library/react";
import { useContext } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { TerminalOpener } from "../../src/workspace/terminalOpener";

vi.mock("../../src/agents/SignInCard", () => ({
  default: (p: { session?: string; onSignInTerminal?: unknown }) => (
    <p>{`card for ${p.session ?? "none"}; own call ${typeof p.onSignInTerminal}`}</p>
  ),
}));

afterEach(cleanup);

test("the_card_gets_the_session_for_its_terminal_sign_in", async () => {
  const { MessageList } = await import("../../src/chat/MessageList");
  const methods = [{ id: "fake-terminal", name: "Fake", description: null, terminal: true }];
  render(
    <MessageList
      items={[{ kind: "signIn", methods, n: 1 }]}
      onRespond={() => {}}
      onEdit={() => {}}
      session="k-fake-1"
    />,
  );
  expect(await screen.findByText("card for k-fake-1; own call undefined")).toBeInTheDocument();
});

let opened: unknown;
function Probe() {
  opened = useContext(TerminalOpener).open;
  return null;
}

test("the_opener_is_an_object_with_open", () => {
  render(<Probe />);
  expect(typeof opened).toBe("function");
});
