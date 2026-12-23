// Home's shelves that aren't a row of cards, laid out as YouTube Music's app has them
// (`model::ShelfLook`): Speed dial's squares with their names on them, a playlist's panel
// with its first songs, and Daily discover's wide pictures. What each holds is the core's.
import { memo, useCallback, useState } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, View, type GestureResponderEvent } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, go, tr, type Card as CardData, type Track } from '../core';
import { useTheme } from '../theme';
import { Arrive, ArriveGroup, Later } from './arrive';
import { Card, playTarget, useActive } from './Card';
import { TOUCH_DELAY } from './controls';
import { Cover } from './Cover';
import { M, MIcon } from './icon';
import { openMenu } from './Menu';
import { HScroll, ShelfHeader, useCardWidth, useRoom, type ShelfMenu } from './Shelf';
import { SongRow } from './SongRow';

/** About how tall a shelf's heading is and the gap under a shelf (`Shelf.tsx`). */
const SHELF_HEAD = 48;
const SHELF_GAP = 24;

const open = (card: CardData) => act({ type: 'Open', target: card.target });
const menuOf = (card: CardData) => (e: GestureResponderEvent) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY);
/** A song plays where it is; the rest open a page, and say so with an arrow. */
const opensPage = (card: CardData) => !('Song' in card.target);

/** Speed dial's squares to a page: three rows of three. */
const DIAL_SIDE = 3;
/** The gap between two squares, and how tall the shade under a square's name is. */
const DIAL_GAP = 4;
const DIAL_SHADE = 28;

const DialTile = memo(function DialTile({ card, side }: { card: CardData; side: number }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={card.title} onPress={() => open(card)} onLongPress={menuOf(card)} delayLongPress={400} unstable_pressDelay={TOUCH_DELAY}>
      {({ pressed }) => (
        <View style={{ width: side, height: side, borderRadius: 8, overflow: 'hidden', opacity: pressed ? 0.8 : 1 }}>
          <Cover thumbs={card.thumbs} side={side} radius={0} />
          <LinearGradient colors={['rgba(0,0,0,0)', 'rgba(0,0,0,0.8)']} style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: DIAL_SHADE }} />
          <View style={{ position: 'absolute', left: 8, right: 4, bottom: 4, flexDirection: 'row', alignItems: 'center' }}>
            <Text numberOfLines={1} style={[t.font('bold', 12), { color: '#ffffff', lineHeight: 16, flex: 1 }]}>
              {card.title}
            </Text>
            {opensPage(card) ? <MIcon glyph={M.RIGHT} size={16} color="#ffffff" /> : null}
          </View>
        </View>
      )}
    </Pressable>
  );
});

/** Speed dial's heading (`pages::speed_dial_shelf`): History at its end, where all that was
 * played is, and the section's ⋮. */
function DialHeader({ title, history, menu }: { title: string; history?: string | null; menu?: ShelfMenu | null }) {
  return <ShelfHeader title={title} action={history ? { label: history, onPress: () => go({ kind: 'Library', id: 'History' }) } : undefined} menu={menu} />;
}

/** Speed dial: what the account plays most, nine squares to a page with dots under them
 * saying which page shows. A song plays, a playlist opens. */
export function DialShelf({ title, cards, history, menu }: { title: string; cards: CardData[]; history?: string | null; menu?: ShelfMenu | null }) {
  const t = useTheme();
  const room = useRoom();
  const [page, setPage] = useState(0);
  if (!cards.length) return null;
  const cell = room / DIAL_SIDE;
  const per = DIAL_SIDE * DIAL_SIDE;
  const pages: CardData[][] = [];
  for (let i = 0; i < cards.length; i += per) pages.push(cards.slice(i, i + per));
  const rows = Math.min(DIAL_SIDE, Math.ceil(cards.length / DIAL_SIDE));
  const height = rows * cell;
  return (
    <Later height={SHELF_HEAD + height + 8 + SHELF_GAP}>
      <ArriveGroup style={{ marginBottom: SHELF_GAP }}>
        <Arrive seq={0} rise={10}>
          <DialHeader title={title} history={history} menu={menu} />
        </Arrive>
        <Arrive seq={1} rise={16}>
          <ScrollView
            horizontal
            pagingEnabled
            showsHorizontalScrollIndicator={false}
            overScrollMode="never"
            onMomentumScrollEnd={(e) => setPage(Math.round(e.nativeEvent.contentOffset.x / room))}
            style={{ width: room, flexGrow: 0 }}
          >
            {pages.map((list, n) => (
              <View key={n} style={{ width: room, height }}>
                {Array.from({ length: Math.ceil(list.length / DIAL_SIDE) }, (_, r) => (
                  <View key={r} style={{ flexDirection: 'row', height: cell }}>
                    {list.slice(r * DIAL_SIDE, (r + 1) * DIAL_SIDE).map((card, c) => (
                      <View key={c} style={{ width: cell }}>
                        <DialTile card={card} side={cell - DIAL_GAP} />
                      </View>
                    ))}
                  </View>
                ))}
              </View>
            ))}
          </ScrollView>
          {pages.length > 1 ? (
            <View style={{ flexDirection: 'row', justifyContent: 'center', columnGap: 4 }}>
              {pages.map((_, n) => (
                <View key={n} style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: n === page ? t.color.text : t.glass(0.3) }} />
              ))}
            </View>
          ) : null}
        </Arrive>
      </ArriveGroup>
    </Later>
  );
}

