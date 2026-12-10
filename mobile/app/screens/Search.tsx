// The search page (`pages::search`), stacked as a narrow window has it: the box, the top
// result, the first songs, the rest by kind; a section's Show all is a page of its own
// that pages in as it's scrolled, and Back closes it (`nav_back`).
import { useState } from 'react';
import { Pressable, Text, TextInput, View } from 'react-native';
import { act, go, toggleRecognize, tr, transferUsePick, useRecognize, usePlayer, useContent, useTransferPick, type Card, type PlayerState, type SearchScope, type Track, type TransferPick } from '../core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { activeState, playTarget } from '../ui/Card';
import { Cover } from '../ui/Cover';
import { Chip, IconButton, Pill } from '../ui/controls';
import { I } from '../ui/icon';
import { openMenu } from '../ui/Menu';
import { PauseBars, Triangle } from '../ui/shapes';
import { CardsShelf, GUTTER, useCardWidth, useRoom } from '../ui/Shelf';
import { SkeletonRows } from '../ui/skeleton';
import { Linked, SongRow } from '../ui/SongRow';
import { PageScroll, PageTitle, Placeholder } from './common';

type Results = {
  empty: boolean;
  emptyTitle: string;
  top: Card | null;
  songs: Track[];
  allSongs: Track[];
  songsShowAll: boolean;
  artists: Card[];
  albums: Card[];
  videos: Track[];
  videosShowAll: boolean;
  moreSongs: Track[];
  moreSongsShowAll: boolean;
  playlists: Card[];
  community: Card[];
  podcasts: Card[];
  episodes: Track[];
};
type All = { all: 'Songs' | 'Videos'; title: string; tracks: Track[]; more: boolean; loadingMore: boolean };

/** A search's song: choosing a transfer match picks it; the one playing pauses or goes on;
 * another starts its radio (`search_play`). */
function searchPlay(p: PlayerState | null, t: Track, pick: boolean) {
  if (pick) transferUsePick(t);
  else if (activeState(p, { Song: t }) != null) act({ type: 'TogglePlay' });
  else act({ type: 'Open', target: { Song: t } });
}

/** While choosing a transfer match (`transfer::pick_banner`): which Spotify song it's for,
 * and the way back. */
function PickBanner({ b }: { b: TransferPick }) {
  const t = useTheme();
  return (
    <View
      style={{
        marginHorizontal: GUTTER,
        marginTop: 8,
        marginBottom: 6,
        padding: 14,
        borderRadius: t.tokens.radius.panel,
        backgroundColor: css(withAlpha(colorOf(t.color.accent), 0.12)),
        borderWidth: 1,
        borderColor: css(withAlpha(colorOf(t.color.accent), 0.35)),
        rowGap: 12,
      }}
    >
      <View style={{ flexDirection: 'row', alignItems: 'center', columnGap: 12 }}>
        <Cover thumbs={b.thumbs} side={52} radius={6} />
        <View style={{ flex: 1 }}>
          <Text numberOfLines={1} style={[t.font('bold', 11.5), { color: t.color.textFaint }]}>
            {b.heading}
          </Text>
          <Text numberOfLines={1} style={[t.font('semibold', 15), { color: t.color.text, marginTop: 2 }]}>
            {b.song}
          </Text>
          <Text style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2 }]}>{b.hint}</Text>
        </View>
      </View>
      <View style={{ flexDirection: 'row' }}>
        <Pill label={b.back} glyph={I.CHEVRON_LEFT} onPress={() => go({ kind: 'Transfer' })} />
      </View>
    </View>
  );
}

function Heading({ text, showAll, onShowAll }: { text: string; showAll?: boolean; onShowAll?(): void }) {
  const t = useTheme();
  return (
    <View style={{ minHeight: 38, flexDirection: 'row', alignItems: 'center' }}>
      <Text style={[t.font('bold', 24), { color: t.color.text, flex: 1 }]}>{text}</Text>
      {showAll ? <Pill label={tr('nav-show-all')} onPress={onShowAll} /> : null}
    </View>
  );
}

function Rows({ tracks, onPress, rise = 10 }: { tracks: Track[]; onPress(i: number): void; rise?: number }) {
  return (
    <ArriveGroup>
      {tracks.map((tr, i) => (
        <Arrive key={`${tr.id}-${i}`} seq={i} rise={rise}>
          <SongRow track={tr} onPress={() => onPress(i)} />
        </Arrive>
      ))}
    </ArriveGroup>
  );
}

