// Shelves (`widgets::shelf_header`, `h_scroll`, `pages::cards_shelf`, `song_grid`): a
// title with its strapline, and cards or columns of songs scrolling sideways a page of
// whole items at a time. A finger swipes where the desktop has arrows; reaching the last
// page is the right arrow reaching the end (Quick picks, an artist's releases load more).
import { useMemo, useRef, useState, type ReactNode } from 'react';
import { Image, ScrollView, Text, View, useWindowDimensions } from 'react-native';
import { act, type Card as CardData, type Track } from '../core';
import { useTheme } from '../theme';
import { Arrive, ArriveGroup, Later } from './arrive';
import { Card } from './Card';
import { SongRow } from './SongRow';

/** The page's side margin on a phone. */
export const GUTTER = 16;
const CARD_GAP = 18;
/** About how tall a shelf's heading is, a card's text under its picture, and a song's row:
 * the room a shelf keeps till it's drawn. */
const SHELF_HEAD = 67;
const CARD_TEXT = 66;
const ROW = 68;

/** A card's width on a phone: two whole cards and a bit across (ui-spec §2.1.3). */
export function useCardWidth(): number {
  const { width } = useWindowDimensions();
  const room = width - 2 * GUTTER;
  return Math.floor((room + CARD_GAP) / 2.2 - CARD_GAP);
}

/** The width the page's content has. */
export function useRoom(): number {
  return useWindowDimensions().width - 2 * GUTTER;
}

export function ShelfHeader({ title, strapline, strapThumb }: { title: string; strapline?: string | null; strapThumb?: string | null }) {
  const t = useTheme();
  const app = t.tokens.preset.app ?? {};
  const px = app.heading_px ?? 24;
  return (
    <View style={{ paddingTop: 26, paddingBottom: 12, flexDirection: 'row', alignItems: 'center' }}>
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

/** Items `itemW` wide, `gap` apart, a page of whole items at a time; `onEnd` when the
 * last page is reached. Only the first page's are built till it's moved. */
export function HScroll({ count, itemW, gap, onEnd, item }: { count: number; itemW: number; gap: number; onEnd?(): void; item(i: number): ReactNode }) {
  const full = useRoom();
  const step = itemW + gap;
  // Only whole items show: the view is as wide as they are.
  const visible = Math.max(1, Math.floor((full + gap) / step));
  const viewport = visible * step - gap;
  const content = count * step - gap;
  const max = Math.max(0, content - viewport);
  // Pages start at whole multiples of what shows; the last one ends at the end.
  const offsets = useMemo(() => {
    const o: number[] = [];
    for (let x = 0; x < max; x += visible * step) o.push(x);
    o.push(max);
    return o;
  }, [max, visible, step]);
  const ended = useRef(false);
  const [moved, setMoved] = useState(false);
  const built = moved ? count : Math.min(count, visible + 1);
  const items: ReactNode[] = [];
  for (let i = 0; i < built; i++) items.push(item(i));
  return (
    <View style={{ width: viewport, overflow: 'hidden' }}>
      <ScrollView
        horizontal
        showsHorizontalScrollIndicator={false}
        snapToOffsets={offsets}
        decelerationRate="fast"
        disableIntervalMomentum
        onScrollBeginDrag={() => setMoved(true)}
        onMomentumScrollEnd={(e) => {
          const at = e.nativeEvent.contentOffset.x >= max - 1;
          if (at && !ended.current) onEnd?.();
          ended.current = at;
        }}
        contentContainerStyle={{ flexDirection: 'row', width: Math.max(content, 0) }}
        style={{ overflow: 'visible' }}
      >
        {items}
      </ScrollView>
    </View>
  );
}

/** Cards scrolling sideways under a shelf's title (`cards_shelf`). */
export function CardsShelf({ title, strapline, strapThumb, cards, onEnd }: { title: string; strapline?: string | null; strapThumb?: string | null; cards: CardData[]; onEnd?(): void }) {
  const w = useCardWidth();
  if (!cards.length) return null;
  return (
    <Later height={SHELF_HEAD + w + CARD_TEXT}>
      <ArriveGroup>
        <Arrive seq={0} rise={10}>
          <ShelfHeader title={title} strapline={strapline} strapThumb={strapThumb} />
        </Arrive>
        <HScroll
          count={cards.length}
          itemW={w}
          gap={CARD_GAP}
          onEnd={onEnd}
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

/** Songs in columns of `rows` (Quick picks, Top songs: `song_grid`); a row starts its radio. */
export function SongGrid({ title, strapline, tracks, rows, onEnd }: { title: string; strapline?: string | null; tracks: Track[]; rows: number; onEnd?(): void }) {
  const avail = useRoom();
  if (!tracks.length) return null;
  const cols = Math.max(1, Math.round((avail + 16) / (360 + 16)));
  const colW = (avail + 16) / cols - 16;
  const columns: Track[][] = [];
  for (let i = 0; i < tracks.length; i += rows) columns.push(tracks.slice(i, i + rows));
  return (
    <Later height={SHELF_HEAD + Math.min(rows, tracks.length) * ROW}>
      <ArriveGroup>
        <Arrive seq={0} rise={10}>
          <ShelfHeader title={title} strapline={strapline} />
        </Arrive>
        <HScroll
          count={columns.length}
          itemW={colW}
          gap={16}
          onEnd={onEnd}
          item={(c) => (
            <View key={c} style={{ width: colW, marginRight: c + 1 < columns.length ? 16 : 0 }}>
              {columns[c].map((track, r) => (
                <Arrive key={track.id} seq={1 + c * rows + r} rise={10}>
                  <SongRow track={track} onPress={() => act({ type: 'Open', target: { Song: track } })} />
                </Arrive>
              ))}
            </View>
          )}
        />
      </ArriveGroup>
    </Later>
  );
}
