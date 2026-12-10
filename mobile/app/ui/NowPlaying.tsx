// Now playing (§3), as a phone shows it: the whole screen, sliding up behind the player
// bar, always dark. The stacked layout a portrait window gets on the desktop
// (`nowplaying::portrait_panel`): the artwork alone in the middle, or above a panel (Up
// next) that comes up from below as the cover glides up and shrinks. A chip picks the
// panel; the one showing, picked again, leaves the artwork alone. Swiping down closes it.
// A music video takes the artwork's place (`nowplaying::video_stage`), drawn by the core,
// with the Song/Video switch under the header.
import { memo, useEffect, useMemo, useRef, useState, type ComponentRef, type ReactNode } from 'react';
import { Animated, Easing, FlatList, Pressable, ScrollView, Text, useWindowDimensions, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, go, onLyricMenu, player, setSetting, shell, tr, useAccount, useCurrent, useInsets, usePlayer, usePlayingFrom, useShell, type NpTab, type Track } from '../core';
import { ForceDark, useTheme } from '../theme';
import { Stage } from '../modules/ytm-core';
import { curve, easeOut, smoothstep, useLinear } from './anim';
import { Backdrop } from './Backdrop';
import { BAR_H } from './Bar';
import { CommentsPanel } from './Comments';
import { Fullbleed } from './Fullbleed';
import { IconButton } from './controls';
import { Cover } from './Cover';
import { I, Icon } from './icon';
import { openItems, openMenu } from './Menu';
import { openPlayOn } from './PlayOn';
import { RelatedPanel } from './Related';
import { Carried, DropLine, Grip, lineAt, useRowDrag } from './rowDrag';
import { setVideoFull, useVideoOut, videoPip } from './VideoFull';
import { VideoPlaceholder } from './VideoPlaceholder';
import { tap, useSwipe } from './swipe';
import { fmtTime } from './time';

/** Padding round the sheet's content, x and y (`np:88`). */
const PAD = [32, 20];
const HEADER = 44;
/** How far the panel slides as it fades, points (`np:671`). */
const SLIDE = 72;
/** What a phone leaves the panel under a stacked cover: the desktop keeps it 600 points
 * at least, which on a phone leaves a cover 100 points wide. A share of the height does
 * what those 600 points do in a window just tall enough to stack. */
const PANEL_SHARE = 0.55;

type Box = { x: number; y: number; w: number; h: number };
type Geometry = { cx: number; cy: number; side: number; titleY: number };

