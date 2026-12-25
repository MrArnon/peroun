import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { ChangesSlot } from "../../src/changes/ChangesSlot";
import type { ChatStore } from "../../src/chat/sessionStore";

test("loading_fallback_is_announced", () => {
  render(<ChangesSlot sessionKey="k" cwd="/fake/cwd" store={{} as ChatStore} />);
  expect(screen.getByRole("status")).toHaveTextContent("Loading changes…");
});
