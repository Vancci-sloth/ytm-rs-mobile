// Shelves (`widgets::shelf_header`, `h_scroll`, `pages::cards_shelf`, `song_grid`): a
// title with its strapline, and cards or columns of songs scrolling sideways a page of
// whole items at a time. A finger swipes where the desktop has arrows; reaching the last
// page is the right arrow reaching the end (Quick picks, an artist's releases load more).
import { startTransition, useEffect, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { Image, Pressable, ScrollView, Text, View, useWindowDimensions } from 'react-native';
import { act, tr, type Card as CardData, type MenuItem, type Track } from '../core';
import YtmCore from '../modules/ytm-core';
import { useTheme } from '../theme';
import { M, MIcon } from './icon';
import { Arrive, ArriveGroup, Later } from './arrive';
import { Card } from './Card';
import { openItems } from './Menu';
import { SongRow } from './SongRow';

/** The page's side margin on a phone. */
export const GUTTER = 16;
const CARD_GAP = 16;
/** About how tall a shelf's heading is, a card's text under its picture, a song's row and
 * the gap under a shelf: the room a shelf keeps till it's drawn. */
const SHELF_HEAD = 48;
const CARD_TEXT = 46;
const ROW = 72;
const SHELF_GAP = 24;

/** A card's width on a phone, as YouTube Music's: two whole cards and the edge of a third
 * (184 points on a 432-point screen). */
export function useCardWidth(): number {
  const { width } = useWindowDimensions();
  return Math.round((width - 4 * GUTTER) / 2);
}

/** The width the page's content has. */
export function useRoom(): number {
  return useWindowDimensions().width - 2 * GUTTER;
}

/** A Home section's ⋮ (`widgets::shelf_header_menu`): what the core lists for it (Hide
 * this section), named for the section. */
export type ShelfMenu = { label: string; items: MenuItem[] };

/** A shelf's heading; `action`: an outlined button at its end (Play all); `menu`: its ⋮,
 * at the very end, its rows a sheet under the shelf's name. */
export function ShelfHeader({ title, strapline, strapThumb, action, more, menu }: { title: string; strapline?: string | null; strapThumb?: string | null; action?: { label: string; onPress(): void }; more?: { label: string; onPress(): void }; menu?: ShelfMenu | null }) {
  const t = useTheme();
  const app = t.tokens.preset.app ?? {};
  const px = app.heading_px ?? 24;
  return (
    <View style={{ paddingTop: 16, paddingBottom: 8, flexDirection: 'row', alignItems: 'center' }}>
      {strapThumb ? <StrapThumb url={strapThumb} /> : null}
      <View style={{ flex: 1 }}>
        {strapline ? (
          <Text numberOfLines={1} style={[t.font('semibold', 12), { color: t.color.textDim, opacity: app.strap_alpha ?? 1 }]}>
            {strapline.toUpperCase()}
          </Text>
        ) : null}
        <Text numberOfLines={2} style={[t.font(app.heading_weight ?? 'bold', px), { color: t.color.text, letterSpacing: (app.heading_tracking_em ?? 0) * px }]}>
          {title}
        </Text>
      </View>
      {action ? (
        <Pressable accessibilityRole="button" accessibilityLabel={action.label} onPress={action.onPress} hitSlop={10}>
          {({ pressed }) => (
            <View style={{ height: 24, borderRadius: 12, paddingHorizontal: 9, marginLeft: 12, justifyContent: 'center', borderWidth: 1, borderColor: t.glass(0.3), backgroundColor: pressed ? t.glass(0.12) : 'transparent' }}>
              <Text numberOfLines={1} style={[t.font('medium', 12), { color: t.color.text, lineHeight: 16 }]}>
                {action.label}
              </Text>
            </View>
          )}
        </Pressable>
      ) : null}
      {/* The whole of it, on a page of its own: an arrow past the gutter's edge. */}
      {more ? (
        <Pressable accessibilityRole="button" accessibilityLabel={more.label} onPress={more.onPress} hitSlop={10} style={({ pressed }) => ({ marginLeft: 12, marginRight: menu ? 0 : -6, opacity: pressed ? 0.6 : 1 })}>
          <MIcon glyph={M.RIGHT} size={24} />
        </Pressable>
      ) : null}
      {menu ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={menu.label}
          onPress={(e) => openItems(menu.items, e.nativeEvent.pageX, e.nativeEvent.pageY, { title, sub: '' })}
          hitSlop={8}
          style={({ pressed }) => ({ width: 32, height: 32, marginLeft: 4, marginRight: -8, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
        >
          <MIcon glyph={M.MORE_VERT} size={24} filled />
        </Pressable>
      ) : null}
    </View>
  );
}

function StrapThumb({ url }: { url: string }) {
  const t = useTheme();
  return (
    <View style={{ width: 40, height: 40, borderRadius: 20, overflow: 'hidden', backgroundColor: t.glass(0.1), marginRight: 4 + 8 }}>
      <Image source={{ uri: url }} style={{ width: 40, height: 40 }} />
    </View>
  );
}

/** How long after a shelf shows the items past its first screenful wait to be built. */
const BUILD_AFTER = 1200;
/** How far past the screen's edges a shelf's items are drawn, in screens. */
const AHEAD_X = 0.5;

/** Items `itemW` wide, `gap` apart, scrolling sideways from edge to edge of the screen,
 * the next one's edge showing. `snap`: a swipe goes one item on or back, as YouTube
 * Music's columns of songs do, and rides there slowing down (`snapScroll`); without it
 * the shelf coasts as any list. `onEnd` when the end is reached. Only what shows at first
 * is built with the page; the rest once it has settled, so the first swipe builds nothing.
 * Only the items on screen and `AHEAD_X` past its edges are drawn (`useFar` has why): the
 * view itself is that much wider than the screen, each side. */
export function HScroll({ count, itemW, gap, onEnd, item, snap, reveal }: { count: number; itemW: number; gap: number; onEnd?(): void; item(i: number): ReactNode; snap?: boolean; reveal?: number | null }) {
  const { width } = useWindowDimensions();
  const step = itemW + gap;
  const content = count * step - gap + 2 * GUTTER;
  const ahead = Math.round(width * AHEAD_X);
  const max = Math.max(0, content - width);
  const ended = useRef(false);
  const view = useRef<ComponentRef<typeof ScrollView>>(null);
  const [whole, setWhole] = useState(false);
  useEffect(() => {
    let idle: ReturnType<typeof requestIdleCallback> | undefined;
    const wait = setTimeout(() => {
      // The rest of the shelf, built in the gaps between what the listener does.
      idle = requestIdleCallback(() => startTransition(() => setWhole(true)), { timeout: 1000 });
    }, BUILD_AFTER);
    return () => {
      clearTimeout(wait);
      if (idle != null) cancelIdleCallback(idle);
    };
  }, []);
  useEffect(() => {
    if (!snap) return;
    const node = view.current?.getScrollableNode();
    if (typeof node === 'number') YtmCore.snapScroll(node, step, count).catch(() => {});
  }, [snap, step, count]);
  // Items asked into view (More releases): the shelf glides to the first of them, or as far
  // as it goes, the rest built first; once for each, so more coming in later doesn't.
  const revealed = useRef<number | null>(null);
  useEffect(() => {
    if (reveal == null || reveal === revealed.current) return;
    const id = requestAnimationFrame(() => {
      revealed.current = reveal;
      setWhole(true);
      view.current?.scrollTo({ x: Math.min(reveal * step, max), animated: true });
    });
    return () => cancelAnimationFrame(id);
  }, [reveal, step, max]);
  const built = whole ? count : Math.min(count, Math.ceil(width / step) + 1);
  const items: ReactNode[] = [];
  for (let i = 0; i < built; i++) items.push(item(i));
  return (
    <ScrollView
      ref={view}
      horizontal
      showsHorizontalScrollIndicator={false}
      overScrollMode="never"
      removeClippedSubviews
      onScrollBeginDrag={() => setWhole(true)}
      onMomentumScrollEnd={(e) => {
        const at = e.nativeEvent.contentOffset.x >= max - 1;
        if (at && !ended.current) onEnd?.();
        ended.current = at;
      }}
      style={{ marginHorizontal: -GUTTER - ahead, flexGrow: 0 }}
      contentContainerStyle={{ flexDirection: 'row', width: Math.max(content, 0) + 2 * ahead, paddingHorizontal: GUTTER + ahead }}
    >
      {items}
    </ScrollView>
  );
}

/** What a shelf's heading can end in: a button (Play all) or an arrow to a page of its own. */
export type HeadingEnd = { label: string; onPress(): void };

/** Cards scrolling sideways under a shelf's title (`cards_shelf`). `reveal`: a card to
 * glide to (the first of those just brought in). */
export function CardsShelf({ title, strapline, strapThumb, cards, onEnd, action, more, menu, reveal }: { title: string; strapline?: string | null; strapThumb?: string | null; cards: CardData[]; onEnd?(): void; action?: HeadingEnd; more?: HeadingEnd; menu?: ShelfMenu | null; reveal?: number | null }) {
  const w = useCardWidth();
  if (!cards.length) return null;
  return (
    <Later height={SHELF_HEAD + w + CARD_TEXT + SHELF_GAP}>
      <ArriveGroup style={{ marginBottom: SHELF_GAP }}>
        <Arrive seq={0} rise={10}>
          <ShelfHeader title={title} strapline={strapline} strapThumb={strapThumb} action={action} more={more} menu={menu} />
        </Arrive>
        <HScroll
          count={cards.length}
          itemW={w}
          gap={CARD_GAP}
          onEnd={onEnd}
          reveal={reveal}
          item={(i) => (
            <Arrive key={i} seq={1 + i} rise={16} style={{ marginRight: i + 1 < cards.length ? CARD_GAP : 0 }}>
              <Card card={cards[i]} width={w} />
            </Arrive>
          )}
        />
      </ArriveGroup>
    </Later>
  );
}

/** A song tapped starts its radio. */
const openSong = (_: number, track: Track) => act({ type: 'Open', target: { Song: track } });

/** Songs in columns of `rows` (Quick picks, Top songs: `song_grid`), a column a page with
 * the next one's covers at the edge; a row starts its radio, Play all the lot in order. */
export function SongGrid({ title, strapline, tracks, rows, onEnd, onPlayAll, onPick, more, menu }: { title: string; strapline?: string | null; tracks: Track[]; rows: number; onEnd?(): void; onPlayAll?(): void; onPick?(i: number): void; more?: { label: string; onPress(): void }; menu?: ShelfMenu | null }) {
  const avail = useRoom();
  if (!tracks.length) return null;
  const colW = avail - 16;
  const columns: Track[][] = [];
  for (let i = 0; i < tracks.length; i += rows) columns.push(tracks.slice(i, i + rows));
  return (
    <Later height={SHELF_HEAD + Math.min(rows, tracks.length) * ROW + SHELF_GAP}>
      <ArriveGroup style={{ marginBottom: SHELF_GAP }}>
        <Arrive seq={0} rise={10}>
          <ShelfHeader title={title} strapline={strapline} action={{ label: tr('ui-play-all'), onPress: onPlayAll ?? (() => act({ type: 'Play', tracks, index: 0 })) }} more={more} menu={menu} />
        </Arrive>
        <HScroll
          snap
          count={columns.length}
          itemW={colW}
          gap={16}
          onEnd={onEnd}
          item={(c) => (
            <View key={c} style={{ width: colW, marginRight: c + 1 < columns.length ? 16 : 0 }}>
              {columns[c].map((track, r) => (
                <Arrive key={track.id} seq={1 + c * rows + r} rise={10}>
                  <SongRow big track={track} at={c * rows + r} onPress={onPick ?? openSong} />
                </Arrive>
              ))}
            </View>
          )}
        />
      </ArriveGroup>
    </Later>
  );
}
