import "./extensions.css";
import {
  type KeyboardEvent,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { ExtensionsShown } from "../workspace/ExtensionsSlot";
import { problemCount, request, subscribe } from "../workspace/mcpWatch";
import { extFolders, type McpLive } from "./api";
import { MarketplacesPanel } from "./marketplaces/MarketplacesPanel";
import { McpPanel } from "./mcp/McpPanel";
import { Announce, LiveRegion } from "./parts/announce";
import { type Jobs, useJobs } from "./parts/jobs";
import { Toasts } from "./parts/Toasts";
import { PluginsPanel } from "./plugins/PluginsPanel";

export type ExtensionsViewProps = {
  onOpenTerminal: (ptyId: string, title: string) => void;
  onLiveStatus: (sessionKey: string, servers: McpLive[]) => void;
};

export type PanelProps = {
  /** null means Everywhere: the user's own scope. */
  folder: string | null;
  jobs: Jobs;
  /** The panel's tab is selected and the view is on screen. */
  visible: boolean;
  onOpenTerminal: (ptyId: string, title: string) => void;
};

type Section = "plugins" | "mcp" | "marketplaces";

const SECTIONS: { id: Section; label: string }[] = [
  { id: "plugins", label: "Plugins" },
  { id: "mcp", label: "MCP servers" },
  { id: "marketplaces", label: "Marketplaces" },
];

const lastSegment = (path: string) => {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  return parts.at(-1) ?? path;
};

export default function ExtensionsView({ onOpenTerminal, onLiveStatus }: ExtensionsViewProps) {
  const shown = useContext(ExtensionsShown);
  const { run, toast, toasts, lines, announce } = useJobs();
  const jobs = useMemo<Jobs>(() => ({ run, toast }), [run, toast]);
  const [folders, setFolders] = useState<string[]>([]);
  const [folder, setFolder] = useState<string | null>(null);
  const [section, setSection] = useState<Section>("plugins");
  const [opened, setOpened] = useState<ReadonlySet<Section>>(() => new Set(["plugins"]));
  const tabs = useRef<Record<Section, HTMLButtonElement | null>>({
    plugins: null,
    mcp: null,
    marketplaces: null,
  });
  const base = useId();
  const problems = useSyncExternalStore(subscribe, problemCount);

  useEffect(() => {
    if (!shown) return;
    // Opened by the marker: its servers' tab, once.
    if (request.mcp) {
      request.mcp = false;
      setSection("mcp");
      setOpened((o) => (o.has("mcp") ? o : new Set([...o, "mcp"])));
    }
    let alive = true;
    extFolders().then(
      (list) => {
        if (!alive) return;
        setFolders(list);
        setFolder((f) => (f !== null && !list.includes(f) ? null : f));
      },
      () => {},
    );
    return () => {
      alive = false;
    };
  }, [shown]);

  const select = (next: Section, focus: boolean) => {
    setSection(next);
    setOpened((o) => (o.has(next) ? o : new Set([...o, next])));
    if (focus) tabs.current[next]?.focus();
  };

  const onTabKey = (e: KeyboardEvent, at: number) => {
    const last = SECTIONS.length - 1;
    const to =
      e.key === "ArrowRight"
        ? at === last
          ? 0
          : at + 1
        : e.key === "ArrowLeft"
          ? at === 0
            ? last
            : at - 1
          : e.key === "Home"
            ? 0
            : e.key === "End"
              ? last
              : null;
    if (to === null) return;
    e.preventDefault();
    select(SECTIONS[to].id, true);
  };

  const panel = (id: Section) => {
    const props: PanelProps = { folder, jobs, visible: shown && section === id, onOpenTerminal };
    if (id === "plugins") return <PluginsPanel {...props} />;
    if (id === "mcp") return <McpPanel {...props} onLiveStatus={onLiveStatus} />;
    return <MarketplacesPanel {...props} />;
  };

  return (
    <Announce.Provider value={announce}>
      <div className="ext-view">
        <label className="ext-folder">
          <span>Folder</span>
          <select
            aria-label="Folder"
            value={folder ?? ""}
            title={folder ?? "Everywhere"}
            onChange={(e) => setFolder(e.target.value || null)}
          >
            <option value="">Everywhere</option>
            {folders.map((f) => (
              <option key={f} value={f} title={f}>
                {lastSegment(f)}
              </option>
            ))}
          </select>
        </label>
        <div className="ext-tabs" role="tablist" aria-label="Plugins and MCP sections">
          {SECTIONS.map((s, i) => (
            <button
              key={s.id}
              ref={(el) => {
                tabs.current[s.id] = el;
              }}
              type="button"
              role="tab"
              id={`${base}-tab-${s.id}`}
              aria-controls={opened.has(s.id) ? `${base}-panel-${s.id}` : undefined}
              aria-selected={section === s.id}
              tabIndex={section === s.id ? 0 : -1}
              className="ext-tab"
              onClick={() => select(s.id, false)}
              onKeyDown={(e) => onTabKey(e, i)}
            >
              {s.id === "mcp" && problems > 0
                ? `MCP, ${problems} ${problems === 1 ? "problem" : "problems"}`
                : s.label}
            </button>
          ))}
        </div>
        {SECTIONS.filter((s) => opened.has(s.id)).map((s) => (
          <div
            key={s.id}
            role="tabpanel"
            id={`${base}-panel-${s.id}`}
            aria-labelledby={`${base}-tab-${s.id}`}
            hidden={section !== s.id}
            className="ext-panel"
          >
            {panel(s.id)}
          </div>
        ))}
        <Toasts toasts={toasts} />
        <LiveRegion lines={lines} />
      </div>
    </Announce.Provider>
  );
}
