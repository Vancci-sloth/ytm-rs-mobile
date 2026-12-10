// Now playing (§3), as a phone shows it: the whole screen, sliding up over the player
// bar, always dark. Laid out as YouTube Music's own app has it: the artwork big, the
// title and who it's by under it at the left with the heart, a row of the song's
// actions, the seek line with its times, the transport, and at the bottom the tabs of
// its panel (Up next, Lyrics, Related, Comments). A tab picked brings the panel up from
// below as the cover glides up and shrinks beside its title; the one showing, picked
// again, takes it back down. Swiping down does too, and then closes Now playing.
// A music video takes the artwork's place (`nowplaying::video_stage`), drawn by the core,
// with the Song/Video switch in the header.
import { memo, useEffect, useMemo, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { Animated, Easing, FlatList, Pressable, ScrollView, Text, useWindowDimensions, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, go, onLyricMenu, player, setSetting, shell, tr, useAccount, useCurrent, useInsets, useMenu, usePlayer, usePlayingFrom, usePosition, useRatings, useShell, type Insets, type MenuItem, type NpTab, type Track } from '../core';
import { ForceDark, useTheme } from '../theme';
import { Stage } from '../modules/ytm-core';
import { curve, easeOut, smoothstep, useLinear } from './anim';
import { Backdrop } from './Backdrop';
import { useHeldSeek } from './Bar';
import { CommentsPanel } from './Comments';
import { Fullbleed } from './Fullbleed';
import { GlyphButton, IconButton } from './controls';
import { Cover } from './Cover';
import { glyphOf, I, Icon } from './icon';
import { openItems, openMenu } from './Menu';
import { PlayButton } from './PlayButton';
import { openPlayOn } from './PlayOn';
import { DislikeButton, Heart, RED } from './Rating';
import { RelatedPanel } from './Related';
import { Carried, DropLine, Grip, lineAt, useRowDrag } from './rowDrag';
import { ROOMY, SeekLine } from './SeekLine';
import { setVideoFull, useVideoOut, videoPip } from './VideoFull';
import { VideoPlaceholder } from './VideoPlaceholder';
import { tap, useSwipe } from './swipe';
import { fmtEnd, fmtTime } from './time';

/** Room at the sheet's sides, and at a video's: it's wider than the cover. */
const PADX = 24;
const VIDEO_PADX = 12;
const HEADER = 48;
/** The cover's side beside its title, over a panel. */
const SMALL = 56;
/** Under the cover: the actions' row, the seek line with its times, the transport and
 * the panel's tabs with their handle. */
const ACTIONS_H = 36;
const TIMES_H = 18;
const TRANSPORT_H = 72;
const HANDLE_H = 14;
export const TABS_H = 54;
/** How far the panel's content rises as it fades in, points. */
const SLIDE = 24;

/** Where everything stands with the cover alone (`a`) and over a panel (`b`). */
type Places = {
  textH: number;
  /** The cover: its side alone, and where its top left corner and its scale go. */
  side: number;
  cover: { a: [number, number]; b: [number, number]; scale: number };
  /** The video in the cover's place: its box, and where its top goes. */
  video: { x: number; w: number; h: number; a: number; b: number };
  title: { w: number; a: [number, number]; b: [number, number] };
  actions: [number, number];
  controls: [number, number];
  tabs: [number, number];
  panelH: number;
};

function places(width: number, height: number, insets: Insets, look: any, video: boolean): Places {
  const np = look.now_playing ?? {};
  const titlePx = np.title_px ?? 24;
  const artistPx = np.artist_px ?? 16;
  const textH = Math.round(titlePx * 1.3 + artistPx * 1.35);
  const w = width - 2 * PADX;
  const y0 = insets.top + 6 + HEADER + 10;
  const bottom = height - insets.bottom;
  const seekH = 2 * ROOMY + 4 + TIMES_H;
  const controlsH = seekH + 4 + TRANSPORT_H;
  // Alone: what's under the cover takes its room first, and the cover the rest.
  const under = 18 + textH + 16 + ACTIONS_H + 12 + controlsH + 10 + TABS_H;
  const room = bottom - y0 - under;
  const side = Math.max(120, Math.min(w, room, look.cover?.max_px ?? Infinity));
  const top = y0 + Math.max(0, room - side) * 0.4;
  const aTitle = top + side + 18;
  const aActions = aTitle + textH + 16;
  const aControls = aActions + ACTIONS_H + 12;
  // A video: 16:9 in the middle of the cover's square, and at the top over a panel.
  const vw = width - 2 * VIDEO_PADX;
  const vh = (vw * 9) / 16;
  // Over a panel: the cover small beside its title; a video keeps its size, the title under it.
  const bTitle: [number, number] = video ? [PADX, y0 + vh + 14] : [PADX + SMALL + 14, y0 + (SMALL - textH) / 2];
  const bControls = video ? bTitle[1] + textH + 8 : y0 + SMALL + 10;
  const bTabs = bControls + controlsH + 6;
  return {
    textH,
    side,
    cover: { a: [PADX + (w - side) / 2, top], b: [PADX, y0], scale: SMALL / side },
    video: { x: VIDEO_PADX, w: vw, h: vh, a: top + (side - vh) / 2, b: y0 },
    // The heart keeps its place at the title's right, so the title is as wide either way.
    title: { w: w - (video ? 52 : SMALL + 14), a: [PADX, aTitle], b: bTitle },
    actions: [aActions, bTitle[1] + textH + 16],
    controls: [aControls, bControls],
    tabs: [bottom - TABS_H, bTabs],
    panelH: height - bTabs,
  };
}

/** `widgets::default_chip`: the same in every theme. */
function Chip({ label, on, disabled, onPress }: { label: string; on: boolean; disabled?: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected: on, disabled }}
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => ({
        height: 34,
        paddingHorizontal: 14,
        justifyContent: 'center',
        borderRadius: Math.min(17, Math.max(4, 18 * 0.55)),
        backgroundColor: on ? '#f2f0f5' : `rgba(255,255,255,${pressed ? 0.15 : 0.09})`,
        opacity: disabled ? 0.45 : 1,
      })}
    >
      <Text style={[t.font('semibold', 13.5), { color: on ? '#0f0f0f' : '#f2f0f5' }]}>{label}</Text>
    </Pressable>
  );
}

