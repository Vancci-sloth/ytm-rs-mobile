// A card (`widgets::card`): the cover, square or round for an artist, its title on up to
// two lines and a linked subtitle, ⋮ for its menu. Its play button rests on the item
// playing (as pause or play) and rises in while it's pressed; tapping the card opens it.
import { memo, useMemo, useState } from 'react';
import { Animated, Pressable, Text, View, type GestureResponderEvent } from 'react-native';
import { act, getPlayer, usePlayerOf, type Card as CardData, type PlayerState, type Target } from '../core';
import { useTheme } from '../theme';
import { useAnimBool } from './anim';
import { TOUCH_DELAY } from './controls';
import { Cover } from './Cover';
import { openMenu } from './Menu';
import { PauseBars, Triangle } from './shapes';
import { Linked } from './SongRow';

const idOf = (t: Target) => ('Song' in t ? `s:${t.Song.id}` : 'Album' in t ? `a:${t.Album}` : 'Playlist' in t ? `p:${t.Playlist}` : `r:${t.Artist}`);

/** `Some(playing)` when `target` is what's loaded: the current song, or the album,
 * playlist or artist the queue came from (`widgets::active_state`). */
export function activeState(p: PlayerState | null, target: Target): boolean | null {
  if (!p) return null;
  if ('Song' in target) {
    const cur = p.index != null ? p.queue[p.index] : undefined;
    return cur?.id === target.Song.id ? p.playing : null;
  }
  return p.source && idOf(p.source) === idOf(target) ? p.playing : null;
}

/** `activeState` of `target`, watched: what shows it is drawn again when it changes, and
 * not for anything else the player says. */
export const useActive = (target: Target) => usePlayerOf((p) => activeState(p, target));

/** What the card's play button does: the item playing pauses or goes on; a song starts its
 * radio; the rest play from the start. */
export function playTarget(target: Target) {
  if (activeState(getPlayer(), target) != null) act({ type: 'TogglePlay' });
  else if ('Song' in target) act({ type: 'Open', target });
  else act({ type: 'PlayCollection', target, shuffle: false });
}

export const Card = memo(function Card({ card, width, even }: { card: CardData; width: number; even?: boolean }) {
  const t = useTheme();
  const [pressed, setPressed] = useState(false);
  const active = useActive(card.target);
  const h = useAnimBool(pressed, t.dur(0.22));
  const look = t.tokens.preset.app?.card_look ?? {};
  const radius = card.round ? width / 2 : Math.min(40, Math.max(0, t.tokens.radius.card));
  const hoverK = look.hover_k ?? 1;
  const s = useMemo(
    () => ({
      zoom: h.interpolate({ inputRange: [0, 1], outputRange: [1, 1 + 0.06 * hoverK] }),
      dim: h.interpolate({ inputRange: [0, 1], outputRange: [0, 0.28] }),
      lift: h.interpolate({ inputRange: [0, 1], outputRange: [8, 0] }),
    }),
    [h, hoverK],
  );
  const menu = (e: GestureResponderEvent) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY);
  const showPlay = active != null;
  return (
    <View style={{ width }}>
      <Pressable
        onPress={() => act({ type: 'Open', target: card.target })}
        onLongPress={menu}
        delayLongPress={400}
        unstable_pressDelay={TOUCH_DELAY}
        onPressIn={() => setPressed(true)}
        onPressOut={() => setPressed(false)}
      >
        <View style={{ width, height: width, borderRadius: radius, overflow: 'hidden' }}>
          <Animated.View style={{ transform: [{ scale: s.zoom }] }}>
            <Cover thumbs={card.thumbs} side={width} radius={radius} />
          </Animated.View>
          {!card.round ? <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, backgroundColor: '#000', opacity: s.dim }} /> : null}
        </View>
        <Text numberOfLines={2} style={[t.font(look.title_weight ?? 'semibold', 14), { color: t.color.text, marginTop: 4, marginBottom: 2, textAlign: card.round ? 'center' : 'left' }]}>
          {card.title}
        </Text>
      </Pressable>
      {/* No menu button, as YouTube Music's cards: a long press opens it. */}
      {/* In a grid every card keeps room for two lines under its name, so the rows line up. */}
      <View style={even ? { minHeight: 38 } : null}>
        <Linked
          text={card.subtitle}
          links={card.links}
          style={[t.font('regular', 14), { textAlign: card.round ? 'center' : 'left' }]}
          color={t.color.textDim}
          lines={2}
          onPress={() => act({ type: 'Open', target: card.target })}
          onLongPress={menu}
        />
      </View>
      {/* The play button: 44 across, 30 in from the cover's corner, rising 8 into place. */}
      <Animated.View
        pointerEvents={showPlay || pressed ? 'auto' : 'none'}
        style={{ position: 'absolute', left: width - 30 - 22, top: width - 30 - 22, opacity: showPlay ? 1 : h, transform: [{ translateY: showPlay ? 0 : s.lift }] }}
      >
        <Pressable accessibilityRole="button" accessibilityLabel={card.title} onPress={() => playTarget(card.target)} hitSlop={4}>
          <View style={{ width: 44, height: 44, borderRadius: 22, backgroundColor: t.shade(0.62) }}>
            {active ? <PauseBars r={10} color="#ffffff" box={44} /> : <Triangle r={10} color="#ffffff" box={44} />}
          </View>
        </Pressable>
      </Animated.View>
    </View>
  );
});
