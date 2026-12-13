// The song and card menus (`widgets::song_menu`, `card_menu_contents`), as the core lists
// them: a long press is the desktop's right click, ⋮ its button. A song's or a card's
// comes up from the bottom as a sheet, the way YouTube Music's does: whose it is at the
// top with its heart, what's reached for most as three big buttons, the rest as rows.
// Rows made here (a page's ⋮, a sort's choices) pop up where they were asked for.
// Each row does its act and closes the menu; a tap outside or Back closes it.
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { Animated, BackHandler, Easing, PanResponder, Pressable, ScrollView, Text, View, useWindowDimensions } from 'react-native';
import { act, menuOf, player, tr, useInsets, useRatings, type MenuItem, type MenuOf } from '../core';
import { useTheme } from '../theme';
import { fmtTime } from './time';
import { glyphOf, I, Icon, M, MIcon, symbolFor } from './icon';
import { openTempo, TempoLayer } from './Tempo';

/** Whose menu it is, at the top of its sheet. */
type Head = { title: string; sub: string };
/** `onAct`: where its rows' acts go, when not to the pages (the transfer's own menus). */
type OnAct = (a: object) => void;
type Open = { items: MenuItem[]; of?: MenuOf; head?: Head; x: number; y: number; at: number; onAct?: OnAct };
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

/** Pop up rows made here (a sort's choices) at the point pressed; with a `head` (a page's
 * ⋮) they come up as a sheet under it. */
export function openItems(items: MenuItem[], x: number, y: number, head?: Head, onAct?: OnAct) {
  set({ items, head, x, y, at: Date.now(), onAct });
}

export const closeMenu = () => set(null);

const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

const typeOf = (it: Row) => (it.act as { type?: string }).type;

/** A row's act, done; or the rows it leads to (a page's ⋮ › Export), as a sheet of their
 * own, phones having no submenus. */
const press = (it: Row, onAct?: OnAct) => {
  const a = it.act as { type?: string; items?: MenuItem[]; head?: Head; cmd?: object };
  if (onAct) onAct(it.act);
  else if (a.type === 'Items' && a.items) openItems(a.items, 0, 0, a.head);
  // Now playing's: a player command (the sleep timer, an A-B loop), Speed and effects.
  else if (a.type === 'Player' && a.cmd) player(a.cmd);
  else if (a.type === 'Tempo') openTempo();
  else act(it.act);
};

/** A row that throws something away (a song's Delete from downloads folder) is red, so
 * it's told apart at a glance; lighter on a dark theme, deeper on a light one. */
const tint = (it: Row, t: ReturnType<typeof useTheme>, plain: string) => (typeOf(it) === 'DeleteDownload' ? (t.light ? 'rgb(204,32,44)' : 'rgb(255,92,92)') : plain);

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
  return (
    <>
      {/* Speed and effects, from Now playing's menu, comes up in the menu's place. */}
      <TempoLayer />
      {!shown ? null : shown.of || shown.head ? <Sheet key={shown.at} items={shown.items} of={shown.of} head={shown.head} onAct={shown.onAct} /> : <Popup key={shown.at} shown={shown} />}
    </>
  );
}

/** A row's glyph: the core's, or the arrow of a row that leads somewhere. */
function RowGlyph({ it, size, color }: { it: Row; size: number; color: string }) {
  const t = useTheme();
  const glyph = glyphOf(it.glyph) ?? (typeOf(it) === 'Share' ? I.LINK : null);
  const symbol = t.tokens.preset.app?.icon_set === 'material' ? (symbolOf(it) ?? symbolFor(glyph)) : null;
  if (symbol) return <MIcon glyph={symbol} size={size} color={color} />;
  // The first set's glyphs are drawn smaller than the second's.
  if (glyph) return <Icon glyph={glyph} size={size > 20 ? size - 2 : size} color={color} />;
  return it.choice ? null : <Text style={[t.font('semibold', size + 1), { color }]}>↗</Text>;
}

/** YouTube Music's icon for what a row does, where the core's glyph says something else. */
function symbolOf(it: Row): string | null {
  const a = it.act as { type?: string; next?: boolean; target?: Record<string, unknown> | null };
  switch (a.type) {
    case 'PlayNext':
    case 'QueueNext':
      return M.PLAYLIST_PLAY;
    case 'QueueCollection':
      return a.next ? M.PLAYLIST_PLAY : M.QUEUE_MUSIC;
    case 'Enqueue':
      return M.QUEUE_MUSIC;
    case 'SaveToLibrary':
      return M.BOOKMARK;
    case 'Share':
      return M.SHARE;
    case 'SongInfo':
      return M.CREDITS;
    case 'EditPlaylist':
      return M.EDIT;
    case 'Tempo':
      return M.SPEED;
    case 'Items': {
      // The sleep timer's row.
      const first = (it.act as { items?: MenuItem[] }).items?.[0];
      return first && !first.divider && (first.act as { cmd?: { type?: string } }).cmd?.type === 'Sleep' ? M.SLEEP : null;
    }
    case 'Collaborate':
      return M.PERSON_ADD;
    case 'Open':
      return a.target && 'Artist' in a.target ? M.ARTIST : a.target && 'Album' in a.target ? M.ALBUM : M.OPEN_IN_NEW;
    default:
      return null;
  }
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
                press(it, shown.onAct);
              }}
              style={({ pressed }) => ({ height: rowH, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: pressed ? t.glass(0.12) : 'transparent', justifyContent: 'center' })}
            >
              <View style={{ position: 'absolute', left: 19 - 9, width: 18, alignItems: 'center' }}>
                <RowGlyph it={it} size={16} color={tint(it, t, t.color.textDim)} />
              </View>
              <Text numberOfLines={1} style={[t.font('regular', 14), { color: tint(it, t, t.color.text), marginLeft: 40, marginRight: 10 }]}>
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