/** Listen again's cards, smaller than a shelf's: three to a screen, the next one's edge
 * showing; and the gap between them, and between the two rows. */
const TWO_ROW_GAP = 12;
const TWO_ROW_TEXT = 4 + 40 + 38;

/** Listen again as the older Home sends it (a row of cards, `speed_dial` without the grid):
 * two rows of smaller cards scrolling sideways together, as the desktop lays it out
 * (`pages::two_row_shelf`), with History and the section's ⋮ on its heading. */
export function TwoRowShelf({ title, cards, history, menu, onEnd }: { title: string; cards: CardData[]; history?: string | null; menu?: ShelfMenu | null; onEnd?(): void }) {
  const w = Math.round(useCardWidth() * 0.75);
  if (!cards.length) return null;
  const columns = Math.ceil(cards.length / 2);
  const rows = Math.min(2, cards.length);
  return (
    <Later height={SHELF_HEAD + rows * (w + TWO_ROW_TEXT) + (rows - 1) * TWO_ROW_GAP + SHELF_GAP}>
      <ArriveGroup style={{ marginBottom: SHELF_GAP }}>
        <Arrive seq={0} rise={10}>
          <DialHeader title={title} history={history} menu={menu} />
        </Arrive>
        <HScroll
          count={columns}
          itemW={w}
          gap={TWO_ROW_GAP}
          onEnd={onEnd}
          item={(c) => (
            <Arrive key={c} seq={1 + c} rise={16} style={{ width: w, rowGap: TWO_ROW_GAP, marginRight: c + 1 < columns ? TWO_ROW_GAP : 0 }}>
              {cards.slice(2 * c, 2 * c + 2).map((card, r) => (
                <Card key={r} card={card} width={w} even />
              ))}
            </Arrive>
          )}
        />
      </ArriveGroup>
    </Later>
  );
}

/** How many of its songs a playlist's panel lists (`backend::PREVIEW`). */
const PANEL_SONGS = 3;
const PANEL_COVER = 136;
/** A panel: 16 around, its cover, 16, its name beside Play (48), then its songs' rows. */
const PANEL_H = 16 + PANEL_COVER + 16 + 48 + 8 + PANEL_SONGS * 64 + 8;

/** A playlist as a panel: its cover, its name and whose it is with Play beside them, and
 * its first songs, each playing the playlist from there. `songs`: none while they're
 * still on their way. */
const Panel = memo(function Panel({ card, songs, width }: { card: CardData; songs?: Track[]; width: number }) {
  const t = useTheme();
  const active = useActive(card.target);
  const id = 'Playlist' in card.target ? card.target.Playlist : null;
  const playFrom = useCallback((_: number, track: Track) => id && act({ type: 'PlayFrom', id, song: track.id }), [id]);
  return (
    <View style={{ width, height: PANEL_H, borderRadius: 16, backgroundColor: t.glass(0.13), paddingHorizontal: 16, paddingTop: 16 }}>
      <Pressable accessibilityRole="button" accessibilityLabel={card.title} onPress={() => open(card)} onLongPress={menuOf(card)} delayLongPress={400} unstable_pressDelay={TOUCH_DELAY}>
        <View style={{ alignItems: 'center' }}>
          <Cover thumbs={card.thumbs} side={PANEL_COVER} radius={t.tokens.radius.thumb} />
        </View>
        <View style={{ height: 48, marginTop: 16, flexDirection: 'row', alignItems: 'center' }}>
          <View style={{ flex: 1, marginRight: 12 }}>
            <Text numberOfLines={1} style={[t.font('bold', 24), { color: t.color.text, lineHeight: 28 }]}>
              {card.title}
            </Text>
            <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, lineHeight: 20 }]}>
              {card.subtitle}
            </Text>
          </View>
          <Pressable accessibilityRole="button" accessibilityLabel={active ? tr('ui-pause') : tr('ui-play')} onPress={() => playTarget(card.target)} hitSlop={4}>
            {({ pressed }) => (
              <View style={{ width: 48, height: 48, borderRadius: 24, backgroundColor: t.glass(pressed ? 0.18 : 0.1), alignItems: 'center', justifyContent: 'center' }}>
                <MIcon glyph={active ? M.PAUSE : M.PLAY} size={32} filled />
              </View>
            )}
          </Pressable>
        </View>
      </Pressable>
      <View style={{ marginTop: 8 }}>
        {songs
          ? songs.slice(0, PANEL_SONGS).map((track) => <SongRow key={track.id} preview track={track} onPress={playFrom} />)
          : Array.from({ length: PANEL_SONGS }, (_, i) => (
              <View key={i} style={{ height: 64, flexDirection: 'row', alignItems: 'center' }}>
                <View style={{ width: 48, height: 48, borderRadius: t.tokens.radius.thumb, backgroundColor: t.glass(0.07) }} />
                <View style={{ marginLeft: 16, rowGap: 8 }}>
                  <View style={{ width: 150, height: 10, borderRadius: 5, backgroundColor: t.glass(0.07) }} />
                  <View style={{ width: 100, height: 10, borderRadius: 5, backgroundColor: t.glass(0.07) }} />
                </View>
              </View>
            ))}
      </View>
    </View>
  );
});

