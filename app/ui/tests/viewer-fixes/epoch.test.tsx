import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { VIEWS } from "../../src/viewer/kinds";
import ViewerView from "../../src/viewer/ViewerView";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  fakeFile,
  installViews,
  lastProps,
  settle,
  stampOf,
  tabProps,
} from "../viewer-shell/helpers";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/kinds", () => ({ VIEWS: {} }));

beforeEach(() => {
  vi.useFakeTimers();
  installViews(VIEWS);
  vi.mocked(api.viewerOpen).mockReset().mockResolvedValue(fakeFile());
  vi.mocked(api.viewerClose).mockReset().mockResolvedValue(undefined);
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(stampOf(fakeFile()));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("a turn end leaves a hidden viewer alone until it is shown", async () => {
  const props = tabProps({ visible: false });
  const { rerender } = render(<ViewerView {...props} />);
  await settle();
  const first = lastProps().reloadKey;

  rerender(<ViewerView {...props} epoch={1} />);
  await settle();
  rerender(<ViewerView {...props} epoch={2} />);
  await settle();
  expect(lastProps().reloadKey).toBe(first);

  rerender(<ViewerView {...props} epoch={2} visible={true} />);
  await settle();
  expect(lastProps().reloadKey).toBe(first + 1);

  rerender(<ViewerView {...props} epoch={2} visible={false} />);
  await settle();
  rerender(<ViewerView {...props} epoch={2} visible={true} />);
  await settle();
  expect(lastProps().reloadKey).toBe(first + 1);
});
