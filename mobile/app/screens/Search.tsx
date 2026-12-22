// The search page (`pages::search`), stacked as a narrow window has it: the box (where
// the top bar would be, with the way back in it), then Explore's shelves until something
// is searched for, or the top
// result, the first songs, the rest by kind; a section's Show all is a page of its own
// that pages in as it's scrolled, and Back closes it (`nav_back`).
import { useCallback, useEffect, useState } from 'react';
import { Keyboard, Pressable, Text, TextInput, View } from 'react-native';
import {
  act,
  go,
  shell,
  suggest,
  toggleRecognize,
  tr,
  transferUsePick,
  useRecognize,
  getPlayer,
  useShell,
  useContent,
  useSuggestions,
  useTransferPick,
  type Card,
  type SearchScope,
  type Suggestions,
  type Track,
  type TransferPick,
} from '../core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { Arrive, ArriveGroup, LaterList } from '../ui/arrive';
import { activeState, playTarget, useActive } from '../ui/Card';
import { Cover } from '../ui/Cover';
import { Chip, Pill } from '../ui/controls';
import { I, M, MIcon, symbolFor } from '../ui/icon';
import { openItems, openMenu } from '../ui/Menu';
import { CardsShelf, GUTTER, ShelfHeader, useCardWidth, useRoom } from '../ui/Shelf';
import { SkeletonRows } from '../ui/skeleton';
import { Linked, SongRow } from '../ui/SongRow';
import { PageScroll, PageTitle, Placeholder } from './common';
import { ExploreTiles } from './Home';
import { Grid } from './Library';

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
  /** The spelling YouTube Music's answer went by; `query` when it's a Did you mean, to search. */
  spelling?: { text: string; query: string | null } | null;
  /** The shelves that open every one found from Show all. */
  artistsAll?: boolean;
  albumsAll?: boolean;
  playlistsAll?: boolean;
};
type All =
  | { all: 'Songs' | 'Videos'; title: string; tracks: Track[]; more: boolean; loadingMore: boolean }
  /** Every artist, album or playlist found, in a grid (`search_all_cards`). */
  | { all: 'Artists' | 'Albums' | 'Playlists'; title: string; cards: Card[] };

/** A search's song: choosing a transfer match picks it; the one playing pauses or goes on;
 * another starts its radio (`search_play`). */
function searchPlay(t: Track, pick: boolean) {
  if (pick) transferUsePick(t);
  else if (activeState(getPlayer(), { Song: t }) != null) act({ type: 'TogglePlay' });
  else act({ type: 'Open', target: { Song: t } });
}

/** `searchPlay` for a list's rows: the same function till choosing a match starts or ends. */
const useSearchPlay = (pick: boolean) => useCallback((_: number, t: Track) => searchPlay(t, pick), [pick]);

/** An episode plays by itself. */
const playEpisode = (_: number, t: Track) => act({ type: 'Play', tracks: [t], index: 0 });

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

/** A section's name, as a shelf's; `showAll` at the line's end opens the whole of it. */
function Heading({ text, showAll, onShowAll }: { text: string; showAll?: boolean; onShowAll?(): void }) {
  return <ShelfHeader title={text} action={showAll && onShowAll ? { label: tr('nav-show-all'), onPress: onShowAll } : undefined} />;
}

/** Show all at a shelf of cards' heading, when YouTube Music found more of them (`found_cards`). */
function showAll(more: boolean | undefined, section: 'Artists' | 'Albums' | 'Playlists') {
  return more ? { label: tr('nav-show-all'), onPress: () => act({ type: 'SearchAll', section }) } : undefined;
}

/** Show all, under a section's first rows: an outlined pill, as YouTube Music's. */
function More({ onPress }: { onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={tr('nav-show-all')} onPress={onPress} style={{ alignSelf: 'flex-start', marginTop: 8 }}>
      {({ pressed }) => (
        <View style={{ height: 36, borderRadius: 18, paddingHorizontal: 16, justifyContent: 'center', borderWidth: 1, borderColor: t.glass(0.2), backgroundColor: pressed ? t.glass(0.12) : 'transparent' }}>
          <Text style={[t.font('medium', 14), { color: t.color.text }]}>{tr('nav-show-all')}</Text>
        </View>
      )}
    </Pressable>
  );
}

