// Your Recap, from the account's page (YouTube Music's "Your Recap"). YouTube keeps the
// full Recap (the year's minutes, its cards) for its own app, so the page has two parts:
// what this app has counted itself this year (mobile/rust/src/listening.rs), and what
// YouTube Music does give, its Recap playlists and what's been on repeat (`ytm::recap`).
import { useCallback } from 'react';
import { Pressable, Text, View } from 'react-native';
import { act, tr, useContent, type Card, type Track } from '../core';
import { useTheme } from '../theme';
import { Arrive, ArriveGroup } from '../ui/arrive';
import { CardsShelf, ShelfHeader, useCardWidth } from '../ui/Shelf';
import { SongRow } from '../ui/SongRow';
import { Skeleton } from '../ui/skeleton';
import { Note, PageScroll, PageTitle } from './common';
import { Shelves } from './Home';

type Stat = { value: string; label: string };
type Own = {
  title: string;
  since: number;
  locale: string;
  minutes: Stat;
  stats: Stat[];
  songs: Track[];
  artists: { name: string; id: string | null; detail: string }[];
};
type RecapData = {
  own: Own | null;
  youtube: { playlists: Card[]; shelves: Parameters<typeof Shelves>[0]['shelves'] } | null;
};

/** The day counting started, as the app's language writes a date. */
function sinceText(own: Own): string {
  const date = new Date(own.since);
  try {
    return date.toLocaleDateString(own.locale, { day: 'numeric', month: 'long', year: 'numeric' });
  } catch {
    return date.toLocaleDateString();
  }
}

/** This year's minutes, large, and the plays, songs and artists under them. */
function Totals({ own }: { own: Own }) {
  const t = useTheme();
  return (
    <View style={{ marginTop: 16, borderRadius: 16, padding: 20, backgroundColor: t.glass(0.08) }}>
      <Text style={[t.font('semibold', 14), { color: t.color.textDim }]}>{own.title}</Text>
      <Text numberOfLines={1} adjustsFontSizeToFit style={[t.font('bold', 56), { color: t.color.accent, marginTop: 8, lineHeight: 64 }]}>
        {own.minutes.value}
      </Text>
      <Text style={[t.font('medium', 16), { color: t.color.text }]}>{own.minutes.label}</Text>
      <View style={{ flexDirection: 'row', marginTop: 20, columnGap: 12 }}>
        {own.stats.map((s) => (
          <View key={s.label} style={{ flex: 1 }}>
            <Text numberOfLines={1} style={[t.font('bold', 22), { color: t.color.text }]}>
              {s.value}
            </Text>
            <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim }]}>
              {s.label}
            </Text>
          </View>
        ))}
      </View>
      <Text style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 16 }]}>{`${tr('recap-since')} ${sinceText(own)}`}</Text>
    </View>
  );
}

/** One of the year's top artists: their place, a circle with their initial, their time. */
function ArtistRow({ place, name, id, detail }: { place: number; name: string; id: string | null; detail: string }) {
  const t = useTheme();
  const open = id ? () => act({ type: 'Open', target: { Artist: id } }) : undefined;
  return (
    <Pressable
      accessibilityRole={open ? 'button' : undefined}
      accessibilityLabel={`${name}, ${detail}`}
      onPress={open}
      disabled={!open}
      android_ripple={{ color: t.glass(0.1) }}
      style={{ height: 64, flexDirection: 'row', alignItems: 'center' }}
    >
      <Text style={[t.font('bold', 16), { color: t.color.textDim, width: 28 }]}>{place}</Text>
      <View style={{ width: 48, height: 48, borderRadius: 24, alignItems: 'center', justifyContent: 'center', backgroundColor: t.glass(0.12) }}>
        <Text style={[t.font('bold', 20), { color: t.color.text }]}>{[...name][0] ?? '?'}</Text>
      </View>
      <View style={{ flex: 1, marginLeft: 16 }}>
        <Text numberOfLines={1} style={[t.font('medium', 16), { color: t.color.text }]}>
          {name}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
          {detail}
        </Text>
      </View>
    </Pressable>
  );
}

/** What this app has counted this year, or how it starts counting. */
function Counted({ own }: { own: Own | null }) {
  const t = useTheme();
  const songs = own?.songs;
  const play = useCallback((index: number) => songs && act({ type: 'Play', tracks: songs, index }), [songs]);
  if (!own) return <Note text={tr('recap-nothing-yet')} top={16} />;
  return (
    <>
      <Totals own={own} />
      {own.songs.length ? (
        <>
          <ShelfHeader title={tr('recap-top-songs')} />
          {own.songs.map((track, i) => (
            <SongRow key={track.id} track={track} at={i} onPress={play} />
          ))}
        </>
      ) : null}
      {own.artists.length ? (
        <>
          <ShelfHeader title={tr('recap-top-artists')} />
          {own.artists.map((a, i) => (
            <ArtistRow key={a.id ?? a.name} place={i + 1} {...a} />
          ))}
        </>
      ) : null}
      <Text style={[t.font('regular', 12), { color: t.color.textDim, marginTop: 12 }]}>{tr('recap-count-note')}</Text>
    </>
  );
}

export function Recap() {
  const view = useContent<RecapData>({ kind: 'Recap' });
  const card = useCardWidth();
  const d = view.data;
  const yt = d?.youtube;
  return (
    <PageScroll>
      <ArriveGroup>
        <Arrive seq={0} rise={8}>
          <PageTitle text={tr('nav-recap')} />
        </Arrive>
        <Arrive seq={1} rise={8}>
          <Counted own={d?.own ?? null} />
        </Arrive>
        <Arrive seq={2} rise={8}>
          {!view.state.signedIn ? (
            <Note text={tr('recap-sign-in')} top={24} />
          ) : yt ? (
            <>
              {yt.playlists.length ? <CardsShelf title={tr('recap-playlists')} cards={yt.playlists} /> : null}
              <Shelves shelves={yt.shelves} feed="recap" />
            </>
          ) : view.state.failed ? (
            <Note text={tr('nav-load-failed')} top={24} />
          ) : (
            <Skeleton rows={2} card={card} />
          )}
        </Arrive>
      </ArriveGroup>
    </PageScroll>
  );
}
