// An artist's page (`pages::artist`): the banner with the name over it, the buttons, top
// songs, releases (which load more as their shelf reaches its end), and the rest by kind.
import { useState } from 'react';
import { Image, Text, View, useWindowDimensions } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, tr, usePlayer, useContent, type Card, type Thumb, type Track } from '../core';
import { useTheme } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { Pill } from '../ui/controls';
import { I } from '../ui/icon';
import { CardsShelf, GUTTER, ShelfHeader, useCardWidth } from '../ui/Shelf';
import { SongRow } from '../ui/SongRow';
import { PageScroll, Placeholder } from './common';
import { PlayPill } from './Collection';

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

/** The banner, cover-fit by its top band, darkening towards the name (`pages.rs:1492-1525`). */
function Hero({ a }: { a: ArtistData }) {
  const t = useTheme();
  const { width } = useWindowDimensions();
  const w = width - 2 * GUTTER;
  const h = Math.min(380, Math.max(240, w * 0.34));
  const ratio = a.banner && a.banner.height > 0 ? a.banner.width / a.banner.height : 16 / 9;
  // The picture as wide as the hero, its top band showing.
  const imgH = w / ratio;
  const wash = t.tokens.preset.app?.header_gradient ?? [0, 0.85];
  return (
    <View style={{ width: w, height: h, borderRadius: t.corner(14), overflow: 'hidden', backgroundColor: a.banner ? t.glassPanel(0.07) : t.color.accent + '40' }}>
      {a.banner ? <Image source={{ uri: a.banner.url }} style={{ position: 'absolute', left: 0, top: 0, width: w, height: Math.max(h, imgH) }} resizeMode="cover" /> : null}
      <LinearGradient
        colors={[`rgba(0,0,0,${wash[0]})`, `rgba(0,0,0,${wash[1]})`]}
        style={{ position: 'absolute', left: 0, right: 0, top: h / 2 - 40, bottom: 0 }}
      />
      <View style={{ position: 'absolute', left: 28, right: 20, bottom: 30 }}>
        <Text numberOfLines={2} adjustsFontSizeToFit minimumFontScale={0.5} style={[t.font('bold', 58), { color: '#ffffff' }]}>
          {a.name}
        </Text>
        {a.subscribers ? <Text style={[t.font('regular', 14), { color: 'rgba(255,255,255,0.7)', marginTop: 2 }]}>{a.subscribers}</Text> : null}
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
  const a = view.data;
  if (!a)
    return (
      <PageScroll>
        <Placeholder state={view.state} rows={2} card={card} />
      </PageScroll>
    );
  const first = a.header[0];
  return (
    <PageScroll>
      <View style={{ height: 8 }} />
      <Hero a={a} />
      <View style={{ height: 18 }} />
      <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
        <PlayPill p={p} target={{ Artist: a.id }} tracks={a.header} />
        <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => a.header.length && act({ type: 'Shuffle', tracks: a.header })} />
        {first ? <Pill label={tr('ui-radio')} glyph={I.RADIO} onPress={() => act(a.mix ? { type: 'Mix', track: first, mix: a.mix } : { type: 'Radio', track: first })} /> : null}
        {a.channel ? <Pill label={tr(a.subscribed ? 'ui-subscribed' : 'ui-subscribe')} disabled={a.subscribing} onPress={() => act({ type: 'Subscribe', on: !a.subscribed })} /> : null}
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
