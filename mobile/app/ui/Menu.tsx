// The song and card menus (`widgets::song_menu`, `card_menu_contents`), as the core lists
// them: a long press is the desktop's right click, ⋮ its button. A song's or a card's
// comes up from the bottom as a sheet, the way YouTube Music's does: whose it is at the
// top with its heart, what's reached for most as three big buttons, the rest as rows.
// Rows made here (a page's ⋮, a sort's choices) pop up where they were asked for.
// Each row does its act and closes the menu; a tap outside or Back closes it.
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { Animated, BackHandler, Easing, PanResponder, Pressable, ScrollView, Text, View, useWindowDimensions } from 'react-native';
import { act, menuOf, tr, useInsets, useRatings, type MenuItem, type MenuOf, type Thumb } from '../core';
import { useTheme } from '../theme';
import { Cover } from './Cover';
import { glyphOf, I, Icon } from './icon';
import { Heart } from './Rating';

type Open = { items: MenuItem[]; of?: MenuOf; x: number; y: number; at: number };
type Row = Exclude<MenuItem, { divider: true }>;

let open: Open | null = null;
const subs = new Set<() => void>();
const set = (o: Open | null) => {
  open = o;
  subs.forEach((f) => f());
};

/** Bring up `of`'s menu (a sheet: where it was pressed doesn't place it). */
export function openMenu(of: MenuOf, x: number, y: number) {
  set({ items: menuOf(of), of, x, y, at: Date.now() });
}

/** Pop up rows made here (a page's ⋮, a sort's choices) at the point pressed. */
export function openItems(items: MenuItem[], x: number, y: number) {
  set({ items, x, y, at: Date.now() });
}

export const closeMenu = () => set(null);

const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

const typeOf = (it: Row) => (it.act as { type?: string }).type;

export function MenuLayer() {
  const shown = useSyncExternalStore(subscribe, () => open);
  useEffect(() => {
    if (!shown) return;
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      closeMenu();
      return true;
    });
    return () => sub.remove();
  }, [shown]);
  if (!shown) return null;
  return shown.of ? <Sheet key={shown.at} items={shown.items} of={shown.of} /> : <Popup key={shown.at} shown={shown} />;
}

/** A row's glyph: the core's, or the arrow of a row that leads somewhere. */
function RowGlyph({ it, size, color }: { it: Row; size: number; color: string }) {
  const t = useTheme();
  const glyph = glyphOf(it.glyph) ?? (typeOf(it) === 'Share' ? I.LINK : null);
  if (glyph) return <Icon glyph={glyph} size={size} color={color} />;
  return it.choice ? null : <Text style={[t.font('semibold', size + 1), { color }]}>↗</Text>;
}

function Popup({ shown }: { shown: Open }) {
  const t = useTheme();
  const { width, height } = useWindowDimensions();
  const [size, setSize] = useState({ w: 260, h: 0 });
  const [fade] = useState(() => new Animated.Value(0));
  const insets = useInsets();

  useEffect(() => {
    Animated.timing(fade, { toValue: 1, duration: t.dur(0.12), useNativeDriver: true }).start();
  }, [fade, t]);

  const look = t.tokens.preset.app?.menu_look ?? {};
  const w = Math.min(look.min_px ?? 260, width - 16);
  const rowH = Math.max(look.row_px ?? 36, 26);
  const inset = t.tokens.radius.menuInset ?? 6;
  // Where it was asked for, kept on the screen and off the system bars.
  const left = Math.max(8, Math.min(shown.x, width - w - 8));
  const floor = height - insets.bottom - 8;
  const top = size.h && shown.y + size.h > floor ? Math.max(insets.top + 8, floor - size.h) : shown.y;
  return (
    <View style={{ position: 'absolute', inset: 0 }}>
      <Pressable style={{ position: 'absolute', inset: 0 }} onPress={closeMenu} />
      <Animated.View
        onLayout={(e) => setSize({ w: e.nativeEvent.layout.width, h: e.nativeEvent.layout.height })}
        style={{
          position: 'absolute',
          left,
          top,
          width: w,
          padding: inset,
          borderRadius: t.tokens.radius.menu,
          backgroundColor: t.color.menuSolid,
          opacity: fade,
          elevation: 12,
          shadowColor: '#000',
          shadowOpacity: t.color.popupShadow,
          shadowRadius: 24,
          shadowOffset: { width: 0, height: 8 },
        }}
      >
        {shown.items.map((it, i) =>
          it.divider ? (
            <View key={i} style={{ height: 11, justifyContent: 'center' }}>
              <View style={{ height: 1, marginHorizontal: 8, backgroundColor: t.glassPanel(0.08) }} />
            </View>
          ) : (
            <Pressable
              key={i}
              accessibilityRole="menuitem"
              accessibilityLabel={it.label}
              onPress={() => {
                closeMenu();
                act(it.act);
              }}
              style={({ pressed }) => ({ height: rowH, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: pressed ? t.glass(0.12) : 'transparent', justifyContent: 'center' })}
            >
              <View style={{ position: 'absolute', left: 19 - 9, width: 18, alignItems: 'center' }}>
                <RowGlyph it={it} size={16} color={t.color.textDim} />
              </View>
              <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text, marginLeft: 40, marginRight: 10 }]}>
                {it.label}
              </Text>
            </Pressable>
          ),
        )}
      </Animated.View>
    </View>
  );
}

