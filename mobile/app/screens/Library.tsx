// Library (`pages::library`): its tabs as chips, swapped in place (not a page of the way
// back). Signed out, every tab but Downloads asks to sign in, as the desktop's does.
// Signed in: Liked songs and Songs are lists like a playlist, History and Uploads their
// songs, the rest the account's cards. Downloads lists what's on the phone (Downloads.tsx).
// Uploading is still to come (a phone picks files where the desktop drops them).
import { memo, useState, type ReactNode } from 'react';
import { Pressable, Text, View, useWindowDimensions } from 'react-native';
import { getDocumentAsync } from 'expo-document-picker';
import { act, go, shell, tr, useContent, type Card as CardData, type LibTab, type Page } from '../core';
import { Arrive, ArriveGroup, LaterList, ScrollPart } from '../ui/arrive';
import { Card } from '../ui/Card';
import { Chip, Pill, TOUCH_DELAY } from '../ui/controls';
import { Cover } from '../ui/Cover';
import { I, M, MIcon } from '../ui/icon';
import { openItems, openMenu } from '../ui/Menu';
import { openChoices } from '../ui/Sheet';
import { GUTTER, useCardWidth } from '../ui/Shelf';
import { FindTools, PlayPill, TrackList, type ListData, type SongsData } from './Collection';
import { DOWNLOADS, Downloads, Mosaic, type AutoPlaylist, type DownloadsData } from './Downloads';
import { ChipRow, Note, PageScroll, Placeholder } from './common';
import { useTheme } from '../theme';

/** `LibTab::ALL`, with their names (Podcasts only while podcasts are shown: Settings, milestone 9). */
const TABS: [LibTab, string][] = [
  // Downloads first, as YouTube Music's row has it.
  ['Downloads', 'settings-downloads'],
  ['Playlists', 'nav-playlists'],
  ['Saved', 'nav-songs'],
  ['Albums', 'nav-albums'],
  ['Artists', 'nav-artists'],
  ['Songs', 'nav-liked-songs'],
  ['Uploads', 'nav-uploads'],
];

/** The account's cards (Playlists, Albums, Artists, Podcasts), in the order sorted. */
type CardsData = {
  cards: CardData[];
  sort: ListData['sort'];
  newPlaylist: boolean;
  downloads?: AutoPlaylist | null;
  /** Albums, Artists or Podcasts with nothing in them (and not for failing to load). */
  empty?: boolean;
  /** Playlists hidden from here (the desktop hides them from its sidebar): how many, and
   * their cards, to show again from their menus. */
  hidden?: { label: string; cards: CardData[] } | null;
};

/** The Downloads playlist open, from Library › Playlists: Back comes back here. */
function openDownloads() {
  act({ type: 'OpenKept', id: DOWNLOADS });
  go({ kind: 'Library', id: 'Downloads' });
}

/** The Downloads playlist as a card of the grid: its covers, its name, what it is. */
function DownloadsTile({ auto, width }: { auto: AutoPlaylist; width: number }) {
  const t = useTheme();
  const radius = Math.min(40, Math.max(0, t.tokens.radius.card));
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={auto.title} onPress={openDownloads} unstable_pressDelay={TOUCH_DELAY} style={({ pressed }) => ({ width, opacity: pressed ? 0.8 : 1 })}>
      <Mosaic covers={auto.covers} side={width} radius={radius} />
      <Text numberOfLines={2} style={[t.font('semibold', 14), { color: t.color.text, marginTop: 4, marginBottom: 2 }]}>
        {auto.title}
      </Text>
      <Text numberOfLines={2} style={[t.font('regular', 14), { color: t.color.textDim, minHeight: 38 }]}>
        {auto.line}
      </Text>
    </Pressable>
  );
}

/** The Downloads playlist as a row of the list. */
function DownloadsRow({ auto }: { auto: AutoPlaylist }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={auto.title} onPress={openDownloads} unstable_pressDelay={TOUCH_DELAY} android_ripple={{ color: t.glass(0.1) }} style={{ height: 72, flexDirection: 'row', alignItems: 'center' }}>
      <Mosaic covers={auto.covers} side={56} radius={t.tokens.radius.thumb} />
      <View style={{ flex: 1, marginLeft: 16 }}>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text }]}>
          {auto.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
          {auto.line}
        </Text>
      </View>
    </Pressable>
  );
}

/** The tab Library opens on: the others are picked over it, and cleared back to it. */
const FIRST: LibTab = 'Playlists';

