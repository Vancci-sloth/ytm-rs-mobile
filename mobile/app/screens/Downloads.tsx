// Library › Downloads (`pages.rs`, `LibTab::Downloads`): the kept playlists to play offline
// (`offline_playlists::draw`), the albums and playlists downloading with their progress
// and a cancel, then every song downloaded, found and sorted. What's listed is the core's
// (mobile/rust/src/content/downloads.rs).
import type { ReactNode } from 'react';
import { Pressable, ScrollView, Text, View } from 'react-native';
import { act, go, tr, type Thumb, type Track } from '../core';
import { useTheme } from '../theme';
import { Cover } from '../ui/Cover';
import { Chip, Pill } from '../ui/controls';
import { I, Icon, M, MIcon } from '../ui/icon';
import { GUTTER } from '../ui/Shelf';
import { SongRow } from '../ui/SongRow';
import { FindTools, TrackList, type SongsData } from './Collection';
import { Note } from './common';

export type DownloadsData = SongsData & {
  runs: { key: string; title: string; selection: boolean; thumbs: Thumb[]; line: string; frac: number; cancelled: boolean }[];
  kept: { id: string; title: string; author: string; thumbs: Thumb[] }[];
  open: { id: string; title: string; checking: boolean; tracks: (Track & { available: boolean })[] } | null;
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

/** A kept playlist's row: its cover, title and owner (`playlist_row`). */
function KeptRow({ p, selected }: { p: DownloadsData['kept'][number]; selected: boolean }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={p.title} accessibilityState={{ selected }} onPress={() => act({ type: 'OpenKept', id: p.id })}>
      {({ pressed }) => (
        <View style={{ height: 56, borderRadius: 10, backgroundColor: t.glass(selected ? 0.12 : pressed ? 0.1 : 0.05), flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8, marginBottom: 8 }}>
          <Cover thumbs={p.thumbs} side={40} radius={6} />
          <View style={{ flex: 1, marginLeft: 12 }}>
            <Text numberOfLines={1} style={[t.font('semibold', 14), { color: t.color.text }]}>
              {p.title}
            </Text>
            {p.author ? (
              <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim }]}>
                {p.author}
              </Text>
            ) : null}
          </View>
        </View>
      )}
    </Pressable>
  );
}

function Kept({ d }: { d: DownloadsData }) {
  const t = useTheme();
  if (!d.kept.length) return null;
  return (
    <View style={{ marginBottom: 12 }}>
      <Text style={[t.font('regular', 14), { color: t.color.textDim, marginBottom: 8 }]}>{tr('nav-kept-playlists')}</Text>
      <View style={{ flexDirection: 'row', marginBottom: 8 }}>
        <Chip label={tr('nav-all-downloads')} selected={!d.open} onPress={() => act({ type: 'OpenKept', id: null })} />
      </View>
      {d.kept.map((p) => (
        <KeptRow key={p.id} p={p} selected={d.open?.id === p.id} />
      ))}
    </View>
  );
}

/** A kept playlist open: its Play and its songs, those whose file is gone faded. */
function OpenKept({ d, head }: { d: DownloadsData; head: ReactNode }) {
  const o = d.open!;
  const can = !o.checking && o.tracks.some((s) => s.available);
  return (
    <ScrollView contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }}>
      {head}
      <Kept d={d} />
      <View style={{ flexDirection: 'row', marginBottom: 12 }}>
        <Pill label={tr(o.checking ? 'ui-loading' : 'ui-play')} glyph={I.PLAY} primary disabled={!can} onPress={() => act({ type: 'PlayKept', index: null })} />
      </View>
      {o.tracks.length ? null : <Note text={tr('nav-empty')} top={0} />}
      {o.tracks.map((s, i) =>
        s.available ? (
          <SongRow key={`${s.id}-${i}`} track={s} onPress={() => act({ type: 'PlayKept', index: i })} />
        ) : (
          <View key={`${s.id}-${i}`} style={{ opacity: 0.45 }} pointerEvents="none">
            <SongRow track={{ ...s, playsText: tr('nav-offline-track-missing') }} onPress={() => {}} />
          </View>
        ),
      )}
    </ScrollView>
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

export function Downloads({ d, head }: { d: DownloadsData; head: ReactNode }) {
  if (d.open) return <OpenKept d={d} head={head} />;
  const tracks = d.tracks;
  if (!tracks.length && !d.runs.length && !d.kept.length) return <Empty d={d} head={head} />;
  const header = (
    <View>
      {head}
      <Kept d={d} />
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
      <View style={{ height: 12 }} />
      {d.runs.map((r) => (
        <Run key={r.key} r={r} />
      ))}
      <Note text={d.note} top={4} />
      <View style={{ height: 12 }} />
    </View>
  );
  return <TrackList d={d} header={header} footer={tracks.length ? null : <Note text={d.empty} top={8} />} />;
}