/** The three big buttons, in YouTube Music's order: play it next, keep it (a song) or
 * shuffle it (a list), send it. */
const TILES: ((it: Row) => boolean)[] = [
  (it) => typeOf(it) === 'PlayNext' || typeOf(it) === 'QueueNext' || (typeOf(it) === 'QueueCollection' && (it.act as { next?: boolean }).next === true),
  (it) => typeOf(it) === 'AddToPlaylist' || (typeOf(it) === 'PlayCollection' && (it.act as { shuffle?: boolean }).shuffle === true),
  (it) => typeOf(it) === 'Share',
];

const ROW_H = 52;
const PAD = 20;

function Sheet({ items, of }: { items: MenuItem[]; of: MenuOf }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  const insets = useInsets();
  const ratings = useRatings();
  // 0 down, 1 up; `drag` is the finger pulling it down.
  const [up] = useState(() => new Animated.Value(0));
  const [drag] = useState(() => new Animated.Value(0));

  useEffect(() => {
    Animated.timing(up, { toValue: 1, duration: t.dur(0.24), easing: Easing.out(Easing.cubic), useNativeDriver: true }).start();
  }, [up, t]);
  const leave = (then?: () => void) =>
    Animated.timing(up, { toValue: 0, duration: t.dur(0.16), easing: Easing.in(Easing.quad), useNativeDriver: true }).start(() => {
      closeMenu();
      then?.();
    });

  const pull = useMemo(
    () =>
      PanResponder.create({
        onMoveShouldSetPanResponder: (_e, g) => g.dy > 6 && Math.abs(g.dy) > Math.abs(g.dx),
        onPanResponderMove: (_e, g) => drag.setValue(Math.max(0, g.dy)),
        onPanResponderRelease: (_e, g) => {
          if (g.dy > 90 || g.vy > 0.6) leave();
          else Animated.timing(drag, { toValue: 0, duration: 140, useNativeDriver: true }).start();
        },
        onPanResponderTerminate: () => drag.setValue(0),
      }),
    // `leave` only reads what never changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [drag],
  );

  const rows = items.filter((it): it is Row => !it.divider);
  // The like is the heart at the top, for a song.
  const like = 'track' in of ? rows.find((it) => typeOf(it) === 'Like') : undefined;
  const [liked, setLiked] = useState(() => (like ? (like.act as { like: boolean }).like === false : false));
  const tiles = TILES.map((is) => rows.find(is)).filter((it): it is Row => !!it);
  const big = tiles.length >= 2 ? tiles : [];
  const list = rows.filter((it) => it !== like && !big.includes(it));

  const head: { title: string; sub: string; thumbs: Thumb[]; round: boolean } =
    'track' in of
      ? { title: of.track.title, sub: of.track.artists.map((a) => a.name).filter(Boolean).join(', '), thumbs: of.track.thumbs, round: false }
      : { title: of.card.title, sub: of.card.subtitle, thumbs: of.card.thumbs, round: of.card.round };

  const run = (it: Row) => leave(() => act(it.act));
  const maxH = height - insets.top - 48;
  return (
    <View style={{ position: 'absolute', inset: 0, justifyContent: 'flex-end' }}>
      <Animated.View style={{ position: 'absolute', inset: 0, backgroundColor: 'rgba(0,0,0,0.55)', opacity: up }}>
        <Pressable accessibilityLabel={tr('ui-close')} style={{ flex: 1 }} onPress={() => leave()} />
      </Animated.View>
      <Animated.View
        style={{
          maxHeight: maxH,
          borderTopLeftRadius: 18,
          borderTopRightRadius: 18,
          backgroundColor: t.color.menuSolid,
          paddingBottom: insets.bottom + 8,
          elevation: 16,
          transform: [{ translateY: Animated.add(up.interpolate({ inputRange: [0, 1], outputRange: [maxH, 0] }), drag) }],
        }}
      >
        <View {...pull.panHandlers}>
          <View style={{ height: 18, alignItems: 'center', justifyContent: 'center' }}>
            <View style={{ width: 36, height: 4, borderRadius: 2, backgroundColor: t.glass(0.28) }} />
          </View>
          <View style={{ flexDirection: 'row', alignItems: 'center', paddingLeft: PAD, paddingRight: PAD - 10, paddingBottom: 12 }}>
            <Cover thumbs={head.thumbs} side={48} radius={head.round ? 24 : 4} />
            <View style={{ flex: 1, marginLeft: 14, marginRight: 6 }}>
              <Text numberOfLines={1} style={[t.font('semibold', 16), { color: t.color.text }]}>
                {head.title}
              </Text>
              {head.sub ? (
                <Text numberOfLines={1} style={[t.font('regular', 13.5), { color: t.color.textDim, marginTop: 2 }]}>
                  {head.sub}
                </Text>
              ) : null}
            </View>
            {like ? (
              <Heart
                liked={liked}
                confirm={!!ratings?.confirm}
                holdMs={ratings?.holdMs ?? 600}
                size={22}
                hit={44}
                color="#ff3048"
                fill="#ff3048"
                label={tr(liked ? 'ui-unlike' : 'ui-like')}
                onRate={(on) => {
                  setLiked(on);
                  act({ ...like.act, like: on });
                }}
              />
            ) : null}
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={tr('ui-close')}
              onPress={() => leave()}
              hitSlop={4}
              style={({ pressed }) => ({ width: 44, height: 44, borderRadius: 22, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}
            >
              <Icon glyph={I.X} size={22} color={t.color.text} />
            </Pressable>
          </View>
          <View style={{ height: 1, backgroundColor: t.glass(0.1) }} />
        </View>
        <ScrollView bounces={false} overScrollMode="never" contentContainerStyle={{ paddingTop: 16, paddingBottom: 4 }}>
          {big.length ? (
            <View style={{ flexDirection: 'row', paddingHorizontal: PAD - 6, marginBottom: 10 }}>
              {big.map((it, i) => (
                <Pressable key={i} accessibilityRole="menuitem" accessibilityLabel={it.label} onPress={() => run(it)} style={{ flex: 1, marginHorizontal: 6, alignItems: 'center' }}>
                  {({ pressed }) => (
                    <>
                      <View style={{ alignSelf: 'stretch', height: 60, borderRadius: 10, alignItems: 'center', justifyContent: 'center', backgroundColor: t.glass(pressed ? 0.2 : 0.1) }}>
                        <RowGlyph it={it} size={24} color={t.color.text} />
                      </View>
                      <Text numberOfLines={2} style={[t.font('regular', 13), { color: t.color.text, textAlign: 'center', marginTop: 8, lineHeight: 17 }]}>
                        {it.label}
                      </Text>
                    </>
                  )}
                </Pressable>
              ))}
            </View>
          ) : null}
          {list.map((it, i) => (
            <Pressable
              key={i}
              accessibilityRole="menuitem"
              accessibilityLabel={it.label}
              onPress={() => run(it)}
              style={({ pressed }) => ({ height: ROW_H, flexDirection: 'row', alignItems: 'center', paddingHorizontal: PAD, backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}
            >
              <View style={{ width: 26, alignItems: 'center' }}>
                <RowGlyph it={it} size={22} color={t.color.text} />
              </View>
              <Text numberOfLines={1} style={[t.font('regular', 15.5), { color: t.color.text, marginLeft: 18, flex: 1 }]}>
                {it.label}
              </Text>
            </Pressable>
          ))}
        </ScrollView>
      </Animated.View>
    </View>
  );
}