function Head({ tab }: { tab: LibTab }) {
  const t = useTheme();
  const page: Page = { kind: 'Library', id: tab };
  // One picked: a cross to clear it comes first and the chip itself next, as YouTube Music's.
  const picked = tab !== FIRST;
  const tabs = picked ? [...TABS.filter(([id]) => id === tab), ...TABS.filter(([id]) => id !== tab)] : TABS;
  return (
    <>
      <View style={{ height: 9 }} />
      <ArriveGroup>
        <ChipRow>
          {picked ? (
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={tr('settings-clear')}
              onPress={() => shell({ type: 'Swap', page: { kind: 'Library', id: FIRST } })}
              style={{ width: 32, height: 32, borderRadius: t.tokens.preset.app?.chip_radius ?? 8, backgroundColor: t.color.text, alignItems: 'center', justifyContent: 'center' }}
            >
              <MIcon glyph={M.CLOSE} size={18} color={t.color.onText} />
            </Pressable>
          ) : null}
          {tabs.map(([id, label], i) => (
            <Arrive key={id} seq={i} rise={6}>
              <Chip
                label={tr(label)}
                selected={id === tab}
                onPress={() => {
                  if (id === tab) return go(page);
                  // Downloads opens on its lists, whichever was open last.
                  if (id === 'Downloads') act({ type: 'OpenKept', id: null });
                  shell({ type: 'Swap', page: { kind: 'Library', id } });
                }}
              />
            </Arrive>
          ))}
        </ChipRow>
      </ArriveGroup>
      <View style={{ height: 8 }} />
    </>
  );
}

/** The gap between two cards of the grid, how tall a card's text is under its picture (a
 * line of title, and room for two of what it is), and how many lines of cards, or rows of
 * the list, are drawn together: about a screenful. */
const GRID_GAP = 16;
const GRID_TEXT = 4 + 20 + 2 + 38;
const GRID_LINES = 3;
const LIST_ROW = 72;
const LIST_ROWS = 12;

/** The cards, side by side as many to a line as fit, 16 apart as YouTube Music's grid
 * (two of 192 on a phone). A library's hundreds are drawn as they come near showing. */
export function Grid({ cards, lead }: { cards: CardData[]; lead?(width: number): ReactNode }) {
  const { width } = useWindowDimensions();
  const card = useCardWidth();
  const room = width - 2 * GUTTER;
  const cols = Math.max(2, Math.floor((room + GRID_GAP) / (card + GRID_GAP)));
  const w = Math.floor((room - GRID_GAP * (cols - 1)) / cols);
  // The lead takes the first card's place.
  const led = lead ? 1 : 0;
  const count = cards.length + led;
  // Under a block, the gap to the next one's first line.
  const under = (to: number) => (to < count ? GRID_GAP : 0);
  return (
    <LaterList
      count={count}
      per={GRID_LINES * cols}
      height={(from, to) => {
        const lines = Math.ceil((to - from) / cols);
        return lines * (w + GRID_TEXT) + (lines - 1) * GRID_GAP + under(to);
      }}
      block={(from, to) => (
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', columnGap: GRID_GAP, rowGap: GRID_GAP, paddingBottom: under(to) }}>
          {lead && from === 0 ? lead(w) : null}
          {cards.slice(Math.max(0, from - led), to - led).map((c, n) => {
            const k = Math.max(0, from - led) + n;
            return (
              <Arrive key={`${k}-${JSON.stringify(c.target)}`} seq={k} rise={16}>
                <Card card={c} width={w} even />
              </Arrive>
            );
          })}
        </View>
      )}
    />
  );
}

/** A card as YouTube Music lists it: 72 tall, a 56-point cover (round for an artist), the
 * name and what it is, ⋮ at the edge. */
