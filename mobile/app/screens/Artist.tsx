// An artist's page (`pages::artist`): the banner with the name over it, the buttons, top
// songs, releases (which load more as their shelf reaches its end), and the rest by kind.
import { useCallback, useEffect, useState } from 'react';
import { Image, Pressable, Text, View, useWindowDimensions } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, tr, usePlayerOf, useContent, useInsets, type Card, type Thumb, type Track } from '../core';
import { colorOf, useTheme } from '../theme';
import { ScrollPart } from '../ui/arrive';
import { activeState } from '../ui/Card';
import { Pill } from '../ui/controls';
import { CreditLine, type Credit } from '../ui/CreditLine';
import { I, M, MIcon } from '../ui/icon';
import { openMenu } from '../ui/Menu';
import { CardsShelf, GUTTER, ShelfHeader, SongGrid, useCardWidth } from '../ui/Shelf';
import { PlayButton } from '../ui/PlayButton';
import { setTopHero, TOP_H } from '../ui/TopBar';
import { PageScroll, Placeholder } from './common';

type ArtistData = {
  id: string;
  name: string;
  banner: Thumb | null;
  subscribers: string | null;
  /** Its subscribers and monthly audience, as the language shortens them, joined. */
  numbers?: string | null;
  subscribed: boolean;
  /** A subscription is being changed: the pill waits for it. */
  subscribing: boolean;
  channel: string | null;
  mix: string | null;
  header: Track[];
  topTitle: string;
  top: Track[];
  topAll: Track[];
  topPlaylist: string | null;
  releases: { title: string; cards: Card[]; load: 'ready' | 'loading' | 'failed' | 'exhausted' }[];
  videos: Card[];
  library: Card[];
  librarySongs: Track[];
  playlists: Card[];
  similar: Card[];
  description: string | null;
  /** The description's closing credit (Wikipedia's), taken off it. */
  credit?: Credit;
};

/** How tall the banner stands: five sixths of the screen's width, as YouTube Music's
 * (360 points on a phone 432 across). */
const heroHeight = (width: number, height: number) => Math.round(Math.min((width * 5) / 6, height * 0.6));

/** The banner from edge to edge and up under the top bar, fading into the page, the
 * name over its foot (`pages.rs:1492-1525`, as a phone has it). */
function Hero({ a }: { a: ArtistData }) {
  const t = useTheme();
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const h = heroHeight(width, height);
  const bg = colorOf(t.color.bg);
  const wash = (x: number) => `rgba(${bg[0]},${bg[1]},${bg[2]},${x})`;
  return (
    <View>
      <View style={{ marginHorizontal: -GUTTER, height: h, backgroundColor: a.banner ? t.glassPanel(0.07) : t.color.accent + '40' }}>
        {a.banner ? <Image source={{ uri: a.banner.url }} style={{ position: 'absolute', inset: 0 }} resizeMode="cover" /> : null}
        <LinearGradient pointerEvents="none" colors={[wash(0.62), wash(0)]} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: insets.top + TOP_H + 36 }} />
        <LinearGradient pointerEvents="none" colors={[wash(0), wash(0.72), wash(1)]} locations={[0, 0.7, 1]} style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: h * 0.6 }} />
      </View>
      {/* The wash goes on under the picture, into the page's own background. */}
      <LinearGradient pointerEvents="none" colors={[wash(1), wash(0)]} style={{ position: 'absolute', left: -GUTTER, right: -GUTTER, top: h, height: 150 }} />
      {/* The name ends 26 points over the banner's foot, what it has under it. */}
      <View style={{ marginTop: -26 }}>
        <Text numberOfLines={2} adjustsFontSizeToFit minimumFontScale={0.6} style={[t.font('bold', 36), { color: t.color.text, position: 'absolute', left: 0, right: 0, bottom: '100%' }]}>
          {a.name}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 8 }]}>
          {a.numbers ?? a.subscribers ?? ' '}
        </Text>
      </View>
    </View>
  );
}