/** Playlists as panels (From your library, From the community), a panel a swipe.
 * `songs`: each playlist's first songs, by its id. */
export function PanelsShelf({ title, cards, songs, more, menu }: { title: string; cards: CardData[]; songs: Record<string, Track[]>; more?: { label: string; onPress(): void }; menu?: ShelfMenu | null }) {
  const room = useRoom();
  if (!cards.length) return null;
  const w = room - 16;
  return (
    <Later height={SHELF_HEAD + PANEL_H + SHELF_GAP}>
      <ArriveGroup style={{ marginBottom: SHELF_GAP }}>
        <Arrive seq={0} rise={10}>
          <ShelfHeader title={title} more={more} menu={menu} />
        </Arrive>
        <HScroll
          snap
          count={cards.length}
          itemW={w}
          gap={16}
          item={(i) => (
            <Arrive key={i} seq={1 + i} rise={16} style={{ marginRight: i + 1 < cards.length ? 16 : 0 }}>
              <Panel card={cards[i]} songs={'Playlist' in cards[i].target ? songs[cards[i].target.Playlist] : undefined} width={w} />
            </Arrive>
          )}
        />
      </ArriveGroup>
    </Later>
  );
}

/** A picture nearly as wide as the page, its name and who's on it over its top. A song's
 * has Play in its corner; the rest open, and say so with an arrow after the name. */
const WideCard = memo(function WideCard({ card, side }: { card: CardData; side: number }) {
  const t = useTheme();
  const active = useActive(card.target);
  const song = !opensPage(card);
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={card.title} onPress={() => (song ? playTarget(card.target) : open(card))} onLongPress={menuOf(card)} delayLongPress={400} unstable_pressDelay={TOUCH_DELAY}>
      {({ pressed }) => (
        <View style={{ width: side, height: side, borderRadius: 16, overflow: 'hidden', opacity: pressed ? 0.85 : 1 }}>
          <Cover thumbs={card.thumbs} side={side} radius={0} />
          <LinearGradient colors={['rgba(40,40,40,0.97)', 'rgba(40,40,40,0.1)']} style={StyleSheet.absoluteFill} />
          <View style={{ position: 'absolute', left: 16, right: 16, top: 16 }}>
            <View style={{ flexDirection: 'row', alignItems: 'center' }}>
              <Text numberOfLines={1} style={[t.font('bold', 16), { color: '#ffffff', lineHeight: 20, flexShrink: 1 }]}>
                {card.title}
              </Text>
              {song ? null : <MIcon glyph={M.RIGHT} size={16} color="#ffffff" style={{ marginLeft: 4 }} />}
            </View>
            <Text numberOfLines={1} style={[t.font('regular', 14), { color: 'rgba(255,255,255,0.7)', lineHeight: 18 }]}>
              {card.subtitle}
            </Text>
          </View>
          {song ? (
            <View style={{ position: 'absolute', right: 16, bottom: 16, width: 48, height: 48, borderRadius: 24, backgroundColor: t.shade(0.62), alignItems: 'center', justifyContent: 'center' }}>
              <MIcon glyph={active ? M.PAUSE : M.PLAY} size={24} color="#ffffff" filled />
            </View>
          ) : null}
        </View>
      )}
    </Pressable>
  );
});

/** Daily discover: its mix, then the songs picked for the day, a picture a swipe. */
export function WideShelf({ title, cards, more, menu }: { title: string; cards: CardData[]; more?: { label: string; onPress(): void }; menu?: ShelfMenu | null }) {
  const room = useRoom();
  if (!cards.length) return null;
  const w = room - 16;
  return (
    <Later height={SHELF_HEAD + w + SHELF_GAP}>
      <ArriveGroup style={{ marginBottom: SHELF_GAP }}>
        <Arrive seq={0} rise={10}>
          <ShelfHeader title={title} more={more} menu={menu} />
        </Arrive>
        <HScroll
          snap
          count={cards.length}
          itemW={w}
          gap={16}
          item={(i) => (
            <Arrive key={i} seq={1 + i} rise={16} style={{ marginRight: i + 1 < cards.length ? 16 : 0 }}>
              <WideCard card={cards[i]} side={w} />
            </Arrive>
          )}
        />
      </ArriveGroup>
    </Later>
  );
}
