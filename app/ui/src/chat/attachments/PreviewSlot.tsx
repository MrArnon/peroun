import { type ComponentType, lazy, Suspense, useEffect } from "react";
import type { PreviewProps } from "./ImagePreview";

// A chunk that cannot load closes the preview instead of taking the chat down.
const ImagePreview = lazy<ComponentType<PreviewProps>>(() =>
  import("./ImagePreview").catch(() => ({
    default: ({ onClose }: PreviewProps) => {
      useEffect(onClose, [onClose]);
      return null;
    },
  })),
);

export function PreviewSlot(props: PreviewProps) {
  return (
    <Suspense fallback={null}>
      <ImagePreview {...props} />
    </Suspense>
  );
}