/** One of the icons beside Play: 24 points in a 37 by 36 box, as YouTube Music's. */
function Tool({ glyph, label, onPress }: { glyph: string; label: string; onPress(): void }) {
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} hitSlop={6} style={({ pressed }) => ({ width: 37, height: 36, marginLeft: 8, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
      <MIcon glyph={glyph} size={24} />
    </Pressable>
  );
}

/** The About text: eight lines, and More shows the rest in place; Wikipedia's credit on a
 * line of its own under it, its links opening in the browser. */
function About({ text, credit }: { text: string | null; credit?: Credit }) {
  const t = useTheme();
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  return (
    <View>
      <ShelfHeader title={tr('settings-about')} />
      {text ? (
        <Text
          selectable
          numberOfLines={open ? undefined : 8}
          onTextLayout={(e) => !open && setCut(e.nativeEvent.lines.length >= 8)}
          style={[t.font('regular', 14), { color: t.color.textDim }]}
        >
          {text}
        </Text>
      ) : null}
      {cut ? (
        <Text onPress={() => setOpen(!open)} style={[t.font('medium', 14), { color: t.color.text, marginTop: 4 }]}>
          {tr(open ? 'player-less' : 'player-more')}
        </Text>
      ) : null}
      <CreditLine credit={credit} />
    </View>
  );
}

/** A shelf of the artist's releases, More releases under it (`pages::artist`). What that
 * button loads comes in at the shelf's far end, out of sight: the shelf glides to the
 * first of it. Not what reaching the end loads, which is already there. */
function Releases({ r, i }: { r: ArtistData['releases'][number]; i: number }) {
  const t = useTheme();
  // How many there were when More releases was pressed.
  const [asked, setAsked] = useState<number | null>(null);
  const reveal = asked != null && r.load !== 'loading' && r.cards.length > asked ? asked : null;
  const more = () => {
    setAsked(r.cards.length);
    act({ type: 'ArtistReleases', shelf: i });
  };
  return (
    <ScrollPart>
      <CardsShelf title={r.title} cards={r.cards} onEnd={r.load === 'ready' ? () => act({ type: 'ArtistReleases', shelf: i }) : undefined} reveal={reveal} />
      <View style={{ marginTop: 8, flexDirection: 'row' }}>
        {r.load === 'ready' ? <Pill label={tr('nav-more-releases')} onPress={more} /> : null}
        {r.load === 'loading' ? <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{tr('ui-loading')}</Text> : null}
        {r.load === 'failed' ? <Pill label={tr('ui-try-again')} onPress={() => act({ type: 'ArtistReleases', shelf: i })} /> : null}
      </View>
    </ScrollPart>
  );
}

export function Artist({ id }: { id: string }) {
  const t = useTheme();
  const view = useContent<ArtistData>({ kind: 'Artist', id });
  const card = useCardWidth();
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const a = view.data;
  const active = usePlayerOf((p) => (a ? activeState(p, { Artist: a.id }) : null));
  const topAll = a?.topAll;
  const playTop = useCallback((index: number) => topAll && act({ type: 'Play', tracks: topAll, index }), [topAll]);
  // The top bar takes the name once the one over the banner has gone under it.
  const at = heroHeight(width, height) - insets.top - TOP_H;
  useEffect(() => {
    // Its ⋮ is the artist's own menu, as a card of them has.
    if (a) setTopHero({ title: a.name, at, more: (x, y) => openMenu({ card: { title: a.name, subtitle: a.subscribers ?? '', thumbs: a.banner ? [a.banner] : [], target: { Artist: a.id }, round: true, links: [] } }, x, y) });
  }, [a, at]);
  // Leaving the page gives the bar back; the page changing under it doesn't.
  useEffect(() => () => setTopHero(null), []);
  if (!a)
    return (
      <PageScroll>
        <View style={{ height: insets.top + TOP_H }} />
        <Placeholder state={view.state} rows={2} card={card} />
      </PageScroll>
    );
  const first = a.header[0];
  const topPlaylist = a.topPlaylist;
  return (
    <PageScroll hero>
      <Hero a={a} />
      <View style={{ height: 15 }} />
      {/* Subscribing at the left; shuffling, its radio and the big Play at the right. */}
      <View style={{ flexDirection: 'row', alignItems: 'center', height: 56 }}>
        {a.channel ? (
          <Pressable accessibilityRole="button" accessibilityLabel={tr(a.subscribed ? 'ui-subscribed' : 'ui-subscribe')} disabled={a.subscribing} onPress={() => act({ type: 'Subscribe', on: !a.subscribed })}>
            {({ pressed }) => (
              <View style={{ height: 36, borderRadius: 18, paddingHorizontal: 16, justifyContent: 'center', backgroundColor: a.subscribed ? t.glass(pressed ? 0.18 : 0.1) : t.light ? t.color.text : 'rgb(241,241,241)', opacity: a.subscribing ? 0.5 : pressed ? 0.85 : 1 }}>
                <Text style={[t.font('regular', 14), { color: a.subscribed ? t.color.text : t.light ? t.color.bg : '#0f0f0f' }]}>{tr(a.subscribed ? 'ui-subscribed' : 'ui-subscribe')}</Text>
              </View>
            )}
          </Pressable>
        ) : null}
        <View style={{ flex: 1 }} />
        {a.header.length ? <Tool glyph={M.SHUFFLE} label={tr('ui-shuffle')} onPress={() => act({ type: 'Shuffle', tracks: a.header })} /> : null}
        {first ? <Tool glyph={M.RADIO} label={tr('ui-radio')} onPress={() => act(a.mix ? { type: 'Mix', track: first, mix: a.mix } : { type: 'Radio', track: first })} /> : null}
        <View style={{ width: 8 }} />
        <PlayButton
          radius={28}
          playing={active === true}
          buffering={false}
          onPress={() => {
            if (active != null) act({ type: 'TogglePlay' });
            else if (a.header.length) act({ type: 'Play', tracks: a.header, index: 0 });
          }}
        />
      </View>
      <View style={{ height: 8 }} />
      <SongGrid
        title={a.topTitle}
        tracks={a.top}
        rows={4}
        onPlayAll={() => playTop(0)}
        onPick={playTop}
        more={topPlaylist ? { label: tr('nav-show-all'), onPress: () => act({ type: 'Open', target: { Playlist: topPlaylist } }) } : undefined}
      />
      {a.releases.map((r, i) => (
        <Releases key={`${r.title}-${i}`} r={r} i={i} />
      ))}
      <CardsShelf title={tr('nav-videos')} cards={a.videos} />
      {a.library.length ? (
        <>
          <CardsShelf title={tr('nav-from-library')} cards={a.library} />
          {a.librarySongs.length ? (
            <View style={{ flexDirection: 'row', gap: 10, marginTop: 8 }}>
              <Pill label={tr('ui-play')} glyph={I.PLAY} onPress={() => act({ type: 'Play', tracks: a.librarySongs, index: 0 })} />
              <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => act({ type: 'Shuffle', tracks: a.librarySongs })} />
            </View>
          ) : null}
        </>
      ) : null}
      <CardsShelf title={tr('nav-featured-on')} cards={a.playlists} />
      <CardsShelf title={tr('nav-similar-artists')} cards={a.similar} />
      {a.description || a.credit?.length ? <About text={a.description} credit={a.credit} /> : null}
    </PageScroll>
  );
}
