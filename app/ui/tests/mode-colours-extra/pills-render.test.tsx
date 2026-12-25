import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { Composer } from "../../src/chat/Composer";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

afterEach(cleanup);

test("only_the_mode_pill_carries_the_mode_class", () => {
  render(
    <Composer
      {...({
        sessionKey: "s-fake",
        onSend: vi.fn(() => undefined),
        mode: "plan",
        onSetMode: vi.fn(),
        models: [
          {
            value: "m-fake-1",
            displayName: "Fake one",
            description: "",
            effortLevels: ["low", "high"],
          },
        ],
        model: "m-fake-1",
        effort: "low",
        onSetModel: vi.fn(),
        onSetEffort: vi.fn(),
      } as ComponentProps<typeof Composer>)}
    />,
  );
  expect(screen.getByRole("button", { name: /^Mode: / })).toHaveClass("permission-pill");
  for (const name of [/^Model: /, /^Effort: /]) {
    const pill = screen.getByRole("button", { name });
    expect(pill).toHaveClass("mode-pill");
    expect(pill).not.toHaveClass("permission-pill");
    expect(pill.querySelector(".mode-icon")).toBeNull();
  }
});
