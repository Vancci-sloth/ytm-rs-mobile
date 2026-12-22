// Home (`pages::home`), Explore (`pages::explore`) and a Moods & genres page
// (`pages::mood`): what they show is the core's (mobile/rust/src/content.rs).
import { memo, useCallback } from 'react';
import { Pressable, Text, View } from 'react-native';
import { act, go, tr, useContent, type Card, type Track } from '../core';
import { useTheme } from '../theme';
import { Arrive, ArriveGroup, LaterList } from '../ui/arrive';
import { Chip } from '../ui/controls';
import { DialShelf, PanelsShelf, TwoRowShelf, WideShelf } from '../ui/HomeShelves';
import { M, MIcon } from '../ui/icon';
import { CardsShelf, ShelfHeader, SongGrid, useCardWidth, useRoom, type HeadingEnd, type ShelfMenu } from '../ui/Shelf';
import { SongRow } from '../ui/SongRow';
import { useTopTitle } from '../ui/TopBar';
import { Skeleton } from '../ui/skeleton';
import { ChipRow, Note, PageScroll, Placeholder } from './common';
import { Grid } from './Library';

/** `model::ShelfMore`, as serde writes it: what a shelf's heading button does. */
type ShelfMore = 'PlayAll' | 'Library' | 'NewReleases' | { Mood: string } | { Artist: string };
type ShelfData = {
  key: string;
  title: string;
  strapline?: string | null;
  strapThumb?: string | null;
  cards?: Card[];
  /** `model::ShelfLook`: how YouTube Music's app lays the cards out. */
  look?: 'Row' | 'Dial' | 'Panels' | 'Wide';
  more?: ShelfMore | null;
  /** A panel's first songs, by its playlist. */
  songs?: Record<string, Track[]>;
  tracks?: Track[];
  rows?: number;
  morePicks?: boolean;
  /** Home's Speed dial (Listen again): History on its heading (`history`, its label). */
  speedDial?: boolean;
  history?: string | null;
  /** A Home section's ⋮ (Hide this section). */
  menu?: ShelfMenu | null;
};

/** The arrow at a heading's end, to the page YouTube Music's opens. */
function pageOf(more?: ShelfMore | null): HeadingEnd | undefined {
  if (!more || more === 'PlayAll') return undefined;
  const label = tr('nav-show-all');
  if (more === 'Library') return { label, onPress: () => go({ kind: 'Library', id: 'Playlists' }) };
  if (more === 'NewReleases') return { label, onPress: () => openExplore('New') };
  if ('Mood' in more) return { label, onPress: () => go({ kind: 'Mood', id: more.Mood }) };
  return { label, onPress: () => act({ type: 'Open', target: { Artist: more.Artist } }) };
}

/** Play all on a shelf of cards: its songs, in order. */
function playAllOf(s: ShelfData): HeadingEnd | undefined {
  if (s.more !== 'PlayAll') return undefined;
  const tracks = (s.cards ?? []).flatMap((c) => ('Song' in c.target ? [c.target.Song] : []));
  return tracks.length ? { label: tr('ui-play-all'), onPress: () => act({ type: 'Play', tracks, index: 0 }) } : undefined;
}

/** A shelf, laid out as its look says: drawn again only when it's the one that changed
 * (the core's answer keeps the shelves that didn't, `share`). */
const ShelfView = memo(function ShelfView({ s }: { s: ShelfData }) {
  if (!s.cards) {
    return (
      <SongGrid
        title={s.title}
        strapline={s.strapline}
        tracks={s.tracks ?? NONE}
        rows={s.rows ?? 4}
        onEnd={s.morePicks ? () => act({ type: 'MorePicks' }) : undefined}
        more={pageOf(s.more)}
        menu={s.menu}
      />
    );
  }
  if (s.look === 'Dial') return <DialShelf title={s.title} cards={s.cards} history={s.history} menu={s.menu} />;
  if (s.speedDial) return <TwoRowShelf title={s.title} cards={s.cards} history={s.history} menu={s.menu} />;
  if (s.look === 'Panels') return <PanelsShelf title={s.title} cards={s.cards} songs={s.songs ?? NO_SONGS} more={pageOf(s.more)} menu={s.menu} />;
  if (s.look === 'Wide') return <WideShelf title={s.title} cards={s.cards} more={pageOf(s.more)} menu={s.menu} />;
  return <CardsShelf title={s.title} strapline={s.strapline} strapThumb={s.strapThumb} cards={s.cards} action={playAllOf(s)} more={pageOf(s.more)} menu={s.menu} />;
});
const NONE: Track[] = [];
const NO_SONGS: Record<string, Track[]> = {};