const CardRow = memo(function CardRow({ c }: { c: CardData }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityLabel={c.title}
      onPress={() => act({ type: 'Open', target: c.target })}
      onLongPress={(e) => openMenu({ card: c }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
      delayLongPress={400}
      unstable_pressDelay={TOUCH_DELAY}
      android_ripple={{ color: t.glass(0.1) }}
      style={{ height: LIST_ROW, flexDirection: 'row', alignItems: 'center' }}
    >
      <Cover thumbs={c.thumbs} side={56} radius={c.round ? 28 : t.tokens.radius.thumb} />
      <View style={{ flex: 1, marginLeft: 16 }}>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text }]}>
          {c.title}
        </Text>
        {c.subtitle ? (
          <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
            {c.subtitle}
          </Text>
        ) : null}
      </View>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={tr('ui-more-options')}
        onPress={(e) => openMenu({ card: c }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
        style={({ pressed }) => ({ width: 50, height: 40, marginRight: -GUTTER, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
      >
        <MIcon glyph={M.MORE_VERT} size={24} filled />
      </Pressable>
    </Pressable>
  );
});

/** The cards as rows, `lead` (a row as tall as theirs) before them. */
function Rows({ cards, lead }: { cards: CardData[]; lead?: ReactNode }) {
  const led = lead ? 1 : 0;
  return (
    <LaterList
      count={cards.length + led}
      per={LIST_ROWS}
      height={(from, to) => (to - from) * LIST_ROW}
      block={(from, to) => (
        <>
          {from === 0 ? lead : null}
          {cards.slice(Math.max(0, from - led), to - led).map((c, n) => {
            const k = Math.max(0, from - led) + n;
            return (
              <Arrive key={`${k}-${JSON.stringify(c.target)}`} seq={k} rise={10}>
                <CardRow c={c} />
              </Arrive>
            );
          })}
        </>
      )}
    />
  );
}

/** The playlists hidden from Library › Playlists, at its end: a dim line that opens them,
 * as rows or a grid like the rest, each with Show in Library in its menu. */
function Hidden({ hidden, grid }: { hidden: NonNullable<CardsData['hidden']>; grid: boolean }) {
  const t = useTheme();
  const [open, setOpen] = useState(false);
  return (
    <ScrollPart style={{ marginTop: 8 }}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={hidden.label}
        accessibilityState={{ expanded: open }}
        onPress={() => setOpen(!open)}
        style={({ pressed }) => ({ height: 48, flexDirection: 'row', alignItems: 'center', opacity: pressed ? 0.6 : 1 })}
      >
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, flex: 1 }]}>
          {hidden.label}
        </Text>
        <MIcon glyph={open ? M.UP : M.DOWN} size={24} color={t.color.textDim} />
      </Pressable>
      {open ? grid ? <Grid cards={hidden.cards} /> : <Rows cards={hidden.cards} /> : null}
    </ScrollPart>
  );
}

/** The library's cards as rows, or as a grid: kept while the app runs. */
let asGrid = false;

/** The order they're in, dim with an arrow, and at the line's end the switch between
 * rows and a grid: 48 tall, as YouTube Music's. */
function SortLine({ sort, grid, setGrid }: { sort: ListData['sort']; grid: boolean; setGrid(on: boolean): void }) {
  const t = useTheme();
  // The order it's in names the line, as YouTube Music's does.
  const label = sort.options.find((o) => o.on)?.label ?? sort.label;
  return (
    <View style={{ height: 48, flexDirection: 'row', alignItems: 'center' }}>
      {sort.options.length ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={`${sort.label}: ${label}`}
          onPress={(e) =>
            openItems(
              sort.options.map((o) => ({ glyph: o.on ? 'CHECK' : null, label: o.label, act: { type: 'Sort', sort: o.key }, choice: true })),
              e.nativeEvent.pageX,
              e.nativeEvent.pageY,
            )
          }
          style={({ pressed }) => ({ height: 48, flexDirection: 'row', alignItems: 'center', opacity: pressed ? 0.6 : 1 })}
        >
          <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{label}</Text>
          <MIcon glyph={M.DOWN} size={24} color={t.color.textDim} style={{ marginLeft: 8 }} />
        </Pressable>
      ) : null}
      <View style={{ flex: 1 }} />
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={grid ? tr('ui-list-view') : tr('ui-grid-view')}
        onPress={() => setGrid(!grid)}
        style={({ pressed }) => ({ width: 48, height: 48, marginRight: -14, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
      >
        <MIcon glyph={grid ? M.LIST : M.GRID} size={24} color={t.color.textDim} />
      </Pressable>
    </View>
  );
}

/** New: a white pill over the page's foot, as YouTube Music's; what can be made comes up
 * as a sheet: a playlist, or yours from Spotify. */
function NewButton() {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={tr('ui-new')}
      onPress={() =>
        openChoices(tr('ui-new'), [
          { glyph: M.QUEUE_MUSIC, label: tr('transfer-playlist'), sub: tr('ui-new-playlist-desc'), onPress: () => act({ type: 'NewPlaylist', tracks: [] }) },
          { glyph: M.SWAP, label: tr('transfer-title'), sub: tr('ui-new-transfer-desc'), onPress: () => go({ kind: 'Transfer' }) },
        ])
      }
      style={({ pressed }) => ({ position: 'absolute', right: 24, bottom: 24, height: 48, borderRadius: 24, paddingLeft: 17, paddingRight: 20, flexDirection: 'row', alignItems: 'center', backgroundColor: t.light ? t.color.text : '#ffffff', opacity: pressed ? 0.85 : 1, elevation: 6 })}
    >
      <MIcon glyph={M.ADD} size={30} color={t.light ? t.color.bg : '#0f0f0f'} />
      <Text style={[t.font('regular', 17), { color: t.light ? t.color.bg : '#0f0f0f', marginLeft: 10 }]}>{tr('ui-new')}</Text>
    </Pressable>
  );
}

/** Liked songs and Songs: Play and Shuffle, find and sort, then the songs. */
function Songs({ tab, d }: { tab: LibTab; d: ListData }) {
  const header = (
    <View>
      <Head tab={tab} />
      {d.tracks.length ? (
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
          <PlayPill target={d.target} tracks={d.tracks} sorted={d.sorted} />
          <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => act({ type: 'Shuffle', tracks: d.tracks })} />
        </View>
      ) : null}
      <FindTools d={d} />
      <View style={{ height: 10 }} />
    </View>
  );
  return <TrackList d={d} header={header} footer={d.complete && !d.tracks.length ? <Note text={tr('nav-empty')} top={20} /> : null} />;
}

