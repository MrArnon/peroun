import { useCallback, useEffect, useRef, useState } from "react";
import { configPluginItems } from "../configApi";
import type { PluginItems } from "../types";
import { errorText } from "./text";

const NONE: PluginItems = { items: [], hooks: [], status: null };

/** What plugins bring for the folder, asked on open, on a folder change and when `read` is called. */
export function usePluginItems(folder: string | null) {
  const [answer, setAnswer] = useState<PluginItems>(NONE);
  const seq = useRef(0);

  const read = useCallback(() => {
    const at = ++seq.current;
    configPluginItems(folder).then(
      (value) => {
        if (at === seq.current) setAnswer(value);
      },
      (e: unknown) => {
        if (at === seq.current) setAnswer({ ...NONE, status: errorText(e) });
      },
    );
  }, [folder]);

  useEffect(() => {
    setAnswer(NONE);
    read();
  }, [read]);

  return { plugins: answer, readPlugins: read };
}
