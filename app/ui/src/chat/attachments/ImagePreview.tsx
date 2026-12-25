import { useRef } from "react";
import { createPortal } from "react-dom";
import type { Attachment } from "../../agent-types";
import { useModal } from "../../workspace/useModal";
import { formatBytes } from "./readImage";

export type PreviewProps = { attachment: Attachment; onClose: () => void };

export default function ImagePreview({ attachment: a, onClose }: PreviewProps) {
  const ref = useRef<HTMLDivElement>(null);
  useModal(ref, onClose);
  const dims = a.width && a.height ? ` · ${a.width} × ${a.height} pixels` : "";
  return createPortal(
    <div className="modal-backdrop">
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-label="Image preview"
        className="modal image-preview"
      >
        <img src={a.previewDataUrl ?? undefined} alt={a.name} />
        <p>
          <span className="image-preview-name">{a.name}</span>
          {` · ${formatBytes(a.bytes)}${dims}`}
        </p>
        <div className="modal-actions">
          <button type="button" className="dialog-button" data-autofocus onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