/** Upload music (`pages.rs`, Library › Uploads): the system's picker, for songs to go
 * up to the account; the core leaves out the files YouTube Music doesn't take. */
async function pickUploads() {
  const r = await getDocumentAsync({ type: 'audio/*', multiple: true, copyToCacheDirectory: true });
  if (!r.canceled && r.assets.length) act({ type: 'UploadFiles', files: r.assets.map((a) => ({ uri: a.uri, name: a.name })) });
}

/** History and Uploads: their songs, found and sorted. Uploads has Upload music, and can
 * be shuffled. History is a page of its own (the top bar names it), under each day's name. */
function Listed({ tab, d }: { tab: LibTab; d: SongsData }) {
  const t = useTheme();
  const header = (
    <View>
      {tab === 'History' ? null : <Head tab={tab} />}
      {tab === 'Uploads' ? (
        <>
          <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
            <Pill label={tr('nav-upload-music')} glyph={I.UPLOAD} primary onPress={() => void pickUploads()} />
            {d.tracks.length ? <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => act({ type: 'Shuffle', tracks: d.tracks })} /> : null}
          </View>
          <Text style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 6 }]}>{tr('nav-upload-formats')}</Text>
        </>
      ) : null}
      <FindTools d={d} />
      <View style={{ height: 10 }} />
    </View>
  );
  return <TrackList d={d} header={header} footer={tab === 'Uploads' && !d.tracks.length ? <Note text={tr('nav-no-uploads')} top={20} /> : null} />;
}

export function Library({ tab }: { tab: LibTab }) {
  const page: Page = { kind: 'Library', id: tab };
  const view = useContent(page);
  const card = useCardWidth();
  const [grid, setGridState] = useState(asGrid);
  const setGrid = (on: boolean) => {
    asGrid = on;
    setGridState(on);
  };
  const signedIn = view.state.signedIn;
  if (tab === 'Downloads' && view.data) return <Downloads d={view.data as DownloadsData} head={<Head tab={tab} />} />;
  if (signedIn && view.data && (tab === 'Songs' || tab === 'Saved')) return <Songs tab={tab} d={view.data as ListData} />;
  if (signedIn && view.data && (tab === 'History' || tab === 'Uploads')) return <Listed tab={tab} d={view.data as SongsData} />;
  const cards = signedIn ? (view.data as CardsData | null) : null;
  return (
    <View style={{ flex: 1 }}>
    <PageScroll>
      <Head tab={tab} />
      {!signedIn && tab !== 'Downloads' ? (
        <View style={{ alignItems: 'flex-start' }}>
          <Note text={tr('nav-library-sign-in')} top={10} />
          <View style={{ height: 12 }} />
          <Pill label={tr('settings-sign-in-with-google')} glyph={I.CIRCLE_USER} primary onPress={() => act({ type: 'SignIn' })} />
        </View>
      ) : tab === 'Downloads' ? (
        <Note text={tr('nav-no-downloads')} top={20} />
      ) : cards ? (
        <>
          {cards.cards.length || cards.downloads ? <SortLine sort={cards.sort} grid={grid} setGrid={setGrid} /> : null}
          {grid ? (
            <Grid cards={cards.cards} lead={cards.downloads ? (w) => <DownloadsTile auto={cards.downloads!} width={w} /> : undefined} />
          ) : (
            <Rows cards={cards.cards} lead={cards.downloads ? <DownloadsRow auto={cards.downloads} /> : undefined} />
          )}
          {cards.hidden ? <Hidden hidden={cards.hidden} grid={grid} /> : null}
          {cards.empty ? <Note text={tr('nav-empty')} top={20} /> : null}
          {/* Room for the New button over the last row. */}
          {cards.newPlaylist ? <View style={{ height: 56 }} /> : null}
        </>
      ) : (
        <Placeholder state={view.state} rows={tab === 'Songs' || tab === 'Saved' || tab === 'History' || tab === 'Uploads' ? 1 : 2} card={card} />
      )}
    </PageScroll>
    {cards?.newPlaylist ? <NewButton /> : null}
    </View>
  );
}