const ROW_H = 48;
/** The sheet stands this far in from the screen's sides and its foot, and its content
 * this far in from its own. */
const EDGE = 8;
const PAD = 16;

function Sheet({ items, of, head: given, onAct }: { items: MenuItem[]; of?: MenuOf; head?: Head; onAct?: OnAct }) {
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
  // The like is the thumb at the top, for a song.
  const like = of && 'track' in of ? rows.find((it) => typeOf(it) === 'Like') : undefined;
  const [liked, setLiked] = useState(() => (like ? (like.act as { like: boolean }).like === false : false));
  const tiles = TILES.map((is) => rows.find(is)).filter((it): it is Row => !!it);
  const big = of && tiles.length >= 2 ? tiles : [];
  const list = rows.filter((it) => it !== like && !big.includes(it));

  const head: Head =
    given ??
    (of && 'track' in of
      ? { title: of.track.title, sub: [of.track.artists.map((a) => a.name).filter(Boolean).join(', '), of.track.duration ? fmtTime(of.track.duration) : ''].filter(Boolean).join(' • ') }
      : of
        ? { title: of.card.title, sub: of.card.subtitle }
        : { title: '', sub: '' });
  // Safe likes: a like is taken away by holding the thumb.
  const guarded = liked && !!ratings?.confirm;
  const rate = (on: boolean) => {
    if (!like) return;
    setLiked(on);
    act({ ...like.act, like: on });
  };

  const run = (it: Row) => leave(() => press(it, onAct));
  const maxH = height - insets.top - 48 - insets.bottom - EDGE;
  return (
    <View style={{ position: 'absolute', inset: 0, justifyContent: 'flex-end' }}>
      <Animated.View style={{ position: 'absolute', inset: 0, backgroundColor: 'rgba(0,0,0,0.6)', opacity: up }}>
        <Pressable accessibilityLabel={tr('ui-close')} style={{ flex: 1 }} onPress={() => leave()} />
      </Animated.View>
      <Animated.View
        style={{
          maxHeight: maxH,
          marginHorizontal: EDGE,
          marginBottom: insets.bottom + EDGE,
          borderRadius: 12,
          overflow: 'hidden',
          backgroundColor: t.color.menuSolid,
          elevation: 16,
          transform: [{ translateY: Animated.add(up.interpolate({ inputRange: [0, 1], outputRange: [height, 0] }), drag) }],
        }}
      >
        <View {...pull.panHandlers}>
          <View style={{ height: 64, flexDirection: 'row', alignItems: 'center', paddingLeft: PAD, paddingRight: 6 }}>
            <View style={{ flex: 1, marginRight: 8 }}>
              <Text numberOfLines={1} style={[t.font('bold', 18), { color: t.color.text }]}>
                {head.title}
              </Text>
              {head.sub ? (
                <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim }]}>
                  {head.sub}
                </Text>
              ) : null}
            </View>
            {like ? (
              <Pressable
                accessibilityRole="button"
                accessibilityLabel={tr(liked ? 'ui-unlike' : 'ui-like')}
                accessibilityState={{ selected: liked }}
                onPress={() => !guarded && rate(!liked)}
                onLongPress={() => guarded && rate(false)}
                delayLongPress={ratings?.holdMs ?? 600}
                style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
              >
                <MIcon glyph={M.THUMB_UP} size={24} filled={liked} />
              </Pressable>
            ) : null}
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={tr('ui-close')}
              onPress={() => leave()}
              style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
            >
              <MIcon glyph={M.CLOSE} size={24} />
            </Pressable>
          </View>
          <View style={{ height: 1, backgroundColor: t.glass(0.2) }} />
        </View>
        <ScrollView bounces={false} overScrollMode="never" contentContainerStyle={{ paddingTop: big.length ? 16 : 0 }}>
          {big.length ? (
            <View style={{ flexDirection: 'row', paddingHorizontal: PAD - 8, marginBottom: 16 }}>
              {big.map((it, i) => (
                <Pressable key={i} accessibilityRole="menuitem" accessibilityLabel={it.label} onPress={() => run(it)} style={{ flex: 1, marginHorizontal: 8, alignItems: 'center' }}>
                  {({ pressed }) => (
                    <>
                      <View style={{ alignSelf: 'stretch', height: 64, borderRadius: 8, alignItems: 'center', justifyContent: 'center', backgroundColor: t.glass(pressed ? 0.2 : 0.1) }}>
                        <RowGlyph it={it} size={24} color={t.color.text} />
                      </View>
                      <Text numberOfLines={2} style={[t.font('regular', 14), { color: t.color.text, textAlign: 'center', marginTop: 8, lineHeight: 17 }]}>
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
              <View style={{ width: 24, alignItems: 'center' }}>
                <RowGlyph it={it} size={24} color={tint(it, t, t.color.text)} />
              </View>
              <Text numberOfLines={1} style={[t.font('regular', 16), { color: tint(it, t, t.color.text), marginLeft: 24, flex: 1 }]}>
                {it.label}
              </Text>
              {/* What it's set to (the sleep timer's minutes left, the speed). */}
              {it.value ? (
                <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, marginLeft: 12, maxWidth: '55%' }]}>
                  {it.value}
                </Text>
              ) : null}
            </Pressable>
          ))}
        </ScrollView>
      </Animated.View>
    </View>
  );
}