/** Songs found, a section's first few or all of them, which come in by the hundred. */
function Rows({ tracks, onPress, rise = 10 }: { tracks: Track[]; onPress(at: number, track: Track): void; rise?: number }) {
  return (
    <LaterList
      count={tracks.length}
      per={12}
      height={(from, to) => (to - from) * 64}
      block={(from, to) =>
        tracks.slice(from, to).map((track, n) => (
          <Arrive key={`${track.id}-${from + n}`} seq={from + n} rise={rise}>
            <SongRow track={track} at={from + n} onPress={onPress} />
          </Arrive>
        ))
      }
    />
  );
}

/** The top result, as YouTube Music's: a panel with its cover, name and what it is, ⋮ at
 * the row's end, and Play under it. */
function TopResult({ card, pick }: { card: Card; pick: boolean }) {
  const t = useTheme();
  const active = useActive(card.target);
  return (
    <Pressable
      onPress={() => (pick && 'Song' in card.target ? transferUsePick(card.target.Song) : act({ type: 'Open', target: card.target }))}
      onLongPress={(e) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
      delayLongPress={400}
    >
      {({ pressed }) => (
        <View style={{ borderRadius: t.tokens.preset.app.panel_radius ?? 12, backgroundColor: t.glass(pressed ? 0.14 : 0.1), padding: 16 }}>
          <View style={{ flexDirection: 'row', alignItems: 'center' }}>
            <Cover thumbs={card.thumbs} side={56} radius={card.round ? 28 : t.tokens.radius.thumb} />
            <View style={{ flex: 1, marginLeft: 16 }}>
              <Text numberOfLines={1} style={[t.font('medium', 16), { color: t.color.text }]}>
                {card.title}
              </Text>
              <Linked text={card.subtitle} links={card.links} style={t.font('regular', 14)} color={t.color.textDim} />
            </View>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={tr('ui-more-options')}
              onPress={(e) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
              style={({ pressed: down }) => ({ width: 40, height: 40, marginRight: -12, alignItems: 'center', justifyContent: 'center', opacity: down ? 0.6 : 1 })}
            >
              <MIcon glyph={M.MORE_VERT} size={24} filled />
            </Pressable>
          </View>
          <Pressable accessibilityRole="button" accessibilityLabel={active ? tr('ui-pause') : tr('ui-play')} onPress={() => playTarget(card.target)} style={{ marginTop: 16 }}>
            {({ pressed: down }) => (
              <View style={{ height: 36, borderRadius: 18, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', backgroundColor: t.light ? t.color.text : '#ffffff', opacity: down ? 0.85 : 1 }}>
                <MIcon glyph={active ? M.PAUSE : M.PLAY} size={20} color={t.light ? t.color.bg : '#0f0f0f'} filled />
                <Text style={[t.font('medium', 14), { color: t.light ? t.color.bg : '#0f0f0f', marginLeft: 6 }]}>{active ? tr('ui-pause') : tr('ui-play')}</Text>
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
  const room = useRoom();
  const play = useSearchPlay(!!pick);
  return (
    <PageScroll onNearEnd={() => 'tracks' in a && a.more && !a.loadingMore && act({ type: 'SearchMore', section: a.all })}>
      {pick ? <View style={{ marginHorizontal: -GUTTER }}><PickBanner b={pick} /></View> : null}
      <View style={{ height: 56, marginLeft: -GUTTER, flexDirection: 'row', alignItems: 'center' }}>
        <Pressable accessibilityRole="button" accessibilityLabel={tr('nav-back')} onPress={() => act({ type: 'SearchAll', section: null })} style={({ pressed }) => ({ width: 56, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
          <MIcon glyph={M.BACK} size={24} />
        </Pressable>
        <Text numberOfLines={1} style={[t.font('regular', 20), { color: t.color.text, flex: 1 }]}>
          {a.title}
        </Text>
        {a.all === 'Songs' && a.tracks.length ? <Pill label={tr('ui-play')} glyph={I.PLAY} primary onPress={() => act({ type: 'PlayFound', tracks: a.tracks, index: 0 })} /> : null}
      </View>
      {'cards' in a ? (
        <>
          <View style={{ height: 8 }} />
          <Grid cards={a.cards} />
        </>
      ) : (
        <>
          <Rows tracks={a.tracks} onPress={play} />
          {a.more ? <SkeletonRows n={2} width={room} /> : null}
        </>
      )}
    </PageScroll>
  );
}

/** How long typing pauses before the suggestions are asked for (`shell::search_box`). */
const SUGGEST_AFTER = 220;
/** The box's bar: 56 tall, the 48-point pill in it (YouTube Music's search toolbar). */
const BOX_H = 56;

/** What's typed in the box, and what it's searched with. */
function useBox(query: string) {
  const [text, setText] = useState(query);
  const [focused, setFocused] = useState(!query);
  const s = useSuggestions(text);
  // Asked for once typing pauses, and as the box is focused.
  useEffect(() => {
    if (!focused && query) return;
    const id = setTimeout(() => suggest(text), SUGGEST_AFTER);
    return () => clearTimeout(id);
  }, [text, focused, query]);
  const leave = () => {
    Keyboard.dismiss();
    setFocused(false);
  };
  // A link opens what it names (`Action::OpenLink`), and the box empties.
  const openLink = () => {
    leave();
    act({ type: 'OpenLink', text });
    setText('');
  };
  const search = (q: string) => {
    if (s.link && q === text) return openLink();
    if (!q.trim()) return;
    setText(q);
    leave();
    go({ kind: 'Search', id: q.trim() });
  };
  return { text, setText, focused, setFocused, s, search, openLink, leave };
}
type Box = ReturnType<typeof useBox>;

/** The search box, where the top bar would be: a pill with the way back in it, and beside
 * it Recognize song on a disc of its own (YouTube Music's sound search). */
function SearchBox({ box, fresh }: { box: Box; fresh: boolean }) {
  const t = useTheme();
  const recognizing = !!useRecognize()?.busy;
  const c = t.color;
  const canGoBack = useShell().canGoBack;
  const fill = t.glass(t.tokens.preset.app.search_alpha ?? 0.1);
  return (
    <View style={{ height: BOX_H, flexDirection: 'row', alignItems: 'center', paddingLeft: GUTTER, paddingRight: 20 }}>
      <View style={{ flex: 1, height: 48, borderRadius: 24, backgroundColor: fill, flexDirection: 'row', alignItems: 'center' }}>
        {canGoBack ? (
          <Pressable accessibilityRole="button" accessibilityLabel={tr('nav-back')} onPress={() => shell({ type: 'Back' })} style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
            <MIcon glyph={M.BACK} size={24} />
          </Pressable>
        ) : (
          <View style={{ width: 48, height: 48, alignItems: 'center', justifyContent: 'center' }}>
            <MIcon glyph={M.SEARCH} size={24} />
          </View>
        )}
        <TextInput
          style={[t.font('regular', 18), { flex: 1, height: 48, paddingVertical: 0, paddingLeft: 1, paddingRight: 0, color: c.text, lineHeight: undefined }]}
          autoFocus={fresh}
          placeholder={tr('ui-search-hint')}
          autoCapitalize="none"
          placeholderTextColor={c.textDim}
          selectionColor={c.accent}
          value={box.text}
          onChangeText={box.setText}
          onFocus={() => box.setFocused(true)}
          onBlur={() => box.setFocused(false)}
          onSubmitEditing={() => box.search(box.text)}
          returnKeyType="search"
        />
        {box.text ? (
          <Pressable accessibilityRole="button" accessibilityLabel={tr('nav-clear-search')} onPress={() => box.setText('')} style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
            <MIcon glyph={M.CLOSE} size={24} />
          </Pressable>
        ) : (
          <View style={{ width: 16 }} />
        )}
      </View>
      {/* Recognize song: in the accent while it listens, and a tap stops it. */}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={tr(recognizing ? 'recognize-cancel' : 'recognize-overline')}
        onPress={() => void toggleRecognize()}
        style={({ pressed }) => ({ width: 48, height: 48, borderRadius: 24, marginLeft: 4, alignItems: 'center', justifyContent: 'center', backgroundColor: fill, opacity: pressed ? 0.6 : 1 })}
      >
        <MIcon glyph={M.EQUALIZER} size={24} color={recognizing ? c.accent : c.text} />
      </Pressable>
    </View>
  );
}

/** In place of suggestions, what picking the link in the box does (`shell::link_row`): its
 * song with its art once known, else what it leads to, with why its song isn't shown. A
 * long press on the song opens its menu, as a hit's does. */
function LinkRow({ link, onPress }: { link: NonNullable<Suggestions['link']>; onPress(): void }) {
  const t = useTheme();
  if ('card' in link) {
    const { card, line } = link;
    return <HitRow card={card} line={line} onPress={onPress} />;
  }
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={link.label}
      onPress={onPress}
      android_ripple={{ color: t.glass(0.1) }}
      style={{ height: link.line ? 64 : 48, flexDirection: 'row', alignItems: 'center' }}
    >
      <View style={{ width: 48, marginLeft: GUTTER, alignItems: 'center' }}>
        <MIcon glyph={symbolFor(I[link.icon as keyof typeof I] ?? I.LINK) ?? M.LINK} size={24} />
      </View>
      <View style={{ flex: 1, marginLeft: 16, marginRight: GUTTER }}>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text }]}>
          {link.label}
        </Text>
        {link.line ? (
          <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
            {link.line}
          </Text>
        ) : null}
      </View>
    </Pressable>
  );
}

/** Something the words most likely mean: its cover where a term has its icon. */
function HitRow({ card, line, onPress }: { card: Card; line: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={card.title}
      onPress={onPress}
      onLongPress={(e) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
      delayLongPress={400}
      android_ripple={{ color: t.glass(0.1) }}
      style={{ height: 64, flexDirection: 'row', alignItems: 'center' }}
    >
      <Cover thumbs={card.thumbs} side={48} radius={card.round ? 24 : t.tokens.radius.thumb} style={{ marginLeft: GUTTER }} />
      <View style={{ flex: 1, marginLeft: 16, marginRight: GUTTER }}>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text }]}>
          {card.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
          {line}
        </Text>
      </View>
    </Pressable>
  );
}

/** Under the box, down the page: search terms (past searches first, with the clock; held,
 * one can be removed), each with an arrow that puts it in the box to be changed, then the
 * songs, videos, artists and albums the words most likely mean (a song plays, the rest
 * open; a long press opens a hit's menu). */
function Suggested({ box }: { box: Box }) {
  const t = useTheme();
  const s = box.s;
  return (
    <View style={{ marginHorizontal: -GUTTER }}>
      {s.link ? <LinkRow link={s.link} onPress={box.openLink} /> : null}
      {s.terms.map((term) => (
        <Pressable
          key={term.text}
          accessibilityRole="button"
          accessibilityLabel={term.text}
          onPress={() => box.search(term.text)}
          onLongPress={
            term.forget
              ? (e) => openItems([{ glyph: 'TRASH_2', label: tr('nav-remove-recent-search'), act: { type: 'ForgetSearch', token: term.forget } }], e.nativeEvent.pageX, e.nativeEvent.pageY, { title: term.text, sub: '' })
              : undefined
          }
          delayLongPress={400}
          android_ripple={{ color: t.glass(0.1) }}
          style={{ height: 48, flexDirection: 'row', alignItems: 'center' }}
        >
          <View style={{ width: 48, marginLeft: GUTTER, alignItems: 'center' }}>
            <MIcon glyph={term.forget ? M.HISTORY : M.SEARCH} size={26} />
          </View>
          <Text numberOfLines={1} style={[t.font('regular', 14), { flex: 1, marginLeft: 16, color: t.color.text }]}>
            {term.text}
          </Text>
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={`${tr('ui-edit')}: ${term.text}`}
            onPress={() => box.setText(term.text)}
            style={({ pressed }) => ({ width: 44, height: 48, marginRight: 2, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
          >
            <MIcon glyph={M.NORTH_WEST} size={22} />
          </Pressable>
        </Pressable>
      ))}
      {s.hits.map(({ card, line }, i) => (
        <HitRow
          key={i}
          card={card}
          line={line}
          onPress={() => {
            box.leave();
            act({ type: 'Open', target: card.target });
          }}
        />
      ))}
    </View>
  );
}

/** The spelling the answer went by, as it says so (`pages::search`): "Did you mean" searches
 * for what it offers when tapped. */
function Spelling({ s }: { s: NonNullable<Results['spelling']> }) {
  const t = useTheme();
  const words = s.query;
  return (
    <Text
      accessibilityRole={words ? 'link' : 'text'}
      onPress={words ? () => go({ kind: 'Search', id: words }) : undefined}
      suppressHighlighting
      style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 6, textDecorationLine: words ? 'underline' : 'none' }]}
    >
      {s.text}
    </Text>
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
    <View style={{ flexDirection: 'row', gap: 8, paddingVertical: 8 }}>
      {tabs.map(([scope, label]) => (
        <Chip key={scope} label={label} selected={scope === shown} onPress={() => act({ type: 'SearchScope', scope })} />
      ))}
    </View>
  );
}

export function Search({ query }: { query: string }) {
  const view = useContent<Results | All>({ kind: 'Search', id: query });
  const card = useCardWidth();
  const pick = useTransferPick();
  const play = useSearchPlay(!!pick);
  const box = useBox(query);
  const data = view.data;
  if (data && 'all' in data) return <ShowAll a={data} pick={pick} />;
  const r = data as Results | null;
  // What's typed is being changed: the page is the suggestions for it, as YouTube Music's.
  const suggesting = !query || (box.focused && box.text !== query);
  return (
    <View style={{ flex: 1 }}>
      {pick ? <PickBanner b={pick} /> : null}
      <SearchBox box={box} fresh={!query} />
      {suggesting ? (
        <PageScroll>
          <Suggested box={box} />
          {/* Nothing typed: under the past searches, what there is to explore. */}
          {box.text ? null : (
            <View style={{ marginTop: 40 }}>
              <ExploreTiles />
            </View>
          )}
        </PageScroll>
      ) : (
        <PageScroll>
          {view.state.signedIn ? <ScopeTabs shown={view.state.scope ?? 'Everywhere'} /> : null}
          {!r ? (
            <Placeholder state={view.state} rows={2} card={card} />
          ) : r.empty ? (
            <PageTitle text={r.emptyTitle} />
          ) : (
            <>
              {r.spelling ? <Spelling s={r.spelling} /> : null}
              {r.top ? (
                <ArriveGroup>
                  <Heading text={tr('nav-top-result')} />
                  <TopResult card={r.top} pick={!!pick} />
                </ArriveGroup>
              ) : null}
              {r.songs.length ? (
                <>
                  <View style={{ height: 8 }} />
                  <ShelfHeader title={tr('nav-songs')} action={{ label: tr('ui-play-all'), onPress: () => act({ type: 'PlayFound', tracks: r.allSongs, index: 0 }) }} />
                  <Rows tracks={r.songs} onPress={play} />
                  {r.songsShowAll ? <More onPress={() => act({ type: 'SearchAll', section: 'Songs' })} /> : null}
                </>
              ) : null}
              <CardsShelf title={tr('nav-artists')} cards={r.artists} action={showAll(r.artistsAll, 'Artists')} />
              <CardsShelf title={tr('nav-albums')} cards={r.albums} action={showAll(r.albumsAll, 'Albums')} />
              {r.videos.length || r.videosShowAll ? (
                <>
                  <View style={{ height: 8 }} />
                  <Heading text={tr('nav-videos')} showAll={r.videosShowAll} onShowAll={() => act({ type: 'SearchAll', section: 'Videos' })} />
                  {r.videos.map((v) => (
                    <SongRow key={v.id} track={v} onPress={play} />
                  ))}
                </>
              ) : null}
              {r.moreSongs.length ? (
                <>
                  <View style={{ height: 8 }} />
                  <Heading text={tr('nav-more-songs')} showAll={r.moreSongsShowAll} onShowAll={() => act({ type: 'SearchAll', section: 'Songs' })} />
                  <Rows tracks={r.moreSongs} onPress={play} />
                </>
              ) : null}
              <CardsShelf title={tr('nav-playlists')} cards={r.playlists} action={showAll(r.playlistsAll, 'Playlists')} />
              <CardsShelf title={tr('nav-community-playlists')} cards={r.community} />
              <CardsShelf title={tr('nav-podcasts')} cards={r.podcasts} />
              {r.episodes.length ? (
                <>
                  <View style={{ height: 8 }} />
                  <Heading text={tr('nav-episodes')} />
                  {r.episodes.map((e) => (
                    <SongRow key={e.id} track={e} onPress={playEpisode} />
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
