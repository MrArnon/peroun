import { useId, useRef } from "react";
import { useModal } from "../../workspace/useModal";
import type { Plugin } from "../api";

export type UninstallChoice = "turnOff" | "removeShared" | "uninstall";

type Props = { plugin: Plugin; onChoose: (choice: UninstallChoice) => void; onCancel: () => void };

export function UninstallDialog({ plugin, onChoose, onCancel }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const textId = useId();
  useModal(ref, onCancel);
  const shared = plugin.scope === "project";
  return (
    <div className="modal-backdrop">
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-label={`Uninstall ${plugin.name}?`}
        aria-describedby={textId}
        className="modal"
      >
        <h2>{`Uninstall ${plugin.name}?`}</h2>
        <p id={textId}>
          {shared
            ? "This folder turns it on for everyone who works in it. You can turn it off only for you, or remove it from the folder's shared settings for everyone."
            : "It is removed for you. Open sessions keep it until they reload."}
        </p>
        <div className="modal-actions">
          <button type="button" className="dialog-button" data-autofocus onClick={onCancel}>
            Cancel
          </button>
          {shared ? (
            <>
              <button type="button" className="dialog-button" onClick={() => onChoose("turnOff")}>
                Turn off for me
              </button>
              <button
                type="button"
                className="dialog-button"
                data-variant="danger"
                onClick={() => onChoose("removeShared")}
              >
                Remove for everyone
              </button>
            </>
          ) : (
            <button
              type="button"
              className="dialog-button"
              data-variant="danger"
              onClick={() => onChoose("uninstall")}
            >
              Uninstall
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
