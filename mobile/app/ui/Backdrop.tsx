// What the app is drawn over: the desktop's own background (`shell::background`, and
// Now playing's `nowplaying::backdrop`), the Kawarp shader moving the cover's colours,
// drawn by the core on a surface of its own (mobile/rust/src/stage.rs). Pages of one plain
// colour need none: they're painted here.
import { Animated, processColor, StyleSheet, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { usePlayerOf } from '../core';
import { Stage } from '../modules/ytm-core';
import { colorOf, useTheme } from '../theme';
import { topScrollY } from './TopBar';

/** `tint`: Now playing's is this, from its top to its bottom, instead of the desktop's. */
export function Backdrop({ light, nowPlaying, tint }: { light?: boolean; nowPlaying?: boolean; tint?: readonly [string, string] }) {
  const { plain } = useTheme().color;
  if (plain && !nowPlaying) return <View pointerEvents="none" style={[StyleSheet.absoluteFill, { backgroundColor: plain }]} />;
  return <Stage kind={nowPlaying ? 'nowPlaying' : 'page'} light={!!light} tint={tint?.map((c) => processColor(c)!)} pointerEvents="none" style={StyleSheet.absoluteFill} />;
}

/** Home's glow on a theme with flat pages that glows in the cover's colour (YouTube
 * Music's): the playing song's colour down the top of the screen, gone as the page scrolls. */
export function PageGlow() {
  const t = useTheme();
  const cover = usePlayerOf((p) => p?.cover?.accent);
  if (t.light || t.tokens.preset.background?.mode !== 'accent_gradient' || t.tokens.preset.app?.page_bg !== 'solid') return null;
  // Nothing playing: a quiet violet, as the app's own colour.
  const own = cover ? colorOf(cover) : [96, 84, 120];
  // Quieter than the cover's own colour: a quarter of the way to its grey.
  const grey = 0.3 * own[0] + 0.59 * own[1] + 0.11 * own[2];
  const c = [0, 1, 2].map((i) => Math.round(own[i] + (grey - own[i]) * 0.25));
  const at = (a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;
  return (
    <Animated.View pointerEvents="none" style={{ position: 'absolute', left: 0, right: 0, top: 0, height: 360, opacity: topScrollY.interpolate({ inputRange: [0, 200], outputRange: [1, 0], extrapolate: 'clamp' }) }}>
      <LinearGradient colors={[at(0.42), at(0.26), at(0.09), at(0)]} locations={[0, 0.35, 0.7, 1]} style={StyleSheet.absoluteFill} />
    </Animated.View>
  );
}
