// The search page (`pages::search`), stacked as a narrow window has it: the box (where
// the top bar would be, with the way back in it), then Explore's shelves until something
// is searched for, or the top
// result, the first songs, the rest by kind; a section's Show all is a page of its own
// that pages in as it's scrolled, and Back closes it (`nav_back`).
import { useEffect, useState } from 'react';
import { Keyboard, Pressable, ScrollView, Text, TextInput, View, useWindowDimensions } from 'react-native';
import {
  act,
  go,
  shell,
  suggest,
  toggleRecognize,
  tr,
  transferUsePick,
  useRecognize,
  usePlayer,
  useShell,
  useContent,
  useSuggestions,
  useTransferPick,
  type Card,
  type PlayerState,
  type SearchScope,
  type Suggestions,
  type Track,
  type TransferPick,
} from '../core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { activeState, playTarget } from '../ui/Card';
import { Cover } from '../ui/Cover';
import { Chip, IconButton, Pill } from '../ui/controls';
import { I, Icon } from '../ui/icon';
import { openMenu } from '../ui/Menu';
import { PauseBars, Triangle } from '../ui/shapes';
import { CardsShelf, GUTTER, useCardWidth, useRoom } from '../ui/Shelf';
import { SkeletonRows } from '../ui/skeleton';
import { Linked, SongRow } from '../ui/SongRow';
import { TOP_H } from '../ui/TopBar';
import { PageScroll, PageTitle, Placeholder } from './common';
import { Explore } from './Home';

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
      <View style={{ height: 10 }} />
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

/** How long typing pauses before the suggestions are asked for (`shell::search_box`). */
const SUGGEST_AFTER = 220;

/** The search box: what's searched, searched again on Enter; while it's focused, the
 * suggestions for what's typed under it (`shell::suggestions`). */
function SearchBox({ query }: { query: string }) {
  const t = useTheme();
  const [text, setText] = useState(query);
  const [focused, setFocused] = useState(!query);
  const recognizing = !!useRecognize()?.busy;
  const s = useSuggestions(text);
  const c = t.color;
  // Asked for once typing pauses, and as the box is focused.
  useEffect(() => {
    if (!focused) return;
    const id = setTimeout(() => suggest(text), SUGGEST_AFTER);
    return () => clearTimeout(id);
  }, [text, focused]);
  // A link opens what it names (`Action::OpenLink`), and the box empties.
  const openLink = () => {
    Keyboard.dismiss();
    setFocused(false);
    act({ type: 'OpenLink', text });
    setText('');
  };
  const search = (q: string) => {
    if (s.link && q === text) return openLink();
    if (!q.trim()) return;
    setText(q);
    Keyboard.dismiss();
    setFocused(false);
    go({ kind: 'Search', id: q.trim() });
  };
  const showing = focused && (s.terms.length > 0 || s.hits.length > 0 || !!s.link);
  const canGoBack = useShell().canGoBack;
  // The box stands where the top bar would, the way back at its start.
  return (
    <View style={{ marginHorizontal: GUTTER - 4, height: TOP_H, justifyContent: 'center', zIndex: 10, elevation: showing ? 12 : 0 }}>
      <TextInput
        style={[
          t.font('regular', 15),
          {
            paddingLeft: 46,
            paddingRight: 46,
            height: 44,
            backgroundColor: t.glass(t.tokens.preset.app.search_alpha ?? 0.09),
            color: c.text,
            borderRadius: Math.max(t.tokens.preset.app.search_radius ?? t.tokens.radius.widget, 22),
          },
        ]}
        autoFocus={!query}
        placeholder={tr('nav-search-music')}
        placeholderTextColor={c.textFaint}
        selectionColor={c.accent}
        value={text}
        onChangeText={setText}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
        onSubmitEditing={() => search(text)}
        returnKeyType="search"
      />
      <View style={{ position: 'absolute', left: 5 }}>
        {canGoBack ? (
          <IconButton glyph={I.CHEVRON_LEFT} size={20} label={tr('nav-back')} onPress={() => shell({ type: 'Back' })} />
        ) : (
          <View style={{ width: 34, height: 34, alignItems: 'center', justifyContent: 'center' }}>
            <Icon glyph={I.SEARCH} size={17} color={c.textDim} />
          </View>
        )}
      </View>
      {/* Recognize song, at the box's end: in the accent while it listens, and a tap stops it. */}
      <View style={{ position: 'absolute', right: 5 }}>
        <IconButton glyph={I.HEADPHONES} size={16} label={tr(recognizing ? 'recognize-cancel' : 'recognize-overline')} color={recognizing ? c.accent : c.textDim} onPress={() => void toggleRecognize()} />
      </View>
      {showing ? (
        <SuggestionList
          s={s}
          onTerm={search}
          onLink={openLink}
          onHit={(card) => {
            Keyboard.dismiss();
            setFocused(false);
            act({ type: 'Open', target: card.target });
          }}
        />
      ) : null}
    </View>
  );
}

/** The dropdown under the box: search terms, past searches first with their trash button,
 * then the songs, videos, artists and albums the words most likely mean (a song plays,
 * the rest open; a long press opens a hit's menu). */
