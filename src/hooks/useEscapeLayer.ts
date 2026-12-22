import { useEffect, useRef, type MutableRefObject } from "react";
import { isComposingKeyEvent } from "@/lib/utils/keyboard";

// Listened for on the document, not on the open element: WebKit does not
// focus a clicked button, so a menu opened by mouse never sees the key.
interface Layer {
  close: MutableRefObject<(() => void) | null>;
}

const layers: Layer[] = [];

const handleKeyDown = (event: KeyboardEvent) => {
  if (event.key !== "Escape" || isComposingKeyEvent(event)) return;
  // A shortcut being recorded takes Escape as a key.
  if (layers.some((layer) => !layer.close.current)) return;
  const top = layers[layers.length - 1];
  if (!top) return;
  event.preventDefault();
  event.stopPropagation();
  top.close.current?.();
};

/**
 * While `open`, Escape calls `close`, and only the most recently opened
 * layer's. Pass `null` to claim Escape for a shortcut recorder instead: no
 * layer closes while one is recording.
 */
export const useEscapeLayer = (open: boolean, close: (() => void) | null) => {
  const closeRef = useRef(close);
  closeRef.current = close;

  useEffect(() => {
    if (!open) return;
    const layer: Layer = { close: closeRef };
    if (layers.length === 0)
      document.addEventListener("keydown", handleKeyDown);
    layers.push(layer);
    return () => {
      layers.splice(layers.indexOf(layer), 1);
      if (layers.length === 0)
        document.removeEventListener("keydown", handleKeyDown);
    };
  }, [open]);
};