/** A round button of the header's. */
function HeaderButton({ glyph, size, label, color, onPress }: { glyph: string; size: number; label: string; color?: string; onPress(x: number, y: number): void }) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={(e) => onPress(e.nativeEvent.pageX, e.nativeEvent.pageY)}
      hitSlop={6}
      style={({ pressed }) => ({ width: 44, height: 44, borderRadius: 22, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? 'rgba(255,255,255,0.12)' : 'transparent' })}
    >
      <Icon glyph={glyph} size={size} color={color} />
    </Pressable>
  );
}

/** "Play on" (the player bar's button on the desktop): the speakers' kind, its name saying
 * which, lit while the music goes (or is on its way) to them. Opens the menu under it. */
function PlayOnButton({ on }: { on: { glyph: string; lit: boolean; label: string } }) {
  const t = useTheme();
  const ref = useRef<ComponentRef<typeof View>>(null);
  const open = () => ref.current?.measureInWindow((x, y, w, h) => openPlayOn(x, y, w, h));
  return (
    <View ref={ref} collapsable={false}>
      <HeaderButton glyph={on.glyph} size={21} label={on.label} color={on.lit ? t.color.accent : undefined} onPress={open} />
    </View>
  );
}

/** Song or Video in the header's middle, as YouTube Music's own apps have it: one
 * switch of two halves. The choice is this play's only. */
function SongVideoSwitch({ picked }: { picked: boolean }) {
  const t = useTheme();
  const pick = (video: boolean) => video !== picked && player({ type: 'SongVideo', video });
  const half = (label: string, video: boolean) => (
    <Pressable
      accessibilityRole="button"
      accessibilityState={{ selected: video === picked }}
      onPress={() => pick(video)}
      style={{ height: 30, paddingHorizontal: 14, borderRadius: 15, justifyContent: 'center', backgroundColor: video === picked ? '#f2f0f5' : 'transparent' }}
    >
      <Text style={[t.font('semibold', 13), { color: video === picked ? '#0f0f0f' : '#f2f0f5' }]}>{label}</Text>
    </Pressable>
  );
  return (
    <View style={{ flexDirection: 'row', padding: 3, borderRadius: 18, backgroundColor: 'rgba(255,255,255,0.1)' }}>
      {half(tr('ui-song'), false)}
      {half(tr('ui-video'), true)}
    </View>
  );
}

/** What the song's actions row shows of its menu, in this order (the rest is under ⋮). */
const ACTIONS = ['AddToPlaylist', 'SaveToLibrary', 'Download', 'DeleteDownload', 'Radio', 'Share'];

function ActionPill({ glyph, label, children, onPress }: { glyph?: string | null; label: string; children?: ReactNode; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      style={({ pressed }) => ({ height: ACTIONS_H, borderRadius: ACTIONS_H / 2, paddingHorizontal: 14, flexDirection: 'row', alignItems: 'center', backgroundColor: `rgba(255,255,255,${pressed ? 0.18 : 0.1})` })}
    >
      {children ?? <Icon glyph={glyph ?? I.LINK} size={16} color="#f2f0f5" />}
      <Text numberOfLines={1} style={[t.font('semibold', 13.5), { color: '#f2f0f5', marginLeft: 8 }]}>
        {label}
      </Text>
    </Pressable>
  );
}

/** The song's actions under its title, as YouTube Music's row of them: what its menu
 * would do, a tap away. They scroll sideways. */
