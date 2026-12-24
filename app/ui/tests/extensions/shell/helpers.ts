import { createElement, useEffect } from "react";
import { type Mock, vi } from "vitest";

export type JobErrorPayload = { code: string; message: string };

export type JobEventPayload = {
  jobId: string;
  kind: string;
  state: "queued" | "running" | "done" | "failed";
  result: unknown;
  error: JobErrorPayload | null;
};

export type ChangedPayload = { what: "plugins" | "marketplaces" | "mcp" };

export const extMocks: Record<string, Mock> = {};

export const extListeners: {
  job: ((e: JobEventPayload) => void)[];
  changed: ((e: ChangedPayload) => void)[];
} = { job: [], changed: [] };

const subscribe =
  <T>(list: ((e: T) => void)[]) =>
  (cb: (e: T) => void) => {
    list.push(cb);
    return () => {
      const at = list.indexOf(cb);
      if (at >= 0) list.splice(at, 1);
    };
  };

export const resetExtApi = () => {
  for (const name of Object.keys(extMocks)) delete extMocks[name];
  extListeners.job.length = 0;
  extListeners.changed.length = 0;
  extMocks.extFolders = vi.fn().mockResolvedValue([]);
  extMocks.onExtJob = vi.fn(subscribe(extListeners.job));
  extMocks.onExtChanged = vi.fn(subscribe(extListeners.changed));
};

export const emitJob = (event: JobEventPayload) => {
  for (const cb of [...extListeners.job]) cb(event);
};

// Commands a test does not set up stay pending, so a view never acts on a made-up answer.
const pending = () => new Promise<never>(() => {});

export const createExtApiMock = () => {
  resetExtApi();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) => (extMocks[name] ? extMocks[name](...args) : pending());
      },
      has: (_t, name: string) => name !== "then" && name !== "__esModule",
    },
  );
};

export type RecordedPanelProps = {
  folder: string | null;
  visible: boolean;
  jobs: unknown;
  onOpenTerminal: (ptyId: string, title: string) => void;
  onLiveStatus?: unknown;
};

export type Section = "plugins" | "mcp" | "marketplaces";

export const panelProps: Record<Section, RecordedPanelProps[]> = {
  plugins: [],
  mcp: [],
  marketplaces: [],
};

export const panelMounted: Record<Section, boolean> = {
  plugins: false,
  mcp: false,
  marketplaces: false,
};

export const resetPanels = () => {
  for (const section of ["plugins", "mcp", "marketplaces"] as const) {
    panelProps[section].length = 0;
    panelMounted[section] = false;
  }
};

export const lastPanelProps = (section: Section): RecordedPanelProps | undefined =>
  panelProps[section].at(-1);

function FakePanel({ section, ...props }: RecordedPanelProps & { section: Section }) {
  panelProps[section].push(props);
  useEffect(() => {
    panelMounted[section] = true;
    return () => {
      panelMounted[section] = false;
    };
  }, [section]);
  return createElement("p", null, `${section} panel for ${props.folder ?? "every folder"}`);
}

export const panelMock = (exportName: string, section: Section) => ({
  [exportName]: (props: RecordedPanelProps) => createElement(FakePanel, { ...props, section }),
});
