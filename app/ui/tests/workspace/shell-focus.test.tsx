import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { createRef, lazy, Suspense } from "react";
import { afterEach, expect, test } from "vitest";
import { Shell, type ShellHandle } from "../../src/workspace/Shell";

afterEach(cleanup);

function latePanel(label: string) {
  let open: () => void = () => {};
  const ready = new Promise<void>((resolve) => {
    open = resolve;
  });
  const Panel = lazy(async () => {
    await ready;
    return { default: () => <input aria-label={label} /> };
  });
  const node = (
    <Suspense fallback={<p role="status">Loading…</p>}>
      <Panel />
    </Suspense>
  );
  return { node, open: () => open() };
}

function renderShell(
  search: ReturnType<typeof latePanel>,
  files = <p>Fake files node</p>,
  main = <p>Fake main area</p>,
) {
  const ref = createRef<ShellHandle>();
  render(
    <Shell
      ref={ref}
      sessions={<p>Fake sessions node</p>}
      settings={<p>Fake settings node</p>}
      extensions={<p>Fake extensions node</p>}
      files={files}
      search={search.node}
      status={null}
    >
      {main}
    </Shell>,
  );
  return ref;
}

test("show_view_focuses_a_field_that_renders_after_the_first_showing", async () => {
  const panel = latePanel("Fake search field");
  const ref = renderShell(panel);
  act(() => ref.current?.showView("search"));
  expect(screen.getByRole("status")).toHaveTextContent("Loading…");
  await act(async () => panel.open());
  const field = await screen.findByRole("textbox", { name: "Fake search field" });
  await waitFor(() => expect(field).toHaveFocus());
});

test("show_view_drops_a_pending_focus_after_another_request", async () => {
  const panel = latePanel("Fake search field");
  const ref = renderShell(panel, <input aria-label="Fake files field" />);
  act(() => ref.current?.showView("search"));
  act(() => ref.current?.showView("files"));
  expect(screen.getByRole("textbox", { name: "Fake files field" })).toHaveFocus();
  await act(async () => panel.open());
  const field = await screen.findByRole("textbox", { name: "Fake search field", hidden: true });
  expect(field).not.toHaveFocus();
  expect(screen.getByRole("textbox", { name: "Fake files field" })).toHaveFocus();
});

test("show_view_keeps_focus_the_user_moved_while_the_panel_loads", async () => {
  const panel = latePanel("Fake search field");
  const ref = renderShell(panel, undefined, <textarea aria-label="Fake composer" />);
  act(() => ref.current?.showView("search"));
  const composer = screen.getByRole("textbox", { name: "Fake composer" });
  act(() => composer.focus());
  await act(async () => panel.open());
  const field = await screen.findByRole("textbox", { name: "Fake search field" });
  expect(field).not.toHaveFocus();
  expect(composer).toHaveFocus();
});
