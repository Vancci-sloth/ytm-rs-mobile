// A card (`widgets::card`): the cover, square or round for an artist, its title on up to
// two lines and a linked subtitle, ⋮ for its menu. Its play button rests on the item
// playing (as pause or play) and rises in while it's pressed; tapping the card opens it.
import { useMemo, useState } from 'react';
import { Animated, Pressable, Text, View, type GestureResponderEvent } from 'react-native';
import { act, usePlayer, type Card as CardData, type PlayerState, type Target } from '../core';
import { useTheme } from '../theme';
import { useAnimBool } from './anim';
import { Cover } from './Cover';
import { I, Icon } from './icon';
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

/** What the card's play button does: the item playing pauses or goes on; a song starts its
 * radio; the rest play from the start. */
export function playTarget(p: PlayerState | null, target: Target) {
  if (activeState(p, target) != null) act({ type: 'TogglePlay' });
  else if ('Song' in target) act({ type: 'Open', target });
  else act({ type: 'PlayCollection', target, shuffle: false });
}

export function Card({ card, width }: { card: CardData; width: number }) {
  const t = useTheme();
  const p = usePlayer();
  const [pressed, setPressed] = useState(false);
  const active = activeState(p, card.target);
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
        onPressIn={() => setPressed(true)}
        onPressOut={() => setPressed(false)}
      >
        <View style={{ width, height: width, borderRadius: radius, overflow: 'hidden' }}>
          <Animated.View style={{ transform: [{ scale: s.zoom }] }}>
            <Cover thumbs={card.thumbs} side={width} radius={radius} />
          </Animated.View>
          {!card.round ? <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, backgroundColor: '#000', opacity: s.dim }} /> : null}
        </View>
        <Text numberOfLines={2} style={[t.font(look.title_weight ?? 'semibold', look.title_px ?? 14.5), { color: t.color.text, marginTop: 10 }]}>
          {card.title}
        </Text>
      </Pressable>
      <View style={{ flexDirection: 'row', alignItems: 'flex-start', marginTop: 4 }}>
        <View style={{ flex: 1, marginRight: 6 }}>
          <Linked text={card.subtitle} links={card.links} style={t.font('regular', 13)} color={t.color.textDim} />
        </View>
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={card.title}
          onPress={menu}
          hitSlop={6}
          style={({ pressed: down }) => ({ width: 30, height: 30, marginTop: -6, marginRight: 1, borderRadius: t.corner(7), alignItems: 'center', justifyContent: 'center', backgroundColor: down ? t.glass(0.16) : 'transparent' })}
        >
          <Icon glyph={I.ELLIPSIS_VERTICAL} size={18} color={t.color.textDim} />
        </Pressable>
      </View>
      {/* The play button: 44 across, 30 in from the cover's corner, rising 8 into place. */}
      <Animated.View
        pointerEvents={showPlay || pressed ? 'auto' : 'none'}
        style={{ position: 'absolute', left: width - 30 - 22, top: width - 30 - 22, opacity: showPlay ? 1 : h, transform: [{ translateY: showPlay ? 0 : s.lift }] }}
      >
        <Pressable accessibilityRole="button" accessibilityLabel={card.title} onPress={() => playTarget(p, card.target)} hitSlop={4}>
          <View style={{ width: 44, height: 44, borderRadius: 22, backgroundColor: t.shade(0.62) }}>
            {active ? <PauseBars r={10} color="#ffffff" box={44} /> : <Triangle r={10} color="#ffffff" box={44} />}
          </View>
        </Pressable>
      </Animated.View>
    </View>
  );
}
