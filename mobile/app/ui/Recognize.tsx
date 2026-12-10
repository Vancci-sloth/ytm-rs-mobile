// Recognize song's card (the desktop's `ui/recognize.rs`), above the player bar while it
// listens through the microphone and for a while with what Shazam heard: the cover (or a
// badge with rings while it hears something), the title and line, and under them Play and
// Add to playlist, or the meter of what it hears. The core says what it shows and when it
// goes (mobile/rust/src/recognizing.rs).
import { useEffect, useRef, useState } from 'react';
import { Animated, Easing, Pressable, Text, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { recognize, tr, useRecognize, type RecognizeCard } from '../core';
import YtmCore from '../modules/ytm-core';
import { colorOf, css, lerpColor, onFill, useTheme } from '../theme';
import { Cover } from './Cover';
import { Pill } from './controls';
import { I, Icon } from './icon';

const ART = 64;
/** How many bars the meter has (`recognize::BARS`). */
const BARS = 24;
/** After Play or Add to playlist: up this long, then it fades (`ACTED_HOLD`, `FADE`). */
const ACTED_HOLD = 3000;
const FADE = 0.4;
const FLAT: number[] = Array(BARS).fill(0);

export function RecognizeCardLayer({ bottom }: { bottom: number }) {
  const t = useTheme();
  const card = useRecognize();
  // The last card, kept while it fades out.
  const [shown, setShown] = useState<RecognizeCard | null>(card);
  const v = useState(() => new Animated.Value(0))[0];
  if (card && card !== shown) setShown(card);

  useEffect(() => {
    if (card) {
      v.stopAnimation();
      const a = card.acted
        ? Animated.sequence([Animated.delay(ACTED_HOLD), Animated.timing(v, { toValue: 0, duration: t.durHand(FADE), useNativeDriver: true })])
        : Animated.timing(v, { toValue: 1, duration: t.durHand(0.25), easing: Easing.out(Easing.cubic), useNativeDriver: true });
      a.start();
      return () => a.stop();
    }
    const a = Animated.timing(v, { toValue: 0, duration: t.durHand(FADE * 0.5), useNativeDriver: true });
    a.start(({ finished }) => finished && setShown(null));
    return () => a.stop();
  }, [card, v, t]);

  if (!shown) return null;
  return (
    <Animated.View
      pointerEvents={card ? 'box-none' : 'none'}
      style={{
        position: 'absolute',
        left: 12,
        right: 12,
        bottom: bottom + 10,
        opacity: v,
        transform: [{ translateY: v.interpolate({ inputRange: [0, 1], outputRange: [14, 0] }) }],
      }}
    >
      <Card card={shown} />
    </Animated.View>
  );
}

function Card({ card }: { card: RecognizeCard }) {
  const t = useTheme();
  const c = t.color;
  const buttons = !!card.track && !card.played;
  return (
    <View
      style={{
        flexDirection: 'row',
        padding: 12,
        borderRadius: 12,
        backgroundColor: c.menuSolid,
        borderWidth: 1,
        borderColor: t.glass(0.14),
        elevation: 8,
        shadowColor: '#000',
        shadowOpacity: 0.45,
        shadowRadius: 24,
        shadowOffset: { width: 0, height: 8 },
      }}
    >
      {card.track ? <Cover thumbs={card.track.thumbs} side={ART} radius={t.tokens.radius.thumb + 1} /> : <Badge card={card} />}
      <View style={{ flex: 1, marginLeft: 12, minHeight: ART, justifyContent: 'space-between' }}>
        <View style={{ paddingRight: 30 }}>
          <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: c.text }]}>
            {card.title}
          </Text>
          <Text numberOfLines={buttons ? 1 : 2} style={[t.font('regular', 12.5), { color: c.textDim, marginTop: 2 }]}>
            {card.line}
          </Text>
        </View>
        {buttons ? (
          <View style={{ flexDirection: 'row', gap: 8, marginTop: 8 }}>
            {card.playable ? <Pill label={tr('recognize-play')} glyph={I.PLAY} primary onPress={() => recognize('Play')} /> : null}
            <Pill label={tr('recognize-playlist')} glyph={I.LIST_PLUS} onPress={() => recognize('Playlist')} />
          </View>
        ) : card.played ? (
          <Text style={[t.font('semibold', 11.5), { color: c.accent, marginTop: 6 }]}>{tr('recognize-playing')}</Text>
        ) : (
          <Meter busy={card.busy} lit={!card.failed} />
        )}
      </View>
      {/* Close: Cancel while it listens, else Dismiss. */}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={tr(card.busy ? 'recognize-cancel' : 'recognize-dismiss')}
        onPress={() => recognize('Close')}
        hitSlop={8}
        style={({ pressed }) => ({ position: 'absolute', top: 6, right: 6, width: 30, height: 30, borderRadius: 8, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? 'rgb(196,43,28)' : 'transparent' })}
      >
        {({ pressed }) => <Icon glyph={I.X} size={14} color={pressed ? '#ffffff' : c.textDim} />}
      </Pressable>
    </View>
  );
}