/** The top result's card: 236 tall, its picture, big title, and a floating play button. */
function TopResult({ card, pick }: { card: Card; pick: boolean }) {
  const t = useTheme();
  const p = usePlayer();
  const room = useRoom();
  const w = Math.min(420, Math.max(260, room));
  const active = activeState(p, card.target);
  const round = card.round;
  return (
    <Pressable
      onPress={() => (pick && 'Song' in card.target ? transferUsePick(card.target.Song) : act({ type: 'Open', target: card.target }))}
      onLongPress={(e) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
      delayLongPress={400}
    >
      {({ pressed }) => (
        <View style={{ width: w, height: 236, borderRadius: t.corner(14), backgroundColor: t.glass(0.07 + 0.05 * (pressed ? 1 : 0)) }}>
          <Cover thumbs={card.thumbs} side={110} radius={round ? 55 : t.tokens.radius.card} style={{ position: 'absolute', left: 20, top: 20 }} />
          <Text numberOfLines={1} style={[t.font('bold', 26), { color: t.color.text, position: 'absolute', left: 20, right: 20, top: 146 }]}>
            {card.title}
          </Text>
          <View style={{ position: 'absolute', left: 20, top: 182, width: w - 20 - 82 }}>
            <Linked text={card.subtitle} links={card.links} style={t.font('regular', 14)} color={t.color.textDim} />
          </View>
          <Pressable onPress={() => playTarget(p, card.target)} accessibilityRole="button" accessibilityLabel={tr('ui-play')} style={{ position: 'absolute', left: w - 44 - 26, top: 236 - 44 - 26 }}>
            {({ pressed: down }) => (
              <View style={{ width: 52, height: 52, borderRadius: 26, backgroundColor: `rgba(255,255,255,${down ? 1 : 0.4 + 0.6 * (pressed ? 1 : 0)})` }}>
                {active ? <PauseBars r={10} color="rgb(15,15,15)" box={52} /> : <Triangle r={10} color="rgb(15,15,15)" box={52} />}
              </View>
            )}
          </Pressable>
        </View>
      )}
    </Pressable>
  );
}

function ShowAll({ a, pick }: { a: All; pick: TransferPick | null }) {
  const t = useTheme();
  const p = usePlayer();
  const room = useRoom();
  return (
    <PageScroll onNearEnd={() => a.more && !a.loadingMore && act({ type: 'SearchMore', section: a.all })}>
      {pick ? <View style={{ marginHorizontal: -GUTTER }}><PickBanner b={pick} /></View> : null}
      <View style={{ height: 8 }} />
      <View style={{ minHeight: 38, flexDirection: 'row', alignItems: 'center' }}>
        <IconButton glyph={I.CHEVRON_LEFT} size={20} label={tr('nav-back')} onPress={() => act({ type: 'SearchAll', section: null })} />
        <Text style={[t.font('bold', 24), { color: t.color.text, flex: 1, marginLeft: 4 }]}>{a.title}</Text>
        {a.all === 'Songs' && a.tracks.length ? <Pill label={tr('ui-play')} glyph={I.PLAY} primary onPress={() => act({ type: 'PlayFound', tracks: a.tracks, index: 0 })} /> : null}
      </View>
      <View style={{ height: 10 }} />
      <Rows tracks={a.tracks} onPress={(i) => searchPlay(p, a.tracks[i], !!pick)} />
      {a.more ? <SkeletonRows n={2} width={room} /> : null}
    </PageScroll>
  );
}

/** The search box: what's searched, searched again on Enter. */
function SearchBox({ query }: { query: string }) {
  const t = useTheme();
  const [text, setText] = useState(query);
  const recognizing = !!useRecognize()?.busy;
  const c = t.color;
  return (
    <View style={{ marginHorizontal: GUTTER, marginVertical: 8, justifyContent: 'center' }}>
      <TextInput
        style={[
          t.font('regular', 14),
          {
            paddingLeft: 16,
            paddingRight: 46,
            height: 42,
            backgroundColor: t.glass(t.tokens.preset.app.search_alpha ?? 0.09),
            color: c.text,
            borderRadius: t.tokens.preset.app.search_radius ?? t.tokens.radius.widget,
          },
        ]}
        autoFocus={!query}
        placeholder={tr('nav-search-music')}
        placeholderTextColor={c.textFaint}
        selectionColor={c.accent}
        value={text}
        onChangeText={setText}
        onSubmitEditing={() => text.trim() && go({ kind: 'Search', id: text.trim() })}
        returnKeyType="search"
      />
      {/* Recognize song, at the box's end: in the accent while it listens, and a tap stops it. */}
      <View style={{ position: 'absolute', right: 4 }}>
        <IconButton glyph={I.HEADPHONES} size={16} label={tr(recognizing ? 'recognize-cancel' : 'recognize-overline')} color={recognizing ? c.accent : c.textDim} onPress={() => void toggleRecognize()} />
      </View>
    </View>
  );
}

/** YT Music, Library and Uploads over a search's results, as on music.youtube.com
 * (`pages::scope_tabs`): like the library's tabs they swap in place, and the one shown
 * refreshes. */
function ScopeTabs({ shown }: { shown: SearchScope }) {
  const tabs: [SearchScope, string][] = [
    ['Everywhere', 'YT Music'],
    ['Library', tr('nav-library')],
    ['Uploads', tr('nav-uploads')],
  ];
  return (
    <View style={{ flexDirection: 'row', gap: 10, paddingVertical: 6 }}>
      {tabs.map(([scope, label]) => (
        <Chip key={scope} label={label} selected={scope === shown} onPress={() => act({ type: 'SearchScope', scope })} />
      ))}
    </View>
  );
}

export function Search({ query }: { query: string }) {
  const t = useTheme();
  const view = useContent<Results | All>({ kind: 'Search', id: query });
  const p = usePlayer();
  const card = useCardWidth();
  const pick = useTransferPick();
  const data = view.data;
  if (data && 'all' in data) return <ShowAll a={data} pick={pick} />;
  const r = data as Results | null;
  return (
    <View style={{ flex: 1 }}>
      {pick ? <PickBanner b={pick} /> : null}
      <SearchBox query={query} />
      {!query ? null : (
        <PageScroll>
          {view.state.signedIn ? <ScopeTabs shown={view.state.scope ?? 'Everywhere'} /> : null}
          {!r ? (
            <Placeholder state={view.state} rows={2} card={card} />
          ) : r.empty ? (
            <PageTitle text={r.emptyTitle} />
          ) : (
            <>
              <View style={{ height: 8 }} />
              {r.top ? (
                <ArriveGroup>
                  <Heading text={tr('nav-top-result')} />
                  <View style={{ height: 8 }} />
                  <TopResult card={r.top} pick={!!pick} />
                </ArriveGroup>
              ) : null}
              {r.songs.length ? (
                <>
                  <View style={{ height: 26 }} />
                  <View style={{ minHeight: 38, flexDirection: 'row', alignItems: 'center' }}>
                    <Text style={[t.font('bold', 24), { color: t.color.text, marginRight: 12 }]}>{tr('nav-songs')}</Text>
                    <Pill label={tr('ui-play')} glyph={I.PLAY} primary onPress={() => act({ type: 'PlayFound', tracks: r.allSongs, index: 0 })} />
                    <View style={{ flex: 1 }} />
                    {r.songsShowAll ? <Pill label={tr('nav-show-all')} onPress={() => act({ type: 'SearchAll', section: 'Songs' })} /> : null}
                  </View>
                  <View style={{ height: 8 }} />
                  <Rows tracks={r.songs} onPress={(i) => searchPlay(p, r.songs[i], !!pick)} />
                </>
              ) : null}
              <CardsShelf title={tr('nav-artists')} cards={r.artists} />
              <CardsShelf title={tr('nav-albums')} cards={r.albums} />
              {r.videos.length || r.videosShowAll ? (
                <>
                  <View style={{ height: 26 }} />
                  <Heading text={tr('nav-videos')} showAll={r.videosShowAll} onShowAll={() => act({ type: 'SearchAll', section: 'Videos' })} />
                  <View style={{ height: 10 }} />
                  {r.videos.map((v) => (
                    <SongRow key={v.id} track={v} onPress={() => searchPlay(p, v, !!pick)} />
                  ))}
                </>
              ) : null}
              {r.moreSongs.length ? (
                <>
                  <View style={{ height: 26 }} />
                  <Heading text={tr('nav-more-songs')} showAll={r.moreSongsShowAll} onShowAll={() => act({ type: 'SearchAll', section: 'Songs' })} />
                  <View style={{ height: 10 }} />
                  <Rows tracks={r.moreSongs} onPress={(i) => searchPlay(p, r.moreSongs[i], !!pick)} />
                </>
              ) : null}
              <CardsShelf title={tr('nav-playlists')} cards={r.playlists} />
              <CardsShelf title={tr('nav-community-playlists')} cards={r.community} />
              <CardsShelf title={tr('nav-podcasts')} cards={r.podcasts} />
              {r.episodes.length ? (
                <>
                  <View style={{ height: 26 }} />
                  <Heading text={tr('nav-episodes')} />
                  <View style={{ height: 10 }} />
                  {r.episodes.map((e) => (
                    <SongRow key={e.id} track={e} onPress={() => act({ type: 'Play', tracks: [e], index: 0 })} />
                  ))}
                </>
              ) : null}
            </>
          )}
        </PageScroll>
      )}
    </View>
  );
}