function Actions({ track, onScroll }: { track: Track; onScroll(): void }) {
  const ratings = useRatings();
  const items = useMenu({ track }, track.id);
  const byType = new Map<string, MenuItem & { act: { type?: string } }>();
  for (const it of items) if (!it.divider) byType.set((it.act as { type?: string }).type ?? '', it as MenuItem & { act: { type?: string } });
  const heard = ratings?.heard?.track.id === track.id ? ratings.heard : null;
  return (
    <ScrollView horizontal showsHorizontalScrollIndicator={false} onScrollBeginDrag={onScroll} contentContainerStyle={{ paddingHorizontal: PADX, gap: 8 }}>
      {ACTIONS.map((type) => {
        const it = byType.get(type);
        return it && !it.divider ? <ActionPill key={type} glyph={glyphOf(it.glyph)} label={it.label} onPress={() => act(it.act)} /> : null;
      })}
      {/* Disliking it, with the player's button on (Settings › Ratings). */}
      {ratings?.player && ratings.signedIn && heard ? (
        <View style={{ width: ACTIONS_H, height: ACTIONS_H, borderRadius: ACTIONS_H / 2, alignItems: 'center', justifyContent: 'center', backgroundColor: 'rgba(255,255,255,0.1)' }}>
          <DislikeButton disliked={heard.disliked} size={17} hit={ACTIONS_H} onPress={() => act(heard.disliked ? { type: 'RemoveDislike', id: track.id } : { type: 'Dislike', track })} />
        </View>
      ) : null}
    </ScrollView>
  );
}

/** The seek line with the time each side under it, and the transport: shuffle, previous,
 * play, next, repeat, across the sheet. */
function Controls({ onTake }: { onTake(): void }) {
  const t = useTheme();
  const state = usePlayer();
  const frame = useShell();
  const p = usePosition(!!state?.playing || frame.npOpen);
  const [shownPos, hold] = useHeldSeek(p.pos);
  const chrome = t.tokens.preset.chrome ?? {};
  const seek = (secs: number) => {
    hold(secs);
    player({ type: 'Seek', ms: Math.round(secs * 1000) });
  };
  const timeStyle = [t.font(chrome.time_weight ?? 'regular', 12.5), { color: t.color.textDim, opacity: chrome.time_alpha ?? 1 }];
  const toggleLeft = () => shell({ type: 'ToggleTimeLeft' });
  return (
    <View>
      <SeekLine roomy pos={shownPos} total={p.total} seekable onSeek={seek} onTake={onTake} />
      <View style={{ height: TIMES_H, marginTop: -6, flexDirection: 'row', justifyContent: 'space-between' }}>
        <Text style={timeStyle} onPress={toggleLeft}>
          {fmtTime(shownPos)}
        </Text>
        <Text style={timeStyle} onPress={toggleLeft}>
          {fmtEnd(shownPos, p.total, frame.timeLeft)}
        </Text>
      </View>
      <View style={{ height: TRANSPORT_H, marginTop: 10, marginHorizontal: -8, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between' }}>
        <GlyphButton glyph={I.SHUFFLE} size={22} label={tr('ui-shuffle')} dot={!!state?.shuffled} onPress={() => player({ type: 'ToggleShuffle' })} />
        <GlyphButton glyph={I.SKIP_BACK} size={30} label={tr('ui-previous')} onPress={() => player({ type: 'Prev' })} />
        <PlayButton radius={TRANSPORT_H / 2} playing={!!state?.playing} buffering={!!state?.buffering} onPress={() => player({ type: 'Toggle' })} />
        <GlyphButton glyph={I.SKIP_FORWARD} size={30} label={tr('ui-next')} onPress={() => player({ type: 'Next' })} />
        <GlyphButton glyph={state?.repeat === 'one' ? I.REPEAT_1 : I.REPEAT} size={22} label={tr('ui-repeat')} dot={!!state && state.repeat !== 'off'} onPress={() => player({ type: 'Repeat' })} />
      </View>
    </View>
  );
}

/** One of the panel's tabs: its name, lit with a line under it while it's the one up. */
function Tab({ label, on, disabled, onPress }: { label: string; on: boolean; disabled?: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="tab" accessibilityState={{ selected: on, disabled }} disabled={disabled} onPress={onPress} hitSlop={{ top: 6, bottom: 6 }} style={{ height: TABS_H - HANDLE_H, paddingHorizontal: 10, alignItems: 'center', justifyContent: 'center', opacity: disabled ? 0.35 : 1 }}>
      <Text numberOfLines={1} style={[t.font('semibold', 14), { color: on ? '#ffffff' : t.color.textDim }]}>
        {label}
      </Text>
      <View style={{ position: 'absolute', bottom: 4, width: 20, height: 3, borderRadius: 1.5, backgroundColor: on ? '#ffffff' : 'transparent' }} />
    </Pressable>
  );
}

const Row = memo(function Row({
  track,
  index,
  current,
  added,
  grip,
  lifted,
  line,
}: {
  track: Track;
  index: number;
  current: boolean;
  added?: string | null;
  /** Its grip, to drag it to another place in the queue (not the song playing). */
  grip?: ReactNode;
  lifted?: boolean;
  line?: 'top' | 'bottom' | null;
}) {
  const t = useTheme();
  const artists = track.artists.map((a) => a.name).join(', ');
  return (
    <View style={{ opacity: lifted ? 0.35 : 1 }}>
    <Pressable
      // The playing row pauses or goes on instead of starting again.
      onPress={() => player(current ? { type: 'Toggle' } : { type: 'QueueJump', index })}
      // Its menu: Play next moves it up, and Remove from queue takes it out (not the one playing).
      onLongPress={(e) => openMenu({ track, queued: current ? undefined : index, entry: index }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
      style={({ pressed }) => ({
        flexDirection: 'row',
        alignItems: 'center',
        height: 56,
        paddingHorizontal: 8,
        paddingLeft: grip ? 0 : 8,
        borderRadius: 8,
        backgroundColor: pressed || current ? t.glass(0.07) : 'transparent',
      })}
    >
      {grip}
      <Cover thumbs={track.thumbs} side={40} radius={t.tokens.radius.thumb} />
      <View style={{ flex: 1, marginLeft: 12 }}>
        <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: current ? t.color.accent : t.color.text }]}>
          {track.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim }]}>
          {/* Who added it first: in a narrow queue the end of the line is cut off. */}
          {added ? (artists ? `${added} • ${artists}` : added) : artists}
        </Text>
      </View>
      {track.duration ? <Text style={[t.font('regular', 13), { color: t.color.textDim, marginLeft: 8 }]}>{fmtTime(track.duration)}</Text> : null}
    </Pressable>
    {line ? <DropLine edge={line} /> : null}
    </View>
  );
});

