import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { ProfileForm } from "../../src/profiles/ProfileForm";

afterEach(cleanup);

const saved = {
  id: "g1",
  name: "Work gateway",
  kind: { type: "gateway" as const, baseUrl: "https://gateway.example.test" },
  models: null,
  hasSecret: true,
};

test("profile_form_never_echoes_secret", () => {
  const onSave = vi.fn();
  const { container } = render(<ProfileForm profile={saved} onSave={onSave} />);

  const field = screen.getByLabelText("API key") as HTMLInputElement;
  expect(field.type).toBe("password");
  expect(field.value).toBe("");
  expect(screen.getByText("Key saved")).toBeInTheDocument();

  fireEvent.change(field, { target: { value: "sk-test-not-real" } });
  expect(field.value).toBe("sk-test-not-real");
  fireEvent.click(screen.getByRole("button", { name: /save/i }));

  expect(onSave).toHaveBeenCalledTimes(1);
  expect(onSave.mock.calls[0][0]).toEqual(expect.objectContaining({ id: "g1" }));
  expect(JSON.stringify(onSave.mock.calls[0][0])).not.toContain("sk-test-not-real");
  expect(onSave.mock.calls[0][1]).toBe("sk-test-not-real");

  expect((screen.getByLabelText("API key") as HTMLInputElement).value).toBe("");
  expect(container.innerHTML).not.toContain("sk-test-not-real");
});
