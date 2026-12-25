import { useCallback, useEffect, useRef, useState } from "react";
import {
  type AvailablePlugin,
  extPlugins,
  onExtChanged,
  type Plugin,
  type PluginList,
} from "../api";
import type { Jobs } from "../parts/jobs";
import { errorMessage } from "./text";

export type PluginLists = {
  installed: Plugin[] | null;
  available: AvailablePlugin[] | null;
  loading: boolean;
  error: string | null;
  reload: () => void;
  loadAvailable: () => void;
};

export function usePluginLists(folder: string | null, visible: boolean, jobs: Jobs): PluginLists {
  const [installed, setInstalled] = useState<Plugin[] | null>(null);
  const [available, setAvailable] = useState<AvailablePlugin[] | null>(null);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [changes, setChanges] = useState(0);
  const loadedKey = useRef<string | null>(null);
  const latest = useRef({ installed: 0, available: 0 });
  const [listedFolder, setListedFolder] = useState(folder);
  if (listedFolder !== folder) {
    setListedFolder(folder);
    setInstalled(null);
    setAvailable(null);
    setError(null);
  }
  const folderRef = useRef(folder);
  folderRef.current = folder;

  const load = useCallback(
    async (withAvailable: boolean) => {
      const seq = ++latest.current.installed;
      const availableSeq = withAvailable ? ++latest.current.available : 0;
      const at = folderRef.current;
      setPending((n) => n + 1);
      const o = await jobs.run<PluginList>(() => extPlugins(at, withAvailable));
      setPending((n) => n - 1);
      if (at !== folderRef.current) return;
      const current = seq === latest.current.installed;
      if (withAvailable ? availableSeq !== latest.current.available : !current) return;
      if (!o.ok) {
        const message = errorMessage(o.error);
        setError(message);
        jobs.toast(message, "error");
        return;
      }
      setError(null);
      if (current) setInstalled(o.result.installed);
      if (withAvailable) setAvailable(o.result.available);
    },
    [jobs],
  );

  useEffect(() => onExtChanged((e) => e.what === "plugins" && setChanges((n) => n + 1)), []);

  useEffect(() => {
    if (!visible) return;
    const key = `${folder ?? ""}\u0000${changes}`;
    if (loadedKey.current === key) return;
    loadedKey.current = key;
    void load(false);
  }, [visible, folder, changes, load]);

  return {
    installed,
    available,
    loading: pending > 0,
    error,
    reload: () => void load(false),
    loadAvailable: () => void load(true),
  };
}