function UpNext({ onScroll }: { onScroll(): void }) {
  const t = useTheme();
  const state = usePlayer();
  const account = useAccount();
  const list = useRef<FlatList<Track>>(null);
  const box = useRef<ComponentRef<typeof View>>(null);
  const index = state?.index ?? null;
  // Its songs dragged into another order by their grips, those played too, as in YouTube
  // Music's queue; not in someone else's jam (`queue_list`, `movable`).
  const queue = state?.queue ?? [];
  const drag = useRowDrag(
    { list, box },
    queue.length,
    56,
    (from, gap) => {
      if (queue[from]) act({ type: 'QueueMove', from, gap, id: queue[from].id });
    },
    onScroll,
  );
  const movable = !state?.jam?.guest;
  // Scrolled to the song playing when it changes.
  useEffect(() => {
    if (index != null && list.current) list.current.scrollToIndex({ index, animated: true, viewPosition: 0 });
  }, [index]);
  if (!state || state.queue.length === 0)
    return <Text style={[t.font('regular', 14), { color: t.color.textDim, textAlign: 'center', marginTop: 24 }]}>{tr('ui-empty-queue')}</Text>;
  return (
    <View style={{ flex: 1 }}>
      {/* Above the list, so they stay in sight however far it's scrolled. Beside what
          it's playing from, the desktop's header buttons: signed in, all of it into a
          playlist; with more than the song playing, the queue cleared. */}
      <View style={{ flexDirection: 'row', alignItems: 'flex-start' }}>
        <View style={{ flex: 1 }}>
          <PlayingFromLine />
        </View>
        {account.signedIn ? <IconButton glyph={I.LIST_PLUS} size={17} label={tr('ui-save-queue')} onPress={() => act({ type: 'SaveQueue' })} /> : null}
        {state.queue.length > (index != null ? 1 : 0) ? <IconButton glyph={I.TRASH_2} size={17} label={tr('ui-clear-queue')} onPress={() => act({ type: 'QueueClear' })} /> : null}
      </View>
      <AutoplayCheck on={state.settings?.autoplay ?? true} />
      {state.jam?.host ? <JamOrder order={state.jam.order} /> : null}
      <View ref={box} style={{ flex: 1 }}>
      <FlatList
      ref={list}
      data={state.queue}
      extraData={drag.at}
      keyExtractor={(tr, i) => `${i}:${tr.id}`}
      getItemLayout={(_, i) => ({ length: 56, offset: 56 * i, index: i })}
      initialScrollIndex={index ?? 0}
      onScrollBeginDrag={onScroll}
      scrollEnabled={drag.scrollEnabled}
      onScroll={drag.onScroll}
      scrollEventThrottle={16}
      renderItem={({ item, index: i }) => (
        <Row
          track={item}
          index={i}
          current={i === index}
          added={state.added?.[i]}
          grip={movable && i !== index ? <Grip drag={drag} row={i} height={56} /> : movable ? <View style={{ width: 32 }} /> : undefined}
          lifted={drag.at?.from === i}
          line={lineAt(drag.at, i, state.queue.length)}
        />
      )}
      />
      <Carried drag={drag} track={drag.at ? state.queue[drag.at.from] : undefined} height={56} />
      </View>
    </View>
  );
}

