import { useEffect, useState, useSyncExternalStore } from "react";
import { powerState } from "../../api";
import { osName } from "../../ui/platform";
import { readSwitch, refusedSwitches, SWITCH_EVENT } from "../activityReport";

const KEEP = "peroun.keepAwake";
const DISPLAY = "peroun.keepAwakeDisplaySleep";

// Another window's write ends this window's refused value.
addEventListener("storage", (e) => {
  for (const k of e.key === null ? [KEEP, DISPLAY] : [e.key]) delete refusedSwitches[k];
});

function writeSwitch(key: string, on: boolean) {
  try {
    localStorage.setItem(key, on ? "1" : "0");
    delete refusedSwitches[key];
  } catch {
    refusedSwitches[key] = on;
  }
  dispatchEvent(new Event(SWITCH_EVENT));
}

const subscribe = (fn: () => void) => {
  addEventListener(SWITCH_EVENT, fn);
  addEventListener("storage", fn);
  return () => {
    removeEventListener(SWITCH_EVENT, fn);
    removeEventListener("storage", fn);
  };
};

const useSwitch = (key: string) => useSyncExternalStore(subscribe, () => readSwitch(key));

export function KeepAwakeRows() {
  const keep = useSwitch(KEEP);
  const display = useSwitch(DISPLAY);
  const [note, setNote] = useState<string | null>(null);
  const linux = osName() === "linux";
  useEffect(() => {
    let alive = true;
    Promise.resolve()
      .then(() => powerState())
      .then(
        (v) => alive && setNote(v?.note ?? null),
        () => {},
      );
    return () => {
      alive = false;
    };
  }, []);
  return (
    <>
      <label id="keep-awake" className="settings-check">
        <input
          type="checkbox"
          checked={keep}
          onChange={(e) => writeSwitch(KEEP, e.target.checked)}
        />
        Keep the computer awake while sessions work
      </label>
      {linux ? (
        <p className="settings-hint">Your desktop decides whether the display sleeps.</p>
      ) : (
        <label className="settings-check">
          <input
            type="checkbox"
            checked={display}
            disabled={!keep}
            onChange={(e) => writeSwitch(DISPLAY, e.target.checked)}
          />
          Let the display sleep
        </label>
      )}
      <p className="settings-hint">
        A closed lid (unless a Mac is on power with a display attached), a low battery or Sleep
        still put the computer to sleep.{linux ? " Some desktops ignore this." : ""}
      </p>
      {note ? <p className="settings-hint">{note}</p> : null}
    </>
  );
}

export default KeepAwakeRows;
