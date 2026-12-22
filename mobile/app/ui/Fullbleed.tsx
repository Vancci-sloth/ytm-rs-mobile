// A theme's cover filling Now playing's screen (`nowplaying::backdrop`): between the core's
// background and its scrim, darkened to the theme's level, crossfading to the next song's
// where the theme says so (`nowplaying::fullbleed_fade`, eased as `theme::ease_in_out`).
import { useEffect, useMemo, useState } from 'react';
import { Animated, Easing, Image, PixelRatio, StyleSheet, useWindowDimensions, View } from 'react-native';
import YtmCore from '../modules/ytm-core';
import { useCurrent, usePlayer, type Thumb } from '../core';

type Shown = { id: string; thumbs: Thumb[]; old: Thumb[] | null };

export function Fullbleed() {
  const fb = usePlayer()?.fullbleed;
  const track = useCurrent();
  const { width, height } = useWindowDimensions();
  const [shown, setShown] = useState<Shown | null>(null);
  const [k] = useState(() => new Animated.Value(1));

  // A new song: the one before stays under it as it fades in.
  if (track && track.id !== shown?.id) setShown({ id: track.id, thumbs: track.thumbs, old: shown && fb?.fade ? shown.thumbs : null });
  const [delay, secs] = fb?.fade ?? [0, 0];
  const old = shown?.old;
  useEffect(() => {
    if (!old) {
      k.setValue(1);
      return;
    }
    k.setValue(0);
    const a = Animated.timing(k, { toValue: 1, delay: delay * 1000, duration: Math.max(0.05, secs) * 1000, easing: Easing.inOut(Easing.cubic), useNativeDriver: true });
    // Covered by now: it isn't kept in memory the whole song.
    a.start(({ finished }) => finished && setShown((s) => (s && s.old === old ? { ...s, old: null } : s)));
    return () => a.stop();
  }, [k, old, delay, secs]);

  if (!fb || !shown) return null;
  return (
    <View pointerEvents="none" style={StyleSheet.absoluteFill}>
      {shown.old ? <Fill thumbs={shown.old} w={width} h={height} /> : null}
      <Animated.View style={[StyleSheet.absoluteFill, { opacity: k }]}>
        <Fill thumbs={shown.thumbs} w={width} h={height} />
      </Animated.View>
      <View style={[StyleSheet.absoluteFill, { backgroundColor: '#000', opacity: 1 - fb.light }]} />
    </View>
  );
}

/** `widgets::paint_cover_fill`: the cover's square cropped to the screen, keeping its middle. */
function Fill({ thumbs, w, h }: { thumbs: Thumb[]; w: number; h: number }) {
  const px = Math.min(1200, Math.max(200, Math.round(Math.max(w, h) * PixelRatio.get())));
  const key = JSON.stringify(thumbs);
  const picked = useMemo<{ url: string; uv: [number, number, number, number] } | null>(() => {
    const json = YtmCore.coverImage(key, px);
    return json ? JSON.parse(json) : null;
  }, [key, px]);
  if (!picked) return null;
  const [x0, y0, x1, y1] = picked.uv;
  const aspect = w / Math.max(1, h);
  const [uw, uh] = [x1 - x0, y1 - y0];
  const [sw, sh] = aspect >= 1 ? [uw, uh / aspect] : [uw * aspect, uh];
  const [cx, cy] = [(x0 + x1) / 2, (y0 + y1) / 2];
  const iw = w / sw;
  const ih = h / sh;
  return <Image source={{ uri: picked.url }} fadeDuration={0} style={{ position: 'absolute', width: iw, height: ih, left: -(cx - sw / 2) * iw, top: -(cy - sh / 2) * ih }} />;
}