/** "Playing from playlist", and its name, which opens it (`shell::playing_from`). */
function PlayingFromLine() {
  const t = useTheme();
  const from = usePlayingFrom();
  if (!from) return null;
  const open = () => {
    shell({ type: 'OpenNowPlaying', open: false });
    // Liked Music is Library › Songs, where it was played from.
    if (from.liked) go({ kind: 'Library', id: 'Songs' });
    else act({ type: 'Open', target: from.target });
  };
  return (
    <View style={{ paddingHorizontal: 8, marginBottom: 8 }}>
      <Text style={[t.font('regular', 12.5), { color: t.color.textDim }]}>{from.label}</Text>
      <Text numberOfLines={1} accessibilityRole="link" onPress={open} style={[t.font('semibold', 15), { color: t.color.text, marginTop: 2 }]}>
        {from.name}
      </Text>
    </View>
  );
}

/** "Play similar songs automatically" (`shell::autoplay_toggle`): Settings › Playback's Autoplay. */
function AutoplayCheck({ on }: { on: boolean }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="checkbox"
      accessibilityState={{ checked: on }}
      accessibilityLabel={tr('ui-auto-similar')}
      onPress={() => setSetting('autoplay', !on)}
      style={{ flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8, paddingVertical: 6, marginBottom: 6 }}
    >
      {/* `widgets::checkbox`: a ring, or the accent with a tick (dark on a pale accent). */}
      <View
        style={{
          width: 20,
          height: 20,
          borderRadius: 10,
          borderWidth: on ? 0 : 1.5,
          borderColor: t.color.textDim,
          backgroundColor: on ? t.color.accent : 'transparent',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        {on ? <Icon glyph={I.CHECK} size={12} color={t.color.onAccent} /> : null}
      </View>
      <Text style={[t.font('regular', 14), { color: t.color.textDim, marginLeft: 10, flex: 1 }]}>{tr('ui-auto-similar')}</Text>
    </Pressable>
  );
}

/** Hosting a jam, above the queue (`jam::order_row`): how it's kept in order, and Shuffle once. */
function JamOrder({ order }: { order: 'added' | 'listener' }) {
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, paddingHorizontal: 8, paddingBottom: 6 }}>
      <Chip label={tr('jam-order-added')} on={order === 'added'} onPress={() => player({ type: 'JamOrder', order: 'added' })} />
      <Chip label={tr('jam-order-by-listener')} on={order === 'listener'} onPress={() => player({ type: 'JamOrder', order: 'listener' })} />
      <IconButton glyph={I.SHUFFLE} size={14} label={tr('jam-shuffle-once')} onPress={() => player({ type: 'JamShuffleOnce' })} />
    </View>
  );
}

/** The lyrics (`nowplaying::lyrics_panel`), drawn and scrolled by the core with the
 * desktop's karaoke renderer; a long press on a line pops its menu up where it was. */
function LyricsPanel({ swipeTake }: { swipeTake(): void }) {
  const at = useRef({ x: 0, y: 0 });
  useEffect(() => onLyricMenu((items) => openItems(items, at.current.x, at.current.y)), []);
  return (
    <Stage
      kind="lyrics"
      style={{ flex: 1 }}
      onTouchStart={(e) => {
        at.current = { x: e.nativeEvent.pageX, y: e.nativeEvent.pageY };
      }}
      // The lyrics scroll under the finger: it's not a swipe closing Now playing.
      onTouchMove={swipeTake}
    />
  );
}

/** A round button over a corner of the video (`corner_button`). */
function CornerButton({ glyph, label, style, onPress }: { glyph: string; label: string; style: { top?: number; bottom?: number; right: number }; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} hitSlop={6} style={({ pressed }) => [{ position: 'absolute', width: 40, height: 40, borderRadius: 20, alignItems: 'center', justifyContent: 'center', backgroundColor: t.shade(pressed ? 0.7 : 0.45) }, style]}>
      <Icon glyph={glyph} size={18} color="#ffffff" />
    </Pressable>
  );
}

/** The disc that shows a moment over the cover or the video as a tap plays or pauses it. */
function TapDisc({ playing, tapped }: { playing: boolean; tapped: Animated.Value }) {
  const t = useTheme();
  return (
    <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, alignItems: 'center', justifyContent: 'center', opacity: tapped }}>
      <View style={{ width: 76, height: 76, borderRadius: 38, backgroundColor: t.shade(0.58), alignItems: 'center', justifyContent: 'center' }}>
        <Icon glyph={playing ? I.PAUSE : I.PLAY} size={76 * 0.49} color="#ffffff" />
      </View>
    </Animated.View>
  );
}

/** The music video in the artwork's place (`video_stage`): its thumbnail until the core's
 * picture is up, a tap playing or pausing it. */
