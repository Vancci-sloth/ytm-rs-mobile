// The few shapes the desktop paints by hand, as plain views: a play triangle, pause
// bars, the buffering arc. Each is drawn about the middle of a `box`-sized square.
import { View } from 'react-native';

/** `widgets::play_triangle`: `r` tall each way, its centroid (not its box) in the middle;
 * as a box whose left border is the triangle. */
export function Triangle({ r, color, box }: { r: number; color: string; box: number }) {
  const x0 = -r * 0.6 + r / 15;
  return (
    <View
      style={{
        position: 'absolute',
        left: box / 2 + x0,
        top: box / 2 - r,
        width: 0,
        height: 0,
        borderTopWidth: r,
        borderBottomWidth: r,
        borderLeftWidth: 1.6 * r,
        borderTopColor: 'transparent',
        borderBottomColor: 'transparent',
        borderLeftColor: color,
      }}
    />
  );
}

/** `widgets::pause_bars`. */
export function PauseBars({ r, color, box }: { r: number; color: string; box: number }) {
  return (
    <>
      {[-r * 0.45, r * 0.45].map((dx) => (
        <View
          key={dx}
          style={{ position: 'absolute', left: box / 2 + dx - (r * 0.42) / 2, top: box / 2 - (r * 1.7) / 2, width: r * 0.42, height: r * 1.7, borderRadius: 1.5, backgroundColor: color }}
        />
      ))}
    </>
  );
}

/** The buffering arc: three quarters of a circle of 9 (the desktop's runs 4.2 rad), 2.5 wide. */
export function Arc({ color, box }: { color: string; box: number }) {
  const r = 9 + 2.5 / 2;
  return (
    <View
      style={{
        position: 'absolute',
        left: box / 2 - r,
        top: box / 2 - r,
        width: 2 * r,
        height: 2 * r,
        borderRadius: r,
        borderWidth: 2.5,
        borderColor: color,
        borderTopColor: 'transparent',
      }}
    />
  );
}
