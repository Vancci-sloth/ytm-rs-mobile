// Library › Downloads (`pages.rs`, `LibTab::Downloads`): playlists, not loose songs. The
// Downloads playlist, made by itself of every song downloaded, then the kept playlists to
// play offline (`offline_playlists::draw`), and the albums and playlists downloading with
// their progress and a cancel. One open shows its songs, and Back closes it. What's
// listed is the core's (mobile/rust/src/content/downloads.rs).
import { memo, useEffect, useMemo, type ReactNode } from 'react';
import { BackHandler, FlatList, Pressable, Text, View } from 'react-native';
import { act, go, tr, type Thumb, type Track } from '../core';
import { useTheme } from '../theme';
import { Cover } from '../ui/Cover';
import { Pill, TOUCH_DELAY } from '../ui/controls';
import { I, Icon, M, MIcon } from '../ui/icon';
import { GUTTER } from '../ui/Shelf';
import { SongRow } from '../ui/SongRow';
import { FindTools, TrackList, type SongsData } from './Collection';
import { Note } from './common';

/** The Downloads playlist's card (`downloads_entry`): the covers of its first albums. */
export type AutoPlaylist = { title: string; line: string; covers: Thumb[][] };

type KeptList = { id: string; title: string; author: string; thumbs: Thumb[] };
type KeptTrack = Track & { available: boolean };

export type DownloadsData = SongsData & {
  auto: AutoPlaylist | null;
  /** The Downloads playlist is open: its songs show. */
  songsOpen: boolean;
  runs: { key: string; title: string; selection: boolean; thumbs: Thumb[]; line: string; frac: number; cancelled: boolean }[];
  kept: KeptList[];
  open: { id: string; title: string; checking: boolean; tracks: KeptTrack[] } | null;
  note: string;
  empty: string;
};

/** A run of many songs: its cover, name, how far it's got, and its cancel (`download_run`). */
function Run({ r }: { r: DownloadsData['runs'][number] }) {
  const t = useTheme();
  return (
    <View style={{ height: 64, borderRadius: 10, backgroundColor: t.glass(0.04), flexDirection: 'row', alignItems: 'center', paddingHorizontal: 10, marginBottom: 8 }}>
      {r.selection ? (
        <View style={{ width: 44, height: 44, borderRadius: 6, backgroundColor: t.glassPanel(0.1), alignItems: 'center', justifyContent: 'center' }}>
          <Icon glyph={I.DOWNLOAD} size={18} color={t.color.textDim} />
        </View>
      ) : (
        <View style={{ width: 44, height: 44 }}>
          <Cover thumbs={r.thumbs} side={44} radius={6} />
          {/* The veil recedes from the bottom as it goes (`download_veil`). */}
          <View style={{ position: 'absolute', left: 0, right: 0, top: 0, height: 44 * (1 - r.frac), borderRadius: 6, backgroundColor: t.shade(0.5) }} />
        </View>
      )}
      <View style={{ flex: 1, marginLeft: 12, marginRight: 8 }}>
        <Text numberOfLines={1} style={[t.font('semibold', 14), { color: t.color.text }]}>
          {r.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 12.5), { color: t.color.textDim, marginTop: 1 }]}>
          {r.line}
        </Text>
        <View style={{ height: 4, borderRadius: 2, backgroundColor: t.glass(0.1), marginTop: 6, overflow: 'hidden' }}>
          <View style={{ width: `${Math.round(r.frac * 100)}%`, height: 4, borderRadius: 2, backgroundColor: t.color.accent }} />
        </View>
      </View>
      {r.cancelled ? null : (
        <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-cancel-download')} onPress={() => act({ type: 'CancelDownload', key: r.key })} hitSlop={6} style={({ pressed }) => ({ width: 32, height: 32, borderRadius: 16, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}>
          <Icon glyph={I.X} size={16} color={t.color.textDim} />
        </Pressable>
      )}
    </View>
  );
}

