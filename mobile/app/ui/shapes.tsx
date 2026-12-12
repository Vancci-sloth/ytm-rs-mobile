// The play button's shapes: the play and pause icons of the icon font, placed as the
// desktop places them (`widgets::play_triangle`, `pause_bars`), and the buffering arc as
// a plain view. Each is drawn about the middle of a `box`-sized square.
import { View } from 'react-native';
import { Glyph, I, ICONS } from './icon';

/** `widgets::play_triangle`: `r` tall each way, its centroid (not its box) in the middle.
 * The drawing is 20 of the font's 24 units tall, its centroid 9.87 units in. */
export function Triangle({ r, color, box }: { r: number; color: string; box: number }) {
  const em = (2 * r * 24) / 20;
  return <Glyph font={ICONS} glyph={I.PLAY} size={em} color={color} style={{ position: 'absolute', left: box / 2 - (9.87 / 24) * em, top: box / 2 - em / 2 }} />;
}

/** `widgets::pause_bars`: 1.8 `r` tall, the drawing 19.4 units of the font's 24. */
export function PauseBars({ r, color, box }: { r: number; color: string; box: number }) {
  const em = (1.8 * r * 24) / 19.4;
  return <Glyph font={ICONS} glyph={I.PAUSE} size={em} color={color} style={{ position: 'absolute', left: box / 2 - em / 2, top: box / 2 - em / 2 }} />;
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