function VideoStage({ track, w, h, playing, onTap, tapped }: { track: Track; w: number; h: number; playing: boolean; onTap(): void; tapped: Animated.Value }) {
  const t = useTheme();
  const out = useVideoOut();
  const look = t.tokens.preset;
  const cover = look.cover ?? {};
  const radius = Math.min(255, Math.max(0, look.now_playing?.video_radius ?? (cover.radius_pct != null ? cover.radius_pct * h : (cover.radius ?? 3))));
  return (
    <Pressable {...tap(onTap)} accessibilityLabel={tr(playing ? 'ui-pause' : 'ui-play')} style={{ width: w, height: h, borderRadius: radius, overflow: 'hidden', backgroundColor: '#000' }}>
      <VideoPlaceholder key={track.id} track={track} w={w} h={h} />
      {/* Full screen or in a corner, the video's drawn there instead. */}
      {out.full || out.pip ? null : <Stage kind="video" pointerEvents="none" style={{ position: 'absolute', inset: 0 }} />}
      <TapDisc playing={playing} tapped={tapped} />
      {/* Picture in picture at its top right, full screen at its bottom right (shown
          while the pointer's over it on the desktop; a finger has no hover). */}
      <CornerButton glyph={I.PICTURE_IN_PICTURE} label={tr('player-pip')} style={{ top: 10, right: 10 }} onPress={videoPip} />
      <CornerButton glyph={I.EXPAND} label={tr('player-full-screen')} style={{ bottom: 10, right: 10 }} onPress={() => setVideoFull(true)} />
    </Pressable>
  );
}

