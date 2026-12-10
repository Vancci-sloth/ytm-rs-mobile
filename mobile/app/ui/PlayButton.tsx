// The player bar's play button (`shell::player_bar`, Disc style): a disc whose triangle
// shrinks into pause bars as it plays, or a turning arc while the song loads.
import { useEffect, useMemo, useState } from 'react';
import { Animated, Easing, Pressable, View } from 'react-native';
import { tr } from '../core';
import { useTheme } from '../theme';
import { curve, easeOut, useLinear } from './anim';
import { Arc, PauseBars, Triangle } from './shapes';

/** `plain`: the glyph alone, no disc under it (the mini player's, as YouTube Music's). */
export function PlayButton({ playing, buffering, onPress, radius = 23, plain = false }: { playing: boolean; buffering: boolean; onPress(): void; radius?: number; plain?: boolean }) {
  const t = useTheme();
  // The disc is white on dark pages, the text's colour on light ones; the glyph reads on it.
  // In the accent with Accent-colored controls, or a theme's own (`PlayButton::Accent`).
  const accent = t.tokens.choices.accentControls || t.tokens.preset.app?.accent_controls || t.tokens.preset.chrome?.play_button === 'accent';
  const disc = accent ? t.color.accent : t.light ? t.color.text : '#ffffff';
  const fill = plain ? 'transparent' : disc;
  const glyph = plain ? (accent ? t.color.accent : t.color.text) : accent ? t.color.onAccent : t.color.onText;
  // Without the disc around it the glyph is drawn bigger.
  const grow = (radius / 23) * (plain ? 1.35 : 1);
  const lin = useLinear(playing || buffering, t.dur(0.18));
  const m = useMemo(() => curve(lin, easeOut), [lin]);
  const press = useState(() => new Animated.Value(1))[0];
  const spin = useState(() => new Animated.Value(0))[0];

  useEffect(() => {
    if (!buffering) return;
    spin.setValue(0);
    // 6 rad/s, as the desktop's arc turns.
    const a = Animated.loop(Animated.timing(spin, { toValue: 1, duration: ((2 * Math.PI) / 6) * 1000, easing: Easing.linear, useNativeDriver: true }));
    a.start();
    return () => a.stop();
  }, [buffering, spin]);

  const s = useMemo(
    () => ({
      triScale: m.interpolate({ inputRange: [0, 0.3, 1], outputRange: [1, 0.4, 0.4] }),
      triOpacity: m.interpolate({ inputRange: [0, 0.5, 0.5001, 1], outputRange: [1, 1, 0, 0] }),
      barScale: m.interpolate({ inputRange: [0, 0.7, 1], outputRange: [0.4, 0.4, 1] }),
      barOpacity: m.interpolate({ inputRange: [0, 0.5, 0.5001, 1], outputRange: [0, 0, 1, 1] }),
      rotate: spin.interpolate({ inputRange: [0, 1], outputRange: ['0deg', '360deg'] }),
    }),
    [m, spin],
  );

  const box = radius * 2;
  const glyphBox = 24;
  // The glyph is drawn for the bar's disc (23) and grows with a bigger one.
  const at = { position: 'absolute' as const, left: radius - glyphBox / 2, top: radius - glyphBox / 2, width: glyphBox, height: glyphBox, transform: [{ scale: grow }] };
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={tr(playing ? 'ui-pause' : 'ui-play')}
      onPress={onPress}
      onPressIn={() => Animated.timing(press, { toValue: 0.92, duration: 60, useNativeDriver: true }).start()}
      onPressOut={() => Animated.timing(press, { toValue: 1, duration: 90, useNativeDriver: true }).start()}
      hitSlop={4}
    >
      <Animated.View style={{ width: box, height: box, borderRadius: radius, backgroundColor: fill, transform: [{ scale: press }] }}>
        {buffering ? (
          <Animated.View style={[at, { transform: [{ scale: grow }, { rotate: s.rotate }] }]}>
            <Arc color={glyph} box={glyphBox} />
          </Animated.View>
        ) : null}
        {/* Kept while the arc turns, only hidden: drawn again, its animated views would come
            back as the value stood before the load (the triangle, playing). */}
        <View style={[at, { opacity: buffering ? 0 : 1 }]}>
          <Animated.View style={{ position: 'absolute', inset: 0, opacity: s.triOpacity, transform: [{ scale: s.triScale }] }}>
            <Triangle r={8.5} color={glyph} box={glyphBox} />
          </Animated.View>
          <Animated.View style={{ position: 'absolute', inset: 0, opacity: s.barOpacity, transform: [{ scale: s.barScale }] }}>
            <PauseBars r={8} color={glyph} box={glyphBox} />
          </Animated.View>
        </View>
      </Animated.View>
    </Pressable>
  );
}
