// What the app is drawn over (`shell::background`). Until the Kawarp shader comes over
// (docs/mobile/PLAN.md, milestone 7) it's the colours it would move: art.rs's 64×64 of
// the playing cover, stretched and softened, under the desktop's readability gradient.
// Light pages have the theme's page colour.
import { useMemo } from 'react';
import { Image, StyleSheet, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import YtmCore from '../modules/ytm-core';
import { usePlayer } from '../core';
import { useTheme } from '../theme';

export function Backdrop({ light }: { light: boolean }) {
  const t = useTheme();
  const state = usePlayer();
  const id = state?.cover?.id;
  const accent = state?.cover?.accent;
  // A new cover's colours once the core has them (the state says which cover they're of,
  // and its accent changes when they've come).
  // eslint-disable-next-line react-hooks/exhaustive-deps -- the accent says the colours came
  const uri = useMemo(() => (id ? YtmCore.backdrop() : null), [id, accent]);
  const c = t.color;
  if (light) return <View style={[StyleSheet.absoluteFill, { backgroundColor: c.page }]} />;
  return (
    <View style={[StyleSheet.absoluteFill, { backgroundColor: c.bg }]}>
      {uri ? <Image source={{ uri }} blurRadius={6} resizeMode="cover" style={StyleSheet.absoluteFill} /> : null}
      {/* The readability gradient: shade(0.12) at the top to shade(0.55) at the bottom. */}
      <LinearGradient colors={['rgba(0,0,0,0.12)', 'rgba(0,0,0,0.55)']} style={StyleSheet.absoluteFill} />
    </View>
  );
}