/** Shelves of cards and of songs, in the server's order. */
export function Shelves({ shelves, feed }: { shelves: ShelfData[]; feed?: string | null }) {
  return (
    <>
      {shelves.map((s) => (
        <ShelfView key={`${feed}-${s.key}`} s={s} />
      ))}
    </>
  );
}

type HomeData = {
  chips: { title: string; params: string | null; selected: boolean }[];
  skeleton: boolean;
  shelves: ShelfData[];
  feed: string | null;
  more: boolean;
  loadingMore: boolean;
};

export function Home() {
  const view = useContent<HomeData>({ kind: 'Home' });
  const card = useCardWidth();
  const h = view.data;
  return (
    <PageScroll
      onNearEnd={() => h?.more && !h.loadingMore && act({ type: 'HomeMore' })}
      // The chips stay under the bar as the shelves scroll, as YouTube Music's.
      pinned={
        h?.chips.length ? (
          <ArriveGroup style={{ paddingTop: 13, paddingBottom: 13 }}>
            <ChipRow>
              {h.chips.map((c, i) => (
                <Arrive key={c.title} seq={i} rise={6}>
                  <Chip label={c.title} selected={c.selected} onPress={() => act({ type: 'HomeChip', params: c.selected ? null : c.params })} />
                </Arrive>
              ))}
            </ChipRow>
          </ArriveGroup>
        ) : (
          <View />
        )
      }
    >
      {!h || h.skeleton ? (
        <Placeholder state={view.state} rows={3} card={card} />
      ) : (
        <>
          {h.shelves.length === 0 ? <Note text={tr('nav-empty')} /> : null}
          <Shelves shelves={h.shelves} feed={h.feed} />
          {h.loadingMore ? <Skeleton rows={1} card={card} /> : null}
          {/* Past the feed's last shelf, the ways into Explore, as YouTube Music's Home ends. */}
          {h.shelves.length && !h.more && !h.loadingMore && h.feed == null ? (
            <ArriveGroup>
              <Arrive seq={0} rise={10}>
                <ShelfHeader title={tr('nav-explore')} />
              </Arrive>
              <Arrive seq={1} rise={10}>
                <ExploreTiles />
              </Arrive>
            </ArriveGroup>
          ) : null}
        </>
      )}
    </PageScroll>
  );
}

type ExploreData = {
  newTitle: string;
  newAlbums: Card[];
  top: Track[];
  charts: Card[];
  moods: { title: string; moods: { title: string; params: string; color: string }[] }[];
};

/** A group of Moods & genres: buttons in as many columns as fit, each opening its page. */
function MoodGrid({ title, moods }: { title: string; moods: ExploreData['moods'][number]['moods'] }) {
  const t = useTheme();
  const w = useRoom();
  // At least two across on a phone (ui-spec §2.3: 150 rather than 190).
  const cols = Math.max(1, Math.floor((w + 14) / (150 + 14)));
  const bw = Math.max(60, (w - 14 * (cols - 1)) / cols - 0.5);
  const radius = Math.min(12, Math.max(4, t.tokens.radius.widget * 0.4));
  return (
    <ArriveGroup>
      <Arrive seq={0} rise={10}>
        <ShelfHeader title={title} />
      </Arrive>
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', marginTop: 2 }}>
        {moods.map((m, i) => (
          <Arrive key={m.params} seq={1 + Math.floor(i / 2)} rise={10} style={{ marginRight: (i + 1) % cols ? 14 : 0, marginBottom: 14 }}>
            <Pressable onPress={() => go({ kind: 'Mood', id: m.params })} accessibilityRole="button" accessibilityLabel={m.title}>
              {({ pressed }) => (
                <View style={{ width: bw, height: 48, borderRadius: radius, overflow: 'hidden', backgroundColor: t.glass(0.08 + 0.06 * (pressed ? 1 : 0)), justifyContent: 'center' }}>
                  <View style={{ position: 'absolute', left: 0, top: 0, bottom: 0, width: 6, backgroundColor: m.color }} />
                  <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text, marginLeft: 20, marginRight: 8 }]}>
                    {m.title}
                  </Text>
                </View>
              )}
            </Pressable>
          </Arrive>
        ))}
      </View>
    </ArriveGroup>
  );
}

