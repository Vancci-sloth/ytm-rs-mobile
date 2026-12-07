// The desktop's transitions (`theme::anim_bool` and friends): a value runs linearly from
// 0 to 1 over a length, and what's drawn reads it eased. A transition turned around half
// way carries on from where it stood, as egui's does.
import { useEffect, useMemo, useRef, useState } from 'react';
import { Animated, Easing } from 'react-native';

/** `theme::ease_out`: cubic. */
export const easeOut = (t: number) => 1 - Math.pow(1 - clamp01(t), 3);
/** `theme::ease_in_out`: cubic. */
export const easeInOut = (t: number) => {
  t = clamp01(t);
  return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
};
/** `theme::ease_back`, for themes whose controls spring. */
export const easeBack = (t: number) => {
  const u = clamp01(t) - 1;
  return 1 + 2.70158 * u * u * u + 1.70158 * u * u;
};
export const smoothstep = (t: number) => {
  t = clamp01(t);
  return t * t * (3 - 2 * t);
};
export const clamp01 = (t: number) => Math.min(1, Math.max(0, t));

const SAMPLES = 24;
/** `curve` of `lin` (a value from 0 to 1), sampled finely enough not to show. */
export function curve(lin: Animated.Value | Animated.AnimatedInterpolation<number>, f: (t: number) => number): Animated.AnimatedInterpolation<number> {
  const inputRange = Array.from({ length: SAMPLES + 1 }, (_, i) => i / SAMPLES);
  return (lin as Animated.Value).interpolate<number>({ inputRange, outputRange: inputRange.map(f) });
}

/**
 * A linear 0→1 value that follows `on` over `ms` (a full run), as
 * `animate_bool_with_time`: turned around midway, it goes back from where it is, in the
 * time that part took. `done` runs when it gets there.
 */
export function useLinear(on: boolean, ms: number, done?: (on: boolean) => void): Animated.Value {
  const v = useState(() => new Animated.Value(on ? 1 : 0))[0];
  const at = useRef(on ? 1 : 0);
  useEffect(() => {
    const id = v.addListener(({ value }) => (at.current = value));
    return () => v.removeListener(id);
  }, [v]);
  useEffect(() => {
    const to = on ? 1 : 0;
    const left = Math.abs(to - at.current);
    if (left === 0 || ms <= 0) {
      v.setValue(to);
      at.current = to;
      done?.(on);
      return;
    }
    const a = Animated.timing(v, { toValue: to, duration: ms * left, easing: Easing.linear, useNativeDriver: true });
    a.start(({ finished }) => finished && done?.(on));
    return () => a.stop();
    // `done` is read when it gets there, not a reason to start again.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [on, ms, v]);
  return v;
}

/** `theme::anim_bool`: `useLinear`, eased out (or springing, for a theme that does). */
export function useAnimBool(on: boolean, ms: number, spring = false) {
  const lin = useLinear(on, ms);
  return useMemo(() => curve(lin, spring ? easeBack : easeOut), [lin, spring]);
}
