import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import { withMarks } from "../changes/visible";
import "./config.css";
import type { ConfigViewProps } from "./ConfigViewSlot";
import { DrillView } from "./view/DrillView";
import type { Drill } from "./view/drill";
import { FilesTab } from "./view/FilesTab";
import { HooksTab } from "./view/HooksTab";
import { SettingsTab } from "./view/SettingsTab";
import { Status } from "./view/Status";
import { useOverview } from "./view/useOverview";

const FOLDER_KEY = "peroun.config.folder";
const TAB_KEY = "peroun.config.tab";
const TABS = [
  { id: "settings", label: "Settings" },
  { id: "hooks", label: "Hooks" },
  { id: "files", label: "Files" },
] as const;
type Tab = (typeof TABS)[number]["id"];

const stored = (key: string): string | null => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};
const store = (key: string, value: string | null) => {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {}
};

export function ConfigView({ folders, visible, openEditor }: ConfigViewProps) {
  const base = useId();
  const [choice, setChoice] = useState(() => stored(FOLDER_KEY));
  const [tab, setTab] = useState<Tab>(() => {
    const t = stored(TAB_KEY);
    return TABS.some((x) => x.id === t) ? (t as Tab) : "settings";
  });
  const [drill, setDrill] = useState<Drill | null>(null);
  const returnTo = useRef<HTMLElement | null>(null);
  const tabs = useRef<Record<string, HTMLButtonElement | null>>({});
  const folder = choice !== null && folders.some((f) => f.path === choice) ? choice : null;
  const { overview, reading, error, readAt, read } = useOverview(folder, visible);

  useEffect(() => {
    if (drill === null && returnTo.current) {
      returnTo.current.focus();
      returnTo.current = null;
    }
  }, [drill]);

  const open = (next: Drill) => {
    if (drill === null) returnTo.current = document.activeElement as HTMLElement | null;
    setDrill(next);
  };
  const done = (saved: boolean) => {
    setDrill(null);
    if (saved) read();
  };
  const pickTab = (next: Tab, focus: boolean) => {
    setTab(next);
    store(TAB_KEY, next);
    if (focus) tabs.current[next]?.focus();
  };
  const onTabKey = (e: KeyboardEvent, at: number) => {
    const last = TABS.length - 1;
    const keys: Record<string, number> = {
      ArrowRight: at === last ? 0 : at + 1,
      ArrowLeft: at === 0 ? last : at - 1,
      Home: 0,
      End: last,
    };
    const to = keys[e.key];
    if (to === undefined) return;
    e.preventDefault();
    pickTab(TABS[to]?.id ?? "settings", true);
  };

  const props = overview && { overview, open, openEditor };
  return (
    <div className="cfg-view">
      {drill !== null && overview && (
        <DrillView
          drill={drill}
          overview={overview}
          open={open}
          onBack={() => setDrill(null)}
          onDone={done}
        />
      )}
      <div className="cfg-main" hidden={drill !== null}>
        <label className="cfg-folder">
          <span>Folder</span>
          <select
            aria-label="Folder"
            value={folder ?? ""}
            title={folder === null ? "Everywhere" : withMarks(folder)}
            onChange={(e) => {
              const next = e.target.value || null;
              setChoice(next);
              store(FOLDER_KEY, next);
            }}
          >
            <option value="">Everywhere</option>
            {folders.map((f) => (
              <option key={f.path} value={f.path} title={withMarks(f.path)}>
                {withMarks(f.label)}
              </option>
            ))}
          </select>
        </label>
        <div className="cfg-tabs" role="tablist" aria-label="Agent configuration sections">
          {TABS.map((t, i) => (
            <button
              key={t.id}
              ref={(el) => {
                tabs.current[t.id] = el;
              }}
              type="button"
              role="tab"
              id={`${base}-tab-${t.id}`}
              aria-controls={tab === t.id ? `${base}-panel` : undefined}
              aria-selected={tab === t.id}
              tabIndex={tab === t.id ? 0 : -1}
              className="cfg-tab-button"
              onClick={() => pickTab(t.id, false)}
              onKeyDown={(e) => onTabKey(e, i)}
            >
              {t.label}
            </button>
          ))}
        </div>
        <Status reading={reading} error={error} readAt={readAt} onRefresh={read} />
        <div
          role="tabpanel"
          id={`${base}-panel`}
          aria-labelledby={`${base}-tab-${tab}`}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: the panel's first control can sit far below the tabs
          tabIndex={0}
          className="cfg-panel"
        >
          {props && tab === "settings" && <SettingsTab {...props} />}
          {props && tab === "hooks" && <HooksTab {...props} />}
          {props && tab === "files" && <FilesTab {...props} />}
        </div>
      </div>
    </div>
  );
}