/** Four covers in a square, two by two, as a playlist's; fewer than four: the first. */
export function Mosaic({ covers, side, radius }: { covers: Thumb[][]; side: number; radius: number }) {
  const t = useTheme();
  if (covers.length < 4) return covers.length ? <Cover thumbs={covers[0]} side={side} radius={radius} /> : <View style={{ width: side, height: side, borderRadius: radius, backgroundColor: t.glass(0.07) }} />;
  const half = side / 2;
  return (
    <View style={{ width: side, height: side, borderRadius: radius, overflow: 'hidden', flexDirection: 'row', flexWrap: 'wrap' }}>
      {covers.slice(0, 4).map((c, i) => (
        <Cover key={i} thumbs={c} side={half} radius={0} />
      ))}
    </View>
  );
}

/** A playlist's row as Library lists them: 72 tall, a 56-point cover, its name and what it is. */
function ListRow({ cover, title, line, onPress }: { cover: ReactNode; title: string; line: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={title} onPress={onPress} unstable_pressDelay={TOUCH_DELAY} android_ripple={{ color: t.glass(0.1) }} style={{ height: 72, flexDirection: 'row', alignItems: 'center' }}>
      {cover}
      <View style={{ flex: 1, marginLeft: 16 }}>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text }]}>
          {title}
        </Text>
        {line ? (
          <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
            {line}
          </Text>
        ) : null}
      </View>
    </Pressable>
  );
}

/** A kept playlist, to open. */
const KeptRow = memo(function KeptRow({ p }: { p: KeptList }) {
  const t = useTheme();
  return <ListRow cover={<Cover thumbs={p.thumbs} side={56} radius={t.tokens.radius.thumb} />} title={p.title} line={p.author} onPress={() => act({ type: 'OpenKept', id: p.id })} />;
});
const keptKey = (p: KeptList) => p.id;
const keptRow = ({ item }: { item: KeptList }) => <KeptRow p={item} />;

/** The Downloads playlist and the kept ones, to pick from, then what's downloading. */
function Lists({ d, head }: { d: DownloadsData; head: ReactNode }) {
  const t = useTheme();
  return (
    <FlatList
      data={d.kept}
      keyExtractor={keptKey}
      renderItem={keptRow}
      initialNumToRender={12}
      windowSize={11}
      contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }}
      ListHeaderComponent={
        <>
          {head}
          {d.auto ? <ListRow cover={<Mosaic covers={d.auto.covers} side={56} radius={t.tokens.radius.thumb} />} title={d.auto.title} line={d.auto.line} onPress={() => act({ type: 'OpenKept', id: DOWNLOADS })} /> : null}
          {d.kept.length ? <Text style={[t.font('regular', 14), { color: t.color.textDim, marginTop: 16, marginBottom: 4 }]}>{tr('nav-kept-playlists')}</Text> : null}
        </>
      }
      ListFooterComponent={
        <>
          <View style={{ height: 12 }} />
          {d.runs.map((r) => (
            <Run key={r.key} r={r} />
          ))}
          <Note text={d.note} top={4} />
        </>
      }
    />
  );
}

