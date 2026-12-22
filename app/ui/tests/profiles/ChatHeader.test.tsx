import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { ChatView } from "../../src/chat/ChatView";

vi.mock("../../src/api", () => ({
  onAgentEvent: vi.fn(() => () => {}),
}));

afterEach(cleanup);

test("profile_shown_in_chat_header", () => {
  render(<ChatView sessionKey="s-1" title="t" profileName="Work gateway" />);
  expect(screen.getByText("Work gateway")).toBeInTheDocument();
});