function Sheet() {
  const t = useTheme();
  const frame = useShell();
  const track = useCurrent();
  const state = usePlayer();
  const ratings = useRatings();
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const look = t.tokens.preset;
  const np = look.now_playing ?? {};

  const tab: NpTab = frame.npTab;
  const video = state?.video;
  // The video on show is the song playing's (`shown_video`).
  const videoMode = !!video?.shown;
  // The panel: Up next, the lyrics (drawn by the core: `LyricsPanel`), Related or Comments.
  // With a video the lyrics don't show (they're the song's; a phone isn't wide enough
  // for them beside it): the video shows alone.
  // A song without lyrics: the tab is off and the cover shows alone (after the theme's
  // `no_lyrics.center_after`, if it waits), but the choice stays Lyrics so the next song
  // that has them shows them.
  const noLyrics = !!state?.noLyrics;
  const centerAfter = np.no_lyrics?.center_after ?? -1;
  const [waited, setWaited] = useState<string | null>(null);
  useEffect(() => {
    if (!noLyrics || centerAfter <= 0 || !track) return;
    const id = setTimeout(() => setWaited(track.id), centerAfter * 1000);
    return () => clearTimeout(id);
  }, [noLyrics, centerAfter, track]);
  const lyricsOpen = !noLyrics || (centerAfter > 0 && waited !== track?.id);
  const want = tab === 'UpNext' || (tab === 'Lyrics' && !videoMode && lyricsOpen) || tab === 'Related' || tab === 'Comments';
  // The panel going down keeps what it showed, and is let go once it's down: the
  // lyrics aren't drawn where nobody sees them.
  const [panel, setPanel] = useState<NpTab | null>(want ? tab : null);
  if (want && panel !== tab) setPanel(tab);
  const p = useLinear(want, t.durTimed(0.45), (up) => {
    if (!up) setPanel(null);
  });
  const glide = useMemo(() => curve(p, smoothstep), [p]);
  const panelVis = useMemo(
    () => (want ? curve(p, (x) => easeOut((x - 0.3) / 0.7)) : curve(p, (x) => 1 - easeOut((1 - x) / 0.45))),
    [p, want],
  );

  const pl = useMemo(() => places(width, height, insets, look, videoMode), [width, height, insets, look, videoMode]);
  const g = useMemo(() => {
    const to = (ab: [number, number]) => glide.interpolate({ inputRange: [0, 1], outputRange: ab });
    return {
      coverX: to([pl.cover.a[0], pl.cover.b[0]]),
      coverY: to([pl.cover.a[1], pl.cover.b[1]]),
      coverScale: to([1, pl.cover.scale]),
      videoY: to([pl.video.a, pl.video.b]),
      titleX: to([pl.title.a[0], pl.title.b[0]]),
      titleY: to([pl.title.a[1], pl.title.b[1]]),
      actionsY: to(pl.actions),
      controlsY: to(pl.controls),
      tabsY: to(pl.tabs),
      // The actions and the heart leave early: the title passes where they stood.
      leaving: glide.interpolate({ inputRange: [0, 0.35, 1], outputRange: [1, 0, 0] }),
    };
  }, [glide, pl]);

  const pick = (chip: NpTab) => shell({ type: 'PickNpTab', tab: chip });
  const close = () => shell({ type: 'OpenNowPlaying', open: false });
  // A swipe up brings the queue up; one down takes the panel down, then Now playing.
  const swipe = useSwipe((up) => {
    if (up) {
      if (!want) pick('UpNext');
    } else if (want) pick(tab);
    else close();
  });

  // A tap on the cover plays or pauses, the disc showing a moment as it does (`np:1335`).
  const tapped = useState(() => new Animated.Value(0))[0];
  const tapCover = () => {
    player({ type: 'Toggle' });
    tapped.setValue(1);
    Animated.timing(tapped, { toValue: 0, duration: 600, delay: 250, easing: Easing.linear, useNativeDriver: true }).start();
  };

  if (!track) return null;
  const titlePx = np.title_px ?? 24;
  const artistPx = np.artist_px ?? 16;
  const radius = Math.min(pl.side / 2, look.cover?.radius ?? 3);
  const top = insets.top + 6;
  const heard = ratings?.heard;
  const artists = track.artists.filter((a) => a.name);

  return (
    <View style={{ flex: 1, overflow: 'hidden' }} {...swipe.handlers}>
      {/* The header: close at the left, where it plays and the song's menu at the right. */}
      <View style={{ position: 'absolute', top, left: PADX - 12, right: PADX - 12, height: HEADER, flexDirection: 'row', alignItems: 'center' }}>
        <HeaderButton glyph={I.CHEVRON_DOWN} size={24} label={tr('ui-close-now-playing')} onPress={close} />
        <View style={{ flex: 1 }} />
        {state?.playOn ? <PlayOnButton on={state.playOn} /> : null}
        <HeaderButton glyph={I.ELLIPSIS_VERTICAL} size={20} label={tr('ui-more-options')} onPress={(x, y) => openMenu({ track }, x, y)} />
      </View>
      {video?.switch ? (
        <View pointerEvents="box-none" style={{ position: 'absolute', top, left: 0, right: 0, height: HEADER, alignItems: 'center', justifyContent: 'center' }}>
          <SongVideoSwitch picked={video.picked} />
        </View>
      ) : null}

      {videoMode ? (
        <Animated.View style={{ position: 'absolute', left: pl.video.x, top: 0, transform: [{ translateY: g.videoY }] }}>
          <VideoStage track={track} w={pl.video.w} h={pl.video.h} playing={!!state?.playing} onTap={tapCover} tapped={tapped} />
        </Animated.View>
      ) : (
        // Drawn at its full side and shrunk from its top left corner, beside the title.
        <Animated.View
          style={{
            position: 'absolute',
            left: 0,
            top: 0,
            width: pl.side,
            height: pl.side,
            transformOrigin: 'top left',
            transform: [{ translateX: g.coverX }, { translateY: g.coverY }, { scale: g.coverScale }],
          }}
        >
          <Pressable {...tap(tapCover)} accessibilityLabel={tr(state?.playing ? 'ui-pause' : 'ui-play')} style={{ borderRadius: radius, elevation: 18, backgroundColor: '#000' }}>
            <Cover thumbs={track.thumbs} side={pl.side} radius={radius} />
            {/* Settings › Music videos › Animated covers: the clip over the still cover,
                faded in by the core once it's moving. */}
            {video?.animatedCovers ? (
              <View pointerEvents="none" style={{ position: 'absolute', inset: 0, borderRadius: radius, overflow: 'hidden' }}>
                <Stage kind="coverClip" style={{ flex: 1 }} />
              </View>
            ) : null}
            <TapDisc playing={!!state?.playing} tapped={tapped} />
          </Pressable>
        </Animated.View>
      )}

      {/* The title and who it's by, at the left as YouTube Music has them. */}
      <Animated.View style={{ position: 'absolute', left: 0, top: 0, width: pl.title.w, height: pl.textH, transform: [{ translateX: g.titleX }, { translateY: g.titleY }] }}>
        {(np.show_title ?? true) ? (
          <>
            <Text numberOfLines={1} style={[t.font('bold', titlePx), { color: '#ffffff', lineHeight: titlePx * 1.3, opacity: np.title_alpha ?? 1 }]}>
              {track.title}
            </Text>
            <Text numberOfLines={1} style={[t.font('regular', artistPx), { color: t.color.textDim, lineHeight: artistPx * 1.35, opacity: np.artist_alpha ?? 1 }]}>
              {artists.map((a, i) => (
                <Text key={i} onPress={a.id ? () => go({ kind: 'Artist', id: a.id! }) : undefined}>
                  {a.name}
                  {i < artists.length - 1 ? ', ' : ''}
                </Text>
              ))}
            </Text>
          </>
        ) : null}
      </Animated.View>
      {/* Liking the song heard, at the title's right; over a panel the cover's there
          with the title, and only a video's title has the room. */}
      <Animated.View pointerEvents={want && !videoMode ? 'none' : 'auto'} style={{ position: 'absolute', right: PADX - 8, top: (pl.textH - 44) / 2, opacity: videoMode ? 1 : g.leaving, transform: [{ translateY: g.titleY }] }}>
        <Heart
          liked={!!heard?.liked}
          confirm={!!ratings?.confirm}
          holdMs={ratings?.holdMs ?? 600}
          size={24}
          hit={44}
          color={RED}
          fill={RED}
          label={tr(heard?.liked ? 'ui-unlike' : 'ui-like')}
          onRate={(like) => act({ type: 'Like', track: heard?.track ?? track, like })}
        />
      </Animated.View>

      <Animated.View pointerEvents={want ? 'none' : 'auto'} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: ACTIONS_H, opacity: g.leaving, transform: [{ translateY: g.actionsY }] }}>
        <Actions track={track} onScroll={swipe.take} />
      </Animated.View>

      <Animated.View style={{ position: 'absolute', left: PADX, right: PADX, top: 0, transform: [{ translateY: g.controlsY }] }}>
        <Controls onTake={swipe.take} />
      </Animated.View>

      {/* The panel: its handle and tabs stand at the bottom with the cover alone, and
          come up with what a tab shows under them. */}
      <Animated.View style={{ position: 'absolute', left: 0, right: 0, top: 0, height: pl.panelH, transform: [{ translateY: g.tabsY }] }}>
        <View pointerEvents="none" style={{ position: 'absolute', inset: 0, borderTopLeftRadius: 20, borderTopRightRadius: 20, backgroundColor: 'rgba(255,255,255,0.07)' }} />
        <Pressable accessibilityLabel={tr('ui-up-next')} onPress={() => pick(want ? tab : 'UpNext')} style={{ height: HANDLE_H, alignItems: 'center', justifyContent: 'flex-end' }}>
          <View style={{ width: 36, height: 4, borderRadius: 2, backgroundColor: 'rgba(255,255,255,0.3)' }} />
        </Pressable>
        <View accessibilityRole="tablist" style={{ height: TABS_H - HANDLE_H, flexDirection: 'row', justifyContent: 'space-around', paddingHorizontal: PADX - 14 }}>
          <Tab label={tr('ui-up-next')} on={want && tab === 'UpNext'} onPress={() => pick('UpNext')} />
          <Tab label={tr('settings-lyrics')} on={want && tab === 'Lyrics'} disabled={videoMode || noLyrics} onPress={() => pick('Lyrics')} />
          <Tab label={tr('player-related')} on={want && tab === 'Related'} onPress={() => pick('Related')} />
          {/* Only with Settings › Content › Show comments on. */}
          {frame.showComments ? <Tab label={tr('player-comments')} on={want && tab === 'Comments'} onPress={() => pick('Comments')} /> : null}
        </View>
        <Animated.View
          pointerEvents={want ? 'auto' : 'none'}
          style={{ flex: 1, paddingHorizontal: PADX - 8, paddingBottom: insets.bottom, opacity: panelVis, transform: [{ translateY: panelVis.interpolate({ inputRange: [0, 1], outputRange: [SLIDE, 0] }) }] }}
        >
          {panel === 'Lyrics' ? (
            <LyricsPanel swipeTake={swipe.take} />
          ) : panel === 'Comments' ? (
            <CommentsPanel onScroll={swipe.take} />
          ) : panel === 'Related' ? (
            <RelatedPanel onScroll={swipe.take} />
          ) : panel === 'UpNext' ? (
            <UpNext onScroll={swipe.take} />
          ) : null}
        </Animated.View>
      </Animated.View>
    </View>
  );
}