/** In place of suggestions, what picking the link in the box does (`shell::link_row`): its
 * song with its art once known, else what it leads to, with why its song isn't shown. A
 * long press on the song opens its menu, as a hit's does. */
function LinkRow({ link, onPress }: { link: NonNullable<Suggestions['link']>; onPress(): void }) {
  const t = useTheme();
  const itemRadius = t.tokens.preset.app?.search_look?.item_radius ?? 8;
  if ('card' in link) {
    const { card, line } = link;
    return (
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={card.title}
        onPress={onPress}
        onLongPress={(e) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
        style={({ pressed }) => ({ height: 56, borderRadius: itemRadius, backgroundColor: t.glass(pressed ? 0.12 : 0.08), flexDirection: 'row', alignItems: 'center' })}
      >
        <Cover thumbs={card.thumbs} side={40} radius={Math.min(6, t.tokens.radius.thumb)} style={{ marginLeft: 10 }} />
        <View style={{ flex: 1, marginLeft: 12, marginRight: 12 }}>
          <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text }]}>
            {card.title}
          </Text>
          <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2 }]}>
            {line}
          </Text>
        </View>
      </Pressable>
    );
  }
  const glyph = I[link.icon as keyof typeof I] ?? I.LINK;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={link.label}
      onPress={onPress}
      style={({ pressed }) => ({ height: link.line ? 56 : 40, borderRadius: itemRadius, backgroundColor: t.glass(pressed ? 0.12 : 0.08), flexDirection: 'row', alignItems: 'center' })}
    >
      <Icon glyph={glyph} size={15} color={t.color.textDim} style={{ width: 40, textAlign: 'center' }} />
      <View style={{ flex: 1, marginLeft: 2, marginRight: 10 }}>
        <Text numberOfLines={1} style={[t.font('semibold', 15), { color: t.color.text }]}>
          {link.label}
        </Text>
        {link.line ? (
          <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2 }]}>
            {link.line}
          </Text>
        ) : null}
      </View>
    </Pressable>
  );
}

function SuggestionList({ s, onTerm, onHit, onLink }: { s: Suggestions; onTerm(q: string): void; onHit(c: Card): void; onLink(): void }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  const look = t.tokens.preset.app?.search_look ?? {};
  const radius = Math.min(40, Math.max(0, look.drop_radius ?? 14));
  const itemRadius = look.item_radius ?? 8;
  const row = (pressed: boolean) => ({ borderRadius: itemRadius, backgroundColor: pressed ? t.glass(0.08) : 'transparent', flexDirection: 'row' as const, alignItems: 'center' as const });
  return (
    <View style={{ position: 'absolute', top: TOP_H - 2, left: 0, right: 0, borderRadius: radius, backgroundColor: t.color.menuSolid, padding: 6, elevation: 12, maxHeight: Math.max(160, height * 0.5) }}>
      <ScrollView keyboardShouldPersistTaps="handled">
        {s.link ? <LinkRow link={s.link} onPress={onLink} /> : null}
        {s.terms.map((term) => (
          <Pressable key={term.text} accessibilityRole="button" accessibilityLabel={term.text} onPress={() => onTerm(term.text)} style={({ pressed }) => [row(pressed), { height: 40 }]}>
            <Icon glyph={term.forget ? I.HISTORY : I.SEARCH} size={15} color={t.color.textDim} style={{ width: 40, textAlign: 'center' }} />
            <Text numberOfLines={1} style={{ flex: 1, marginLeft: 2 }}>
              <Text style={[t.font('semibold', 15), { color: t.color.text }]}>{term.text.slice(0, term.bold)}</Text>
              <Text style={[t.font('regular', 15), { color: t.color.textDim }]}>{term.text.slice(term.bold)}</Text>
            </Text>
            {/* A past search can be removed from the account's history. */}
            {term.forget ? <IconButton glyph={I.TRASH_2} size={15} label={tr('nav-remove-recent-search')} color={t.color.textDim} onPress={() => act({ type: 'ForgetSearch', token: term.forget })} /> : null}
          </Pressable>
        ))}
        {s.terms.length && s.hits.length ? <View style={{ height: 1, marginHorizontal: 12, marginVertical: 4, backgroundColor: t.glass(0.08) }} /> : null}
        {s.hits.map(({ card, line }, i) => (
          <Pressable
            key={i}
            accessibilityRole="button"
            accessibilityLabel={card.title}
            onPress={() => onHit(card)}
            onLongPress={(e) => openMenu({ card }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
            style={({ pressed }) => [row(pressed), { height: 56 }]}
          >
            <Cover thumbs={card.thumbs} side={40} radius={card.round ? 20 : Math.min(6, t.tokens.radius.thumb)} style={{ marginLeft: 10 }} />
            <View style={{ flex: 1, marginLeft: 12, marginRight: 12 }}>
              <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text }]}>
                {card.title}
              </Text>
              <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim, marginTop: 2 }]}>
                {line}
              </Text>
            </View>
          </Pressable>
        ))}
      </ScrollView>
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
      {/* Nothing searched for yet: what there is to explore, as YouTube Music's tab has. */}
      {!query ? (
        <Explore />
      ) : (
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
