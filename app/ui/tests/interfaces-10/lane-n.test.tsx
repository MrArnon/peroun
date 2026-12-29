import { cleanup, render } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, expect, test, vi } from "vitest";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

afterEach(cleanup);

test("account_sign_in_stub_renders_nothing", async () => {
  const AccountSignIn = (await import("../../src/profiles/AccountSignIn"))
    .default as unknown as ComponentType<Record<string, unknown>>;
  for (const place of ["row", "card"]) {
    const onSignedIn = vi.fn();
    const { container } = render(
      <AccountSignIn connection="inherit" place={place} onSignedIn={onSignedIn} />,
    );
    expect(container, place).toBeEmptyDOMElement();
    expect(onSignedIn).not.toHaveBeenCalled();
    cleanup();
  }
});