/** The sheet, `t` (eased) of the way up. It takes touches once it's all the way up. */
export function NowPlaying({ t: up, open }: { t: Animated.AnimatedInterpolation<number>; open: boolean }) {
  const { height } = useWindowDimensions();
  const [ready, setReady] = useState(false);
  const [shown, setShown] = useState(open);
  // A theme's cover filling the screen goes between the core's background and its scrim.
  const fullbleed = usePlayer()?.fullbleed != null;

  // Opening shows it at once; it hides once it's all the way down.
  if (open && !shown) setShown(true);
  useEffect(() => {
    const id = up.addListener(({ value }) => {
      setReady(value >= 0.999);
      if (value <= 0.001) setShown(false);
    });
    return () => up.removeListener(id);
  }, [up, open]);

  return (
    <Animated.View
      pointerEvents={open && ready ? 'auto' : 'none'}
      style={{ position: 'absolute', left: 0, right: 0, top: 0, height, transform: [{ translateY: up.interpolate({ inputRange: [0, 1], outputRange: [height, 0] }) }] }}
    >
      {/* A soft shadow over the page above the sheet while it moves. */}
      <LinearGradient pointerEvents="none" colors={['rgba(0,0,0,0)', 'rgba(0,0,0,0.3)']} style={{ position: 'absolute', top: -28, left: 0, right: 0, height: 28 }} />
      {shown || open ? (
        <ForceDark>
          <Backdrop nowPlaying />
          {fullbleed ? (
            <>
              <Fullbleed />
              <Stage kind="npOver" pointerEvents="none" style={{ position: 'absolute', inset: 0 }} />
            </>
          ) : null}
          <Sheet />
        </ForceDark>
      ) : null}
    </Animated.View>
  );
}
