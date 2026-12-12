// Ratings as the desktop draws them (`ratings.rs`, `widgets::heart`, `widgets::dislike`): the
// heart that likes the song heard, with its hold to take a like away (Safe likes), the
// player's dislike button, and a row's heart or dislike.
import { useEffect, useRef, useState } from 'react';
import { Animated, Easing, Image, PixelRatio, Pressable, Text, View } from 'react-native';
import { tr } from '../core';
import YtmCore from '../modules/ytm-core';
import { useTheme } from '../theme';
import { Glyph, I, ICONS } from './icon';

const RED = '#ff3048';

const shapes = new Map<string, string | null>();

const GLYPHS = { heart: I.HEART, heartFill: I.HEART_FILL, dislike: I.THUMBS_DOWN, dislikeFill: I.THUMBS_DOWN_FILL } as const;

/** One of the desktop's drawn shapes, `size` points, in `color`: "heart" (its lines),
 * "heartFill", "dislike", "dislikeFill" (the icon font's, `widgets::heart`), and
 * "spotify" (the logo's arcs, drawn by the core). The heart's square is a quarter bigger
 * than it. */
export function Shape({ kind, size, color, style }: { kind: 'heart' | 'heartFill' | 'dislike' | 'dislikeFill' | 'spotify'; size: number; color: string; style?: object }) {
  const ratio = PixelRatio.get();
  if (kind !== 'spotify') {
    const heart = kind.startsWith('heart');
    const box = heart ? size * 1.25 : size;
    // The heart is 20 of the font's 24 units wide, and `size` is its own width.
    const em = heart ? size * 1.13 : size;
    return (
      <View style={[{ width: box, height: box }, style]}>
        <Glyph font={ICONS} glyph={GLYPHS[kind]} size={em} color={color} style={{ position: 'absolute', left: (box - em) / 2, top: (box - em) / 2 }} />
      </View>
    );
  }
  const px = Math.max(8, Math.round(size * ratio) & ~1);
  const key = `${kind}:${px}`;
  if (!shapes.has(key)) shapes.set(key, YtmCore.shapePng(kind, px, ratio));
  const uri = shapes.get(key);
  return uri ? <Image source={{ uri, width: px, height: px }} style={[{ width: size, height: size, tintColor: color }, style]} /> : null;
}

/** The hint over a heart let go too soon (`unlike_hint`): "Hold to remove", for 3 s. */
function Hint() {
  const t = useTheme();
  return (
    <View pointerEvents="none" style={{ position: 'absolute', bottom: '100%', marginBottom: 4, alignSelf: 'center', paddingHorizontal: 8, paddingVertical: 4, borderRadius: t.corner(7), backgroundColor: t.color.menuSolid, elevation: 6 }}>
      <Text numberOfLines={1} style={[t.font('semibold', 12), { color: t.color.text }]}>
        {tr('settings-ratings-hold-to-remove')}
      </Text>
    </View>
  );
}

/** A heart that likes, or takes a like away (`like_gesture`): with Safe likes on, a liked
 * heart must be held `holdMs`, emptying toward grey as it's held; let go early, it fills
 * back over a second and says to hold it. */
export function Heart({
  liked,
  confirm,
  holdMs,
  size,
  hit,
  color,
  fill,
  label,
  onRate,
}: {
  liked: boolean;
  confirm: boolean;
  holdMs: number;
  size: number;
  hit: number;
  color: string;
  fill: string;
  label: string;
  onRate(like: boolean): void;
}) {
  const t = useTheme();
  const progress = useState(() => new Animated.Value(0))[0];
  const pop = useState(() => new Animated.Value(liked ? 1 : 0))[0];
  const [hint, setHint] = useState(false);
  const holding = useRef<Animated.CompositeAnimation | null>(null);
  const done = useRef(false);
  // Liked: the heart fills and swells once (`pop`, 0.3 s).
  useEffect(() => {
    Animated.timing(pop, { toValue: liked ? 1 : 0, duration: t.dur(0.3), easing: Easing.out(Easing.cubic), useNativeDriver: true }).start();
  }, [liked, pop, t]);
  useEffect(() => {
    if (!hint) return;
    const id = setTimeout(() => setHint(false), 3000);
    return () => clearTimeout(id);
  }, [hint]);
  const guarded = liked && confirm;
  const scale = pop.interpolate({ inputRange: [0, 0.5, 1], outputRange: [1, 1.25, 1] });
  const fillOpacity = Animated.multiply(pop, progress.interpolate({ inputRange: [0, 1], outputRange: [1, 0] }));
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      hitSlop={4}
      onPressIn={() => {
        if (!guarded) return;
        done.current = false;
        holding.current = Animated.timing(progress, { toValue: 1, duration: holdMs, easing: Easing.linear, useNativeDriver: true });
        holding.current.start(({ finished }) => {
          if (finished) {
            done.current = true;
            onRate(false);
            progress.setValue(0);
          }
        });
      }}
      onPressOut={() => {
        if (!guarded || done.current) return;
        holding.current?.stop();
        setHint(true);
        Animated.timing(progress, { toValue: 0, duration: t.durHand(1), easing: Easing.linear, useNativeDriver: true }).start();
      }}
      onPress={() => {
        if (!guarded) onRate(!liked);
      }}
      style={({ pressed }) => ({ width: hit, height: hit, borderRadius: hit / 2, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}
    >
      {hint ? <Hint /> : null}
      <Animated.View style={{ width: size * 1.25, height: size * 1.25, transform: [{ scale }] }}>
        <Animated.View style={{ position: 'absolute', opacity: fillOpacity }}>
          <Shape kind="heartFill" size={size} color={fill} />
        </Animated.View>
        <Shape kind="heart" size={size} color={liked ? color : t.color.textDim} />
        {/* Held: the outline greys as the fill empties. */}
        <Animated.View style={{ position: 'absolute', opacity: progress }}>
          <Shape kind="heart" size={size} color={t.color.textDim} />
        </Animated.View>
      </Animated.View>
    </Pressable>
  );
}

/** The player's dislike button (`ratings::player_button`): red and filled once disliked. */
export function DislikeButton({ disliked, size, hit, onPress }: { disliked: boolean; size: number; hit: number; onPress(): void }) {
  const t = useTheme();
  const label = tr(disliked ? 'ui-remove-dislike' : 'ui-dislike-song');
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      hitSlop={4}
      style={({ pressed }) => ({ width: hit, height: hit, borderRadius: hit / 2, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}
    >
      <View style={{ width: size, height: size }}>
        {disliked ? <Shape kind="dislikeFill" size={size} color={RED} style={{ position: 'absolute' }} /> : null}
        <Shape kind="dislike" size={size} color={disliked ? RED : t.color.textDim} />
      </View>
    </Pressable>
  );
}

export { RED };
