// A finger swiping up the player bar opens Now playing, and swiping down it (or Now
// playing itself) closes it (`ui::bar_swipe`). A swipe that something there took for
// itself (the seek line, a list's scroll) is that thing's, not a swipe.
import { useEffect, useMemo, useRef } from 'react';
import type { GestureResponderEvent } from 'react-native';

/** How far a finger goes up or down for a swipe, points. */
const DISTANCE = 40;
/** How much more up or down than sideways it goes, so a sideways drag isn't one. */
const STEEP = 1.5;
/** How long a swipe takes at most, ms: a finger resting and moving later isn't one. */
const LONGEST = 1000;

export type Swipe = {
  /** For the area's `onTouchStart`, `onTouchEnd` and `onTouchCancel`. */
  handlers: {
    onTouchStart(e: GestureResponderEvent): void;
    onTouchEnd(e: GestureResponderEvent): void;
    onTouchCancel(): void;
  };
  /** Something in the area took the drag (a seek line, a scroll). */
  take(): void;
};

/** Swipes over an area: `on(true)` for one up, `on(false)` for one down. */
export function useSwipe(on: (up: boolean) => void): Swipe {
  const latest = useRef(on);
  useEffect(() => {
    latest.current = on;
  });
  // Where the finger came down, and whether something else took the drag.
  const touch = useRef<{ start: { x: number; y: number; t: number } | null; taken: boolean }>({ start: null, taken: false });
  return useMemo(() => {
    return {
      handlers: {
        onTouchStart(e) {
          // A second finger isn't a swipe.
          if (e.nativeEvent.touches.length > 1) {
            touch.current.start = null;
            return;
          }
          touch.current.start = { x: e.nativeEvent.pageX, y: e.nativeEvent.pageY, t: Date.now() };
          touch.current.taken = false;
        },
        onTouchEnd(e) {
          const from = touch.current.start;
          touch.current.start = null;
          if (!from || touch.current.taken || Date.now() - from.t > LONGEST) return;
          const dx = e.nativeEvent.pageX - from.x;
          const dy = e.nativeEvent.pageY - from.y;
          if (Math.abs(dy) >= DISTANCE && Math.abs(dy) >= STEEP * Math.abs(dx)) latest.current(dy < 0);
        },
        onTouchCancel() {
          touch.current.start = null;
        },
      },
      take() {
        if (touch.current.start) touch.current.taken = true;
      },
    };
  }, []);
}

/** A tap's handlers for a Pressable in a swipe's area: a finger that went further than a
 * tap's (a swipe) doesn't press it. */
export function tap(onTap: () => void) {
  return {
    onPressIn(e: GestureResponderEvent) {
      pressFrom = { x: e.nativeEvent.pageX, y: e.nativeEvent.pageY };
    },
    onPress(e: GestureResponderEvent) {
      const moved = pressFrom ? Math.hypot(e.nativeEvent.pageX - pressFrom.x, e.nativeEvent.pageY - pressFrom.y) : 0;
      if (moved < 10) onTap();
    },
  };
}
/** Where the finger pressing landed: one press at a time, kept outside the component,
 * which draws again while it's held (the progress line moves). */
let pressFrom: { x: number; y: number } | null = null;