/** While it listens: the headphones in a circle, the accent's while it hears something,
 * with rings going out from it; an X once it failed. */
function Badge({ card }: { card: RecognizeCard }) {
  const t = useTheme();
  const lit = card.pulse != null;
  const ring = useState(() => new Animated.Value(0))[0];
  useEffect(() => {
    if (!card.pulse) return;
    ring.setValue(0);
    const a = Animated.loop(Animated.timing(ring, { toValue: 1, duration: 1000 / card.pulse, easing: Easing.linear, useNativeDriver: true }));
    a.start();
    return () => a.stop();
  }, [card.pulse, ring]);
  const rings = [0, 0.5].map((k) => {
    const phase = Animated.modulo(Animated.add(ring, k), 1);
    return (
      <Animated.View
        key={k}
        style={{
          position: 'absolute',
          width: 40,
          height: 40,
          borderRadius: 20,
          borderWidth: 2,
          borderColor: t.color.accent,
          opacity: phase.interpolate({ inputRange: [0, 1], outputRange: [0.55, 0] }),
          // From the circle's edge out 14 points.
          transform: [{ scale: phase.interpolate({ inputRange: [0, 1], outputRange: [1, 68 / 40] }) }],
        }}
      />
    );
  });
  return (
    <View style={{ width: ART, height: ART, borderRadius: t.tokens.radius.thumb + 1, backgroundColor: t.glassPanel(0.08), alignItems: 'center', justifyContent: 'center', overflow: 'hidden' }}>
      {lit ? rings : null}
      <View style={{ width: 40, height: 40, borderRadius: 20, alignItems: 'center', justifyContent: 'center', backgroundColor: lit ? t.color.accent : t.glassPanel(0.1) }}>
        <Icon glyph={card.failed ? I.X : I.HEADPHONES} size={20} color={lit ? css(onFill(colorOf(t.color.accent))) : t.color.textDim} />
      </View>
    </View>
  );
}

/** What it hears, from low to high: each bar up at once to what it hears there, falling
 * back slowly; in the accent fading to lavender, or flat and dim once it's done. */
function Meter({ busy, lit }: { busy: boolean; lit: boolean }) {
  const t = useTheme();
  const [bars, setBars] = useState<number[]>(() => Array(BARS).fill(0));
  const last = useRef(0);
  useEffect(() => {
    if (!busy) return;
    const id = setInterval(() => {
      const heard = YtmCore.recognizeBars();
      const now = Date.now();
      const fall = 1 - Math.exp(-Math.min(0.1, (now - (last.current || now)) / 1000) * 6);
      last.current = now;
      setBars((shown) => shown.map((s, i) => ((heard[i] ?? 0) > s ? heard[i] : s - (s - (heard[i] ?? 0)) * fall)));
    }, 33);
    return () => clearInterval(id);
  }, [busy]);
  const accent = colorOf(t.color.accent);
  const top = lit ? t.color.accent : t.glassPanel(0.14);
  const low = lit ? css(lerpColor(accent, colorOf('#A99CFF'), 0.6)) : t.glassPanel(0.14);
  return (
    <View style={{ height: 24, flexDirection: 'row', alignItems: 'flex-end', gap: 3 }}>
      {(busy ? bars : FLAT).map((level, i) => (
        <LinearGradient key={i} colors={[top, low]} style={{ flex: 1, height: 3 + 21 * level, borderRadius: 1 }} />
      ))}
    </View>
  );
}