/** Where the cover and its title stand at `glide` (0: alone, 1: above the panel). */
function layout(content: Box, look: any, glide: number): Geometry & { panelTop: number; big: number } {
  const np = look.now_playing ?? {};
  const cs = look.cover ?? {};
  const titlePx = np.title_px ?? 24;
  const artistPx = np.artist_px ?? 16;
  const size = cs.size ?? 1;
  const maxPx = cs.max_px ?? Infinity;
  // The artwork alone, in the middle (`col_art`, `art_side`).
  const aloneW = Math.min(content.w, 0.9 * content.h);
  const alone: Box = { x: content.x + (content.w - aloneW) / 2, y: content.y, w: aloneW, h: content.h };
  const sideAlone = Math.min(Math.max(Math.min(alone.w * 0.82 * Math.min(1.35, Math.max(0.5, size)), alone.h - 110), 160), maxPx);
  // Stacked over the panel (`portrait_panel`).
  const textH = 22 + titlePx * 1.4 + artistPx * 1.3;
  const topPad = Math.min(48, Math.max(16, content.h * 0.03));
  const column = Math.min(content.h * 0.48, content.h - content.h * PANEL_SHARE);
  const maxH = Math.max(column - topPad - textH - 16, 100);
  const cap = Math.min(content.w * 0.82, maxH, maxPx);
  const desired = Math.min(content.w * 0.76, maxH) * Math.min(1.3, Math.max(0.65, size));
  const sidePanel = Math.max(Math.min(desired, cap), Math.min(140, cap));
  const panel: Box = { x: content.x, y: content.y + topPad, w: content.w, h: sidePanel + textH };
  const lerp = (a: number, b: number) => a + (b - a) * glide;
  const col: Box = { x: lerp(alone.x, panel.x), y: lerp(alone.y, panel.y), w: lerp(alone.w, panel.w), h: lerp(alone.h, panel.h) };
  const side = lerp(sideAlone, sidePanel);
  // `cover_column`: lower in a tall column while it's alone.
  const cy = col.y + side / 2 + Math.max(col.h - side - 110, 0) * 0.35 * (1 - glide);
  const bottom = cy + side / 2;
  const titleY = Math.min(bottom, col.y + col.h - titlePx - artistPx - 24) + 22;
  return {
    cx: col.x + col.w / 2,
    cy,
    side,
    titleY,
    panelTop: Math.min(panel.y + panel.h + 12, content.y + content.h),
    big: Math.max(sideAlone, sidePanel),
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

/** "Play on" (the player bar's button on the desktop): the speakers' kind, its name saying
 * which, lit while the music goes (or is on its way) to them. Opens the menu under it. */
function PlayOnButton({ on }: { on: { glyph: string; lit: boolean; label: string } }) {
  const t = useTheme();
  const ref = useRef<ComponentRef<typeof View>>(null);
  const open = () => ref.current?.measureInWindow((x, y, w, h) => openPlayOn(x, y, w, h));
  return (
    <Pressable ref={ref} accessibilityRole="button" accessibilityLabel={on.label} onPress={open} hitSlop={8} style={{ width: 38, height: 38, marginLeft: 6, alignItems: 'center', justifyContent: 'center' }}>
      <Icon glyph={on.glyph} size={19} color={on.lit ? t.color.accent : undefined} />
    </Pressable>
  );
}

/** The Song/Video switch's row, under the header (`song_video_switch`). */
const SWITCH_H = 48;

/** Song or Video, as YouTube Music's own apps have it: the choice is this play's only. */
function SongVideoSwitch({ picked }: { picked: boolean }) {
  const pick = (video: boolean) => video !== picked && player({ type: 'SongVideo', video });
  return (
    <View style={{ flexDirection: 'row', gap: 6, justifyContent: 'center', alignItems: 'center', height: SWITCH_H }}>
      <Chip label={tr('ui-song')} on={!picked} onPress={() => pick(false)} />
      <Chip label={tr('ui-video')} on={picked} onPress={() => pick(true)} />
    </View>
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

/** The stage the video gets in `content` (`video_stage`): with a panel (Up next,
 * Comments) it's under the video, which keeps the rest; the title's 64 points under it. */
function videoStage(content: Box, side: boolean) {
  const stageH = content.h - (side ? content.h * 0.45 : 0);
  const scale = Math.min(content.w / 16, Math.max(stageH - 64, 120) / 9);
  const w = 16 * scale;
  const h = 9 * scale;
  // In the middle of what's left over, with the title under it.
  const y = content.y + Math.max((stageH - 64 - h) / 2, 0);
  return { x: content.x + (content.w - w) / 2, y, w, h, bottom: content.y + stageH };
}

function videoPanelTop(content: Box, side: boolean) {
  return videoStage(content, side).bottom + 8;
}

/** The music video in the artwork's place: its thumbnail until the core's picture is up,
 * a tap playing or pausing it, the title under it. */
/** A round button over a corner of the video (`corner_button`). */
function CornerButton({ glyph, label, style, onPress }: { glyph: string; label: string; style: { top?: number; bottom?: number; right: number }; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} hitSlop={6} style={({ pressed }) => [{ position: 'absolute', width: 40, height: 40, borderRadius: 20, alignItems: 'center', justifyContent: 'center', backgroundColor: t.shade(pressed ? 0.7 : 0.45) }, style]}>
      <Icon glyph={glyph} size={18} color="#ffffff" />
    </Pressable>
  );
}

function VideoStage({ track, content, side, playing, onTap, tapped }: { track: Track; content: Box; side: boolean; playing: boolean; onTap(): void; tapped: Animated.Value }) {
  const t = useTheme();
  const out = useVideoOut();
  const look = t.tokens.preset;
  const np = look.now_playing ?? {};
  const v = videoStage(content, side);
  const cover = look.cover ?? {};
  const radius = Math.min(255, Math.max(0, np.video_radius ?? (cover.radius_pct != null ? cover.radius_pct * v.h : (cover.radius ?? 3))));
  const titlePx = Math.min(np.title_px ?? 24, 22);
  const artistPx = Math.min(np.artist_px ?? 16, 15);
  const align = np.title_align === 'left' ? 'flex-start' : np.title_align === 'right' ? 'flex-end' : 'center';
  const showTitle = np.show_title ?? true;
  return (
    <>
      <Pressable
        {...tap(onTap)}
        accessibilityLabel={tr(playing ? 'ui-pause' : 'ui-play')}
        style={{ position: 'absolute', left: v.x, top: v.y, width: v.w, height: v.h, borderRadius: radius, overflow: 'hidden', backgroundColor: '#000' }}
      >
        <VideoPlaceholder key={track.id} track={track} w={v.w} h={v.h} />
        {/* Full screen or in a corner, the video's drawn there instead. */}
        {out.full || out.pip ? null : <Stage kind="video" pointerEvents="none" style={{ position: 'absolute', inset: 0 }} />}
        <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, alignItems: 'center', justifyContent: 'center', opacity: tapped }}>
          <View style={{ width: 76, height: 76, borderRadius: 38, backgroundColor: t.shade(0.58), alignItems: 'center', justifyContent: 'center' }}>
            <Icon glyph={playing ? I.PAUSE : I.PLAY} size={76 * 0.49} color="#ffffff" />
          </View>
        </Animated.View>
        {/* Picture in picture at its top right, full screen at its bottom right (shown
            while the pointer's over it on the desktop; a finger has no hover). */}
        <CornerButton glyph={I.PICTURE_IN_PICTURE} label={tr('player-pip')} style={{ top: 10, right: 10 }} onPress={videoPip} />
        <CornerButton glyph={I.EXPAND} label={tr('player-full-screen')} style={{ bottom: 10, right: 10 }} onPress={() => setVideoFull(true)} />
      </Pressable>
      {showTitle ? (
        <View style={{ position: 'absolute', left: v.x, width: v.w, top: v.y + v.h + 12, alignItems: align }}>
          <Text numberOfLines={1} style={[t.font('bold', titlePx), { color: '#ffffff' }]}>
            {track.title}
          </Text>
          <Text numberOfLines={1} style={[t.font('regular', artistPx), { color: t.color.textDim, marginTop: titlePx * 0.4 }]}>
            {track.artists.map((a, i) => (
              <Text key={i} onPress={a.id ? () => go({ kind: 'Artist', id: a.id! }) : undefined}>
                {a.name}
                {i < track.artists.length - 1 ? ', ' : ''}
              </Text>
            ))}
          </Text>
        </View>
      ) : null}
    </>
  );
}

function Sheet({ swipeTake }: { swipeTake(): void }) {
  const t = useTheme();
  const frame = useShell();
  const track = useCurrent();
  const state = usePlayer();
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
  // A song without lyrics: the chip is off and the cover shows alone (after the theme's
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
  const p = useLinear(want, t.durTimed(0.6));
  const glide = useMemo(() => curve(p, smoothstep), [p]);
  const panelVis = useMemo(
    () => (want ? curve(p, (x) => easeOut((x - 0.3) / 0.7)) : curve(p, (x) => 1 - easeOut((1 - x) / 0.45))),
    [p, want],
  );

  const switchH = video?.switch ? SWITCH_H : 0;
  const top = insets.top + PAD[1];
  const contentTop = top + HEADER + 12 + switchH;
  const content: Box = { x: PAD[0], y: contentTop, w: width - 2 * PAD[0], h: height - insets.bottom - BAR_H - PAD[1] - contentTop };
  const g = useMemo(() => {
    const at = (gl: number) => layout(content, look, gl);
    const ends = at(1);
    const samples = Array.from({ length: 25 }, (_, i) => i / 24);
    const of = (f: (x: Geometry) => number) => glide.interpolate({ inputRange: samples, outputRange: samples.map((s) => f(at(s))) });
    return {
      big: ends.big,
      panelTop: ends.panelTop,
      cx: of((x) => x.cx),
      cy: of((x) => x.cy),
      scale: of((x) => x.side / ends.big),
      titleY: of((x) => x.titleY),
    };
    // The geometry follows the window and the theme.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [glide, width, height, insets.top, insets.bottom, look, switchH]);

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
  const radius = Math.min(g.big / 2, look.cover?.radius ?? 3);
  const pick = (chip: NpTab) => shell({ type: 'PickNpTab', tab: chip });

  return (
    <View style={{ flex: 1 }}>
      {/* The header: close on the left, the panel's chips on the right. */}
      <View style={{ position: 'absolute', top, left: PAD[0] - 8, right: PAD[0], height: HEADER, flexDirection: 'row', alignItems: 'center' }}>
        <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-close-now-playing')} onPress={() => shell({ type: 'OpenNowPlaying', open: false })} hitSlop={8} style={{ width: 38, height: 38, alignItems: 'center', justifyContent: 'center' }}>
          <Icon glyph={I.CHEVRON_DOWN} size={22} />
        </Pressable>
        {state?.playOn ? <PlayOnButton on={state.playOn} /> : null}
        <View style={{ flex: 1 }} />
        {/* Four chips may not fit beside the close button: they scroll then. */}
        <ScrollView horizontal showsHorizontalScrollIndicator={false} style={{ flexGrow: 0, flexShrink: 1 }} contentContainerStyle={{ flexDirection: 'row', gap: 8 }}>
          <Chip label={tr('settings-lyrics')} on={tab === 'Lyrics' && !videoMode && !noLyrics} disabled={videoMode || noLyrics} onPress={() => pick('Lyrics')} />
          <Chip label={tr('ui-up-next')} on={tab === 'UpNext'} onPress={() => pick('UpNext')} />
          <Chip label={tr('player-related')} on={tab === 'Related'} onPress={() => pick('Related')} />
          {/* Only with Settings › Content › Show comments on. */}
          {frame.showComments ? <Chip label={tr('player-comments')} on={tab === 'Comments'} onPress={() => pick('Comments')} /> : null}
        </ScrollView>
      </View>

      {video?.switch ? (
        <View style={{ position: 'absolute', left: 0, right: 0, top: top + HEADER + 6 }}>
          <SongVideoSwitch picked={video.picked} />
        </View>
      ) : null}

      {videoMode ? (
        <VideoStage track={track} content={content} side={want} playing={!!state?.playing} onTap={tapCover} tapped={tapped} />
      ) : (
      <>
      <Animated.View
        style={{
          position: 'absolute',
          left: 0,
          top: 0,
          width: g.big,
          height: g.big,
          transform: [{ translateX: Animated.subtract(g.cx, g.big / 2) }, { translateY: Animated.subtract(g.cy, g.big / 2) }, { scale: g.scale }],
        }}
      >
        <Pressable {...tap(tapCover)} accessibilityLabel={tr(state?.playing ? 'ui-pause' : 'ui-play')} style={{ borderRadius: radius, elevation: 18, backgroundColor: '#000' }}>
          <Cover thumbs={track.thumbs} side={g.big} radius={radius} />
          {/* Settings › Music videos › Animated covers: the clip over the still cover,
              faded in by the core once it's moving. */}
          {video?.animatedCovers ? (
            <View pointerEvents="none" style={{ position: 'absolute', inset: 0, borderRadius: radius, overflow: 'hidden' }}>
              <Stage kind="coverClip" style={{ flex: 1 }} />
            </View>
          ) : null}
          <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, alignItems: 'center', justifyContent: 'center', opacity: tapped }}>
            <View style={{ width: 76, height: 76, borderRadius: 38, backgroundColor: t.shade(0.58), alignItems: 'center', justifyContent: 'center' }}>
              <Icon glyph={state?.playing ? I.PAUSE : I.PLAY} size={76 * 0.49} color="#ffffff" />
            </View>
          </Animated.View>
        </Pressable>
      </Animated.View>

      <Animated.View style={{ position: 'absolute', left: content.x, width: content.w, top: 0, transform: [{ translateY: g.titleY }], alignItems: 'center' }}>
        <Text numberOfLines={1} style={[t.font('bold', titlePx), { color: '#ffffff', opacity: np.title_alpha ?? 1, maxWidth: g.big }]}>
          {track.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', artistPx), { color: t.color.textDim, opacity: np.artist_alpha ?? 1, marginTop: titlePx * 0.4, maxWidth: g.big }]}>
          {track.artists.map((a, i) => (
            <Text key={i} onPress={a.id ? () => go({ kind: 'Artist', id: a.id! }) : undefined}>
              {a.name}
              {i < track.artists.length - 1 ? ', ' : ''}
            </Text>
          ))}
        </Text>
      </Animated.View>
      </>
      )}

      {/* The panel, rising 72 points as it fades in, clipped at its top. */}
      <View pointerEvents={want ? 'auto' : 'none'} style={{ position: 'absolute', left: content.x - 8, right: content.x - 8, top: videoMode ? videoPanelTop(content, want) : g.panelTop, bottom: insets.bottom + BAR_H + PAD[1], overflow: 'hidden' }}>
        <Animated.View style={{ flex: 1, opacity: panelVis, transform: [{ translateY: panelVis.interpolate({ inputRange: [0, 1], outputRange: [SLIDE, 0] }) }] }}>
          {tab === 'Lyrics' ? (
            <LyricsPanel swipeTake={swipeTake} />
          ) : tab === 'Comments' ? (
            <CommentsPanel onScroll={swipeTake} />
          ) : tab === 'Related' ? (
            <RelatedPanel onScroll={swipeTake} />
          ) : (
            <UpNext onScroll={swipeTake} />
          )}
        </Animated.View>
      </View>
    </View>
  );
}

/** The sheet, `t` (eased) of the way up. It takes touches once it's all the way up. */
export function NowPlaying({ t: up, open }: { t: Animated.AnimatedInterpolation<number>; open: boolean }) {
  const { height } = useWindowDimensions();
  const [ready, setReady] = useState(false);
  const [shown, setShown] = useState(open);
  const close = () => shell({ type: 'OpenNowPlaying', open: false });
  const swipe = useSwipe((upward) => !upward && close());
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
      {...swipe.handlers}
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
          <Sheet swipeTake={swipe.take} />
        </ForceDark>
      ) : null}
    </Animated.View>
  );
}