/** Over an open list: the way back to the lists, and its name. */
function OpenHead({ title }: { title: string }) {
  const t = useTheme();
  return (
    <View style={{ height: 56, marginLeft: -GUTTER, flexDirection: 'row', alignItems: 'center' }}>
      <Pressable accessibilityRole="button" accessibilityLabel={tr('nav-back')} onPress={() => act({ type: 'OpenKept', id: null })} style={({ pressed }) => ({ width: 56, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
        <MIcon glyph={M.BACK} size={24} />
      </Pressable>
      <Text numberOfLines={1} style={[t.font('bold', 22), { color: t.color.text, flex: 1 }]}>
        {title}
      </Text>
    </View>
  );
}

const playKept = (index: number) => act({ type: 'PlayKept', index });
const nothing = () => {};

/** A kept playlist's song; one whose file is gone is faded, says so and can't be tapped. */
function KeptSong({ s, at }: { s: KeptTrack; at: number }) {
  // Made once, for the row to stay as it is while the song does.
  const gone = useMemo(() => (s.available ? null : { ...s, playsText: tr('nav-offline-track-missing') }), [s]);
  if (!gone) return <SongRow track={s} at={at} onPress={playKept} />;
  return (
    <View style={{ opacity: 0.45 }} pointerEvents="none">
      <SongRow track={gone} onPress={nothing} />
    </View>
  );
}
const songKey = (s: KeptTrack, i: number) => `${s.id}-${i}`;
const songRow = ({ item, index }: { item: KeptTrack; index: number }) => <KeptSong s={item} at={index} />;

/** A kept playlist open: its Play and its songs, those whose file is gone faded. */
function OpenKept({ d, head }: { d: DownloadsData; head: ReactNode }) {
  const o = d.open!;
  const can = !o.checking && o.tracks.some((s) => s.available);
  return (
    <FlatList
      data={o.tracks}
      keyExtractor={songKey}
      renderItem={songRow}
      initialNumToRender={14}
      windowSize={11}
      contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }}
      ListHeaderComponent={
        <>
          {head}
          <OpenHead title={o.title} />
          <View style={{ flexDirection: 'row', marginBottom: 12 }}>
            <Pill label={tr(o.checking ? 'ui-loading' : 'ui-play')} glyph={I.PLAY} primary disabled={!can} onPress={() => act({ type: 'PlayKept', index: null })} />
          </View>
          {o.tracks.length ? null : <Note text={tr('nav-empty')} top={0} />}
        </>
      }
    />
  );
}

/** Nothing downloaded: a tick, how to download, and the way to Search, in the middle of
 * the page as YouTube Music's. */
function Empty({ d, head }: { d: DownloadsData; head: ReactNode }) {
  const t = useTheme();
  return (
    <View style={{ flex: 1 }}>
      <View style={{ paddingHorizontal: GUTTER }}>{head}</View>
      <View style={{ flex: 1, alignItems: 'center', justifyContent: 'center', paddingHorizontal: 32, paddingTop: 16 }}>
        <View style={{ width: 44, height: 44, borderRadius: 22, backgroundColor: t.color.textDim, alignItems: 'center', justifyContent: 'center' }}>
          <MIcon glyph={M.CHECK} size={30} color={t.color.bg} />
        </View>
        <Text style={[t.font('regular', 14), { color: t.color.textDim, lineHeight: 20, textAlign: 'center', marginTop: 20 }]}>{d.empty}</Text>
        <Pressable
          accessibilityRole="button"
          onPress={() => go({ kind: 'Search', id: '' })}
          style={({ pressed }) => ({ height: 36, borderRadius: 18, paddingHorizontal: 16, marginTop: 32, justifyContent: 'center', backgroundColor: t.color.text, opacity: pressed ? 0.85 : 1 })}
        >
          <Text style={[t.font('regular', 14), { color: t.color.bg }]}>{tr('nav-find-music')}</Text>
        </Pressable>
      </View>
    </View>
  );
}

/** The Downloads playlist's id as the list open (`ALL_DOWNLOADS`). */
export const DOWNLOADS = 'downloads';

/** The Downloads playlist open: Play and Shuffle, find and sort, then every song. */
function AllSongs({ d, head }: { d: DownloadsData; head: ReactNode }) {
  const tracks = d.tracks;
  const header = (
    <View>
      {head}
      <OpenHead title={d.auto?.title ?? tr('settings-downloads')} />
      {tracks.length ? (
        <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 10 }}>
          <Pill
            label={tr('ui-play')}
            glyph={I.PLAY}
            primary
            onPress={() => (d.sorted ? act({ type: 'PlayFound', tracks: d.sorted.map((i) => tracks[i]), index: 0 }) : act({ type: 'Play', tracks, index: 0 }))}
          />
          <Pill label={tr('ui-shuffle')} glyph={I.SHUFFLE} onPress={() => act({ type: 'Shuffle', tracks })} />
        </View>
      ) : null}
      {tracks.length ? <FindTools d={d} /> : null}
      <Note text={d.note} top={12} />
      <View style={{ height: 12 }} />
    </View>
  );
  return <TrackList d={d} header={header} footer={tracks.length ? null : <Note text={d.empty} top={8} />} />;
}

export function Downloads({ d, head }: { d: DownloadsData; head: ReactNode }) {
  const open = !!d.open || d.songsOpen;
  // Back closes the list open, before it leaves the page.
  useEffect(() => {
    if (!open) return;
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      act({ type: 'OpenKept', id: null });
      return true;
    });
    return () => sub.remove();
  }, [open]);
  if (d.open) return <OpenKept d={d} head={head} />;
  if (d.songsOpen) return <AllSongs d={d} head={head} />;
  if (!d.auto && !d.runs.length && !d.kept.length) return <Empty d={d} head={head} />;
  return <Lists d={d} head={head} />;
}
