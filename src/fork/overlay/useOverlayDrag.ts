import { useEffect, useMemo, useRef } from "react";
import type { MouseEvent, PointerEvent } from "react";
import { commands } from "@/bindings";
import type { OverlayPosition } from "@/bindings";
import "./overlayDrag.css";

/** Movement, in pixels, that turns a press into a drag. */
const THRESHOLD = 4;
/** A click waits this long for a second one before it counts as a tap. */
const DOUBLE_CLICK_MS = 280;

const onButton = (event: MouseEvent) =>
  event.target instanceof Element && !!event.target.closest("button");

/**
 * Drag the recording overlay by its card, or double-click it to send it back
 * to the place chosen in the settings. Rust moves the window and remembers the
 * spot (fork/overlay_drag.rs). `onEdge` gets the window edge to draw against;
 * `onTap` runs on a plain click.
 */
export const useOverlayDrag = (
  onEdge: (edge: OverlayPosition) => void,
  onTap: () => void,
) => {
  const stopRef = useRef<() => void>();
  const draggedRef = useRef(false);
  const onEdgeRef = useRef(onEdge);
  onEdgeRef.current = onEdge;
  const tapRef = useRef<ReturnType<typeof setTimeout>>();
  const onTapRef = useRef(onTap);
  onTapRef.current = onTap;

  useEffect(
    () => () => {
      stopRef.current?.();
      clearTimeout(tapRef.current);
    },
    [],
  );

  return useMemo(
    () => ({
      "data-overlay-drag": true,

      onPointerDown: (event: PointerEvent<HTMLElement>) => {
        stopRef.current?.();
        draggedRef.current = false;
        if (event.button !== 0 || onButton(event)) return;

        const { screenX, screenY, pointerId } = event;
        const card = event.currentTarget;
        // Keeps the events coming once the cursor is outside the window.
        card.setPointerCapture(pointerId);

        const grabbed = commands.forkOverlayDragStart();
        let active = true;

        // Asks once per frame instead of on pointermove: the window goes along
        // with the cursor, so the page may see no movement.
        const follow = async () => {
          await grabbed;
          while (active) {
            await commands.forkOverlayDragMove();
            await new Promise((resolve) => setTimeout(resolve, 16));
            // The overlay closed or changed form, so no release will come.
            if (active && !card.isConnected) finish(false);
          }
        };
        const finish = (released: boolean) => {
          active = false;
          window.removeEventListener("pointermove", move);
          window.removeEventListener("pointerup", up);
          window.removeEventListener("pointercancel", cancel);
          stopRef.current = undefined;
          if (!draggedRef.current) return;
          void (async () => {
            if (released) await commands.forkOverlayDragMove();
            onEdgeRef.current(await commands.forkOverlayDragEnd());
          })();
        };
        const move = (e: globalThis.PointerEvent) => {
          if (e.pointerId !== pointerId) return;
          if (!(e.buttons & 1)) return finish(false); // The release was missed.
          if (draggedRef.current) return;
          if (Math.hypot(e.screenX - screenX, e.screenY - screenY) < THRESHOLD)
            return;
          draggedRef.current = true;
          void follow();
        };
        const up = () => finish(true);
        const cancel = () => finish(false);
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
        window.addEventListener("pointercancel", cancel);
        stopRef.current = cancel;
      },

      // The click that ends a drag must not dismiss a notice.
      onClickCapture: (event: MouseEvent) => {
        clearTimeout(tapRef.current);
        if (draggedRef.current) event.stopPropagation();
        else if (!onButton(event) && event.detail === 1)
          tapRef.current = setTimeout(
            () => onTapRef.current(),
            DOUBLE_CLICK_MS,
          );
        draggedRef.current = false;
      },

      onDoubleClick: (event: MouseEvent) => {
        if (onButton(event)) return;
        void commands
          .forkOverlayReset()
          .then((edge) => onEdgeRef.current(edge));
      },
    }),
    [],
  );
};