/** What of Explore a tile on the search page opens: the page shows that part alone. */
export type ExplorePart = 'New' | 'Top' | 'Charts' | 'Moods';
let part: ExplorePart | null = null;
export function openExplore(p: ExplorePart | null) {
  part = p;
  go({ kind: 'Explore' });
}

/** What there is to explore, two tiles across (YouTube Music's, at Home's end and under
 * the past searches): each opens its part of Explore. */
export function ExploreTiles() {
  const t = useTheme();
  const room = useRoom();
  const w = Math.floor((room - 16) / 2);
  const tiles: [ExplorePart, string, string][] = [
    ['New', M.NEW_RELEASES, tr('ui-new-releases')],
    ['Charts', M.TRENDING, tr('nav-charts')],
    ['Moods', M.MOOD, tr('nav-mood-genres')],
    ['Top', M.MUSIC_NOTE, tr('nav-top-songs')],
  ];
  return (
    <View style={{ flexDirection: 'row', flexWrap: 'wrap', columnGap: 16, rowGap: 16 }}>
      {tiles.map(([what, glyph, label]) => (
        <Pressable key={what} accessibilityRole="button" accessibilityLabel={label} onPress={() => openExplore(what)}>
          {({ pressed }) => (
            <View style={{ width: w, height: 106, borderRadius: 16, backgroundColor: t.glass(pressed ? 0.16 : 0.1), justifyContent: 'space-between', paddingLeft: 16, paddingRight: 12, paddingTop: 15, paddingBottom: 16 }}>
              <MIcon glyph={glyph} size={20} style={{ marginLeft: -1 }} />
              <Text numberOfLines={2} style={[t.font('bold', 16), { color: t.color.text, lineHeight: 20 }]}>
                {label}
              </Text>
            </View>
          )}
        </Pressable>
      ))}
    </View>
  );
}

/** The top songs, all of them: one tapped plays them from there. */
function TopSongs({ tracks }: { tracks: Track[] }) {
  const play = useCallback((index: number) => act({ type: 'Play', tracks, index }), [tracks]);
  return (
    <LaterList
      count={tracks.length}
      per={12}
      height={(from, to) => (to - from) * 64}
      block={(from, to) =>
        tracks.slice(from, to).map((track, n) => (
          <Arrive key={`${track.id}-${from + n}`} seq={from + n} rise={10}>
            <SongRow track={track} at={from + n} onPress={play} />
          </Arrive>
        ))
      }
    />
  );
}

export function Explore() {
  const view = useContent<ExploreData>({ kind: 'Explore' });
  const card = useCardWidth();
  const e = view.data;
  const only = part;
  useTopTitle(only === 'New' ? tr('ui-new-releases') : only === 'Top' ? tr('nav-top-songs') : only === 'Charts' ? tr('nav-charts') : only === 'Moods' ? tr('nav-mood-genres') : tr('nav-explore'));
  return (
    <PageScroll>
      {!e ? (
        <Placeholder state={view.state} rows={2} card={card} />
      ) : only === 'New' || only === 'Charts' ? (
        <>
          <View style={{ height: 16 }} />
          <Grid cards={only === 'New' ? e.newAlbums : e.charts} />
        </>
      ) : only === 'Top' ? (
        <>
          <View style={{ height: 8 }} />
          <TopSongs tracks={e.top} />
        </>
      ) : (
        <>
          {only ? null : <CardsShelf title={e.newTitle} cards={e.newAlbums} />}
          {!only && e.top.length ? <SongGrid title={tr('nav-top-songs')} tracks={e.top} rows={4} /> : null}
          {only ? null : <CardsShelf title={tr('nav-charts')} cards={e.charts} />}
          {e.moods.map((g) => (
            <MoodGrid key={g.title} title={g.title} moods={g.moods} />
          ))}
        </>
      )}
    </PageScroll>
  );
}

export function Mood({ params }: { params: string }) {
  const view = useContent<{ title: string; shelves: ShelfData[] }>({ kind: 'Mood', id: params });
  const card = useCardWidth();
  const m = view.data;
  useTopTitle(m?.title ?? '');
  return (
    <PageScroll>
      {!m ? (
        <Placeholder state={view.state} rows={3} card={card} />
      ) : (
        <>
          <Shelves shelves={m.shelves} feed={params} />
        </>
      )}
    </PageScroll>
  );
}
