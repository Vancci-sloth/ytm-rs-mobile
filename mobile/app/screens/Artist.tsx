// An artist's page (`pages::artist`): the banner with the name over it, the buttons, top
// songs, releases (which load more as their shelf reaches its end), and the rest by kind.
import { useEffect, useState } from 'react';
import { Image, Text, View, useWindowDimensions } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, tr, usePlayer, useContent, useInsets, type Card, type Thumb, type Track } from '../core';
import { colorOf, useTheme } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { activeState } from '../ui/Card';
import { GlyphButton, Pill, RoundButton } from '../ui/controls';
import { I } from '../ui/icon';
import { CardsShelf, GUTTER, ShelfHeader, useCardWidth } from '../ui/Shelf';
import { PlayButton } from '../ui/PlayButton';
import { SongRow } from '../ui/SongRow';
import { setTopHero, TOP_H } from '../ui/TopBar';
import { PageScroll, Placeholder } from './common';

type ArtistData = {
  id: string;
  name: string;
  banner: Thumb | null;
  subscribers: string | null;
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
};

/** How tall the banner stands: most of the screen's width, as YouTube Music's. */
const heroHeight = (width: number, height: number) => Math.round(Math.min(width * 0.9, Math.max(240, height * 0.5)));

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
      <View style={{ marginTop: -64 }}>
        <Text numberOfLines={2} adjustsFontSizeToFit minimumFontScale={0.6} style={[t.font('bold', 38), { color: t.color.text, lineHeight: 44 }]}>
          {a.name}
        </Text>
        {a.subscribers ? <Text style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 4 }]}>{a.subscribers}</Text> : null}
      </View>
    </View>
  );
}

/** The About text: eight lines, and More shows the rest in place. */
function About({ text }: { text: string }) {
  const t = useTheme();
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  return (
    <View>
      <ShelfHeader title={tr('settings-about')} />
      <Text
        selectable
        numberOfLines={open ? undefined : 8}
        onTextLayout={(e) => !open && setCut(e.nativeEvent.lines.length >= 8)}
        style={[t.font('regular', 14.5), { color: t.color.textDim }]}
      >
        {text}
      </Text>
      {cut ? (
        <Text onPress={() => setOpen(!open)} style={[t.font('semibold', 14.5), { color: t.color.text, marginTop: 4 }]}>
          {tr(open ? 'player-less' : 'player-more')}
        </Text>
      ) : null}
    </View>
  );
}

export function Artist({ id }: { id: string }) {
  const t = useTheme();
  const p = usePlayer();
  const view = useContent<ArtistData>({ kind: 'Artist', id });
  const card = useCardWidth();
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const a = view.data;
  // The top bar takes the name once the one over the banner has gone under it.
  const name = a?.name;
  const at = heroHeight(width, height) - insets.top - TOP_H;
  useEffect(() => {
    if (name != null) setTopHero({ title: name, at });
    return () => setTopHero(null);
  }, [name, at]);
  if (!a)
    return (
      <PageScroll>
        <View style={{ height: insets.top + TOP_H }} />
        <Placeholder state={view.state} rows={2} card={card} />
      </PageScroll>
    );
  const first = a.header[0];
  const active = activeState(p, { Artist: a.id });
  return (
    <PageScroll hero>
      <Hero a={a} />
      <View style={{ height: 16 }} />
      {/* Subscribing and its radio at the left; shuffling and the big Play at the right. */}
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10 }}>
        {a.channel ? <Pill label={tr(a.subscribed ? 'ui-subscribed' : 'ui-subscribe')} primary={!a.subscribed} disabled={a.subscribing} onPress={() => act({ type: 'Subscribe', on: !a.subscribed })} /> : null}
        {first ? <RoundButton glyph={I.RADIO} label={tr('ui-radio')} onPress={() => act(a.mix ? { type: 'Mix', track: first, mix: a.mix } : { type: 'Radio', track: first })} /> : null}
        <View style={{ flex: 1 }} />
        {a.header.length ? <GlyphButton glyph={I.SHUFFLE} size={24} label={tr('ui-shuffle')} onPress={() => act({ type: 'Shuffle', tracks: a.header })} /> : null}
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
      {a.top.length ? (
        <ArriveGroup>
          <View style={{ height: 26 }} />
          <View style={{ flexDirection: 'row', alignItems: 'center', minHeight: 38 }}>
            <Text style={[t.font('bold', 24), { color: t.color.text, flex: 1 }]}>{a.topTitle}</Text>
            {a.topPlaylist ? <Pill label={tr('nav-show-all')} onPress={() => act({ type: 'Open', target: { Playlist: a.topPlaylist } })} /> : null}
          </View>
          <View style={{ height: 12 }} />
          {a.top.map((track, i) => (
            <Arrive key={track.id} seq={i} rise={10}>
              <SongRow track={track} onPress={() => act({ type: 'Play', tracks: a.topAll, index: i })} />
            </Arrive>
          ))}
        </ArriveGroup>
      ) : null}
      {a.releases.map((r, i) => (
        <View key={`${r.title}-${i}`}>
          <CardsShelf title={r.title} cards={r.cards} onEnd={r.load === 'ready' ? () => act({ type: 'ArtistReleases', shelf: i }) : undefined} />
          <View style={{ marginTop: 8, flexDirection: 'row' }}>
            {r.load === 'ready' ? <Pill label={tr('nav-more-releases')} onPress={() => act({ type: 'ArtistReleases', shelf: i })} /> : null}
            {r.load === 'loading' ? <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{tr('ui-loading')}</Text> : null}
            {r.load === 'failed' ? <Pill label={tr('ui-try-again')} onPress={() => act({ type: 'ArtistReleases', shelf: i })} /> : null}
          </View>
        </View>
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
      {a.description ? <About text={a.description} /> : null}
    </PageScroll>
  );
}
