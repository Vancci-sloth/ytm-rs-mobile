// Now playing (§3), as a phone shows it: the whole screen, sliding up over the player
// bar, always dark. Laid out as YouTube Music's own app has it, to its measures: the
// header (close, Song/Video, where it plays, the menu), the artwork big, the title and
// who it's by under it at the left, a row of the song's actions (like and dislike, the
// lyrics, comments, save, share, download, radio), the seek line with its times, the
// transport, and at the bottom the handle of its queue. The queue, the lyrics, related or
// the comments come up from below as a panel while the artwork grows to the screen's
// width behind the title; a swipe down takes the panel back down, then closes Now playing.
// A music video takes the artwork's place (`nowplaying::video_stage`), drawn by the core.
import { memo, useCallback, useEffect, useMemo, useRef, useState, type ComponentRef } from 'react';
import { ActivityIndicator, Animated, BackHandler, Easing, FlatList, Pressable, ScrollView, Text, processColor, useWindowDimensions, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { act, go, menuOf, onLyricMenu, player, setSetting, shell, tr, useAccount, useCurrent, useInsets, useMenu, usePlayer, usePlayerOf, usePlayingFrom, useRatings, useShell, type Insets, type MenuItem, type NpTab, type Track } from '../core';
import { colorOf, css, ForceDark, lerpColor, useTheme, withAlpha } from '../theme';
import { SongTime, Stage } from '../modules/ytm-core';
import { curve, easeOut, smoothstep, useLinear } from './anim';
import { Backdrop } from './Backdrop';
import { useLinePosition } from './Bar';
import { CommentsPanel } from './Comments';
import { Fullbleed } from './Fullbleed';
import { IconButton } from './controls';
import { Cover } from './Cover';
import { I, Icon, M, MIcon } from './icon';
import { LyricsOptionsButton } from './Lyrics';
import { openItems, openMenu } from './Menu';
import { openPlayOn } from './PlayOn';
import { RelatedPanel } from './Related';
import { Carried, dragWindow, DropLine, Grip, lineAt, useRowDrag, type GripCalls } from './rowDrag';
import { Equalizer, PickMark } from './SongRow';
import { ROOMY, SeekLine } from './SeekLine';
import { SkeletonRows } from './skeleton';
import { setVideoFull, useVideoOut, videoPip } from './VideoFull';
import { VideoPlaceholder } from './VideoPlaceholder';
import { tap, useSwipe } from './swipe';
import { fmtTime } from './time';

/** Room at the sheet's sides, and at a video's: it's wider than the cover. */
const PADX = 20;
const VIDEO_PADX = 12;
const HEADER = 48;
/** Under the cover: the actions' row, the seek line with its times, the transport and
 * the queue's handle with its name. */
const ACTIONS_H = 36;
const TIMES_H = 18;
/** Room for each of the times, hours of them in big text too. */
const TIME_W = 88;
const TRANSPORT_H = 72;
const HANDLE_H = 24;
export const TABS_H = 84;
/** A row of the queue. */
const QUEUE_ROW = 64;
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

function places(width: number, height: number, insets: Insets, look: any, video: boolean, line: number): Places {
  const np = look.now_playing ?? {};
  const titlePx = np.title_px ?? 24;
  const artistPx = np.artist_px ?? 16;
  // The title's line and the artist's, as the face sets them (`Theme.font`).
  const textH = Math.round(titlePx * line) + Math.round(artistPx * line);
  const w = width - 2 * PADX;
  const y0 = insets.top + HEADER;
  const bottom = height - insets.bottom;
  // The seek line takes ROOMY above and below it for a finger; its times, then the transport.
  const seekH = 2 * ROOMY + 2 + TIMES_H - 4;
  const controlsH = seekH + TRANSPORT_H;
  // Alone, as YouTube Music spaces them: the cover 35 under the header, the title 43
  // under it, the actions 24 on, the seek line 33 on, and 24 over the queue's handle.
  // What's under the cover takes its room first, and the cover the rest.
  const under = 43 + textH + 24 + ACTIONS_H + 21 + controlsH + 24 + TABS_H;
  const room = bottom - y0 - under;
  const side = Math.max(120, Math.min(w, room - 12, look.cover?.max_px ?? Infinity));
  const top = y0 + Math.min(35, Math.max(12, room - side)) + Math.max(0, room - side - 35) * 0.4;
  const aTitle = top + side + 43;
  const aActions = aTitle + textH + 24;
  const aControls = aActions + ACTIONS_H + 21;
  // A video: 16:9 in the middle of the cover's square, and at the top over a panel.
  const vw = width - 2 * VIDEO_PADX;
  const vh = (vw * 9) / 16;
  // Over a panel the cover grows to the screen's width from its very top, the title over
  // its foot; a video keeps its size, the title under it.
  const bTitle: [number, number] = video ? [PADX, y0 + 10 + vh + 14] : [PADX, width - 75];
  const bControls = bTitle[1] + textH + (video ? 8 : 17);
  const bTabs = bControls + controlsH + 15;
  return {
    textH,
    side,
    cover: { a: [PADX + (w - side) / 2, top], b: [0, 0], scale: width / side },
    video: { x: VIDEO_PADX, w: vw, h: vh, a: top + (side - vh) / 2, b: y0 + 10 },
    title: { w, a: [PADX, aTitle], b: bTitle },
    actions: [aActions, bTitle[1] + textH + 16],
    controls: [aControls, bControls],
    tabs: [bottom - TABS_H, bTabs],
    panelH: height - bTabs,
  };
}

/** Now playing's flat colours, as YouTube Music tints it: the cover's colour, darkened,
 * darker still at the bottom. */
function tintOf(accent: string | undefined): [string, string] {
  const c = colorOf(accent || '#3a3a3a');
  const black = [0, 0, 0, 255] as const;
  return [css(lerpColor(c, black, 0.62)), css(lerpColor(c, black, 0.84))];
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

/** A button of the header's: 48 points square, a Material icon. */
function HeaderButton({ glyph, size, label, color, filled = true, onPress }: { glyph: string; size: number; label: string; color?: string; filled?: boolean; onPress(x: number, y: number): void }) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={(e) => onPress(e.nativeEvent.pageX, e.nativeEvent.pageY)}
      style={({ pressed }) => ({ width: 48, height: 48, borderRadius: 24, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? 'rgba(255,255,255,0.12)' : 'transparent' })}
    >
      <MIcon glyph={glyph} size={size} color={color ?? '#ffffff'} filled={filled} />
    </Pressable>
  );
}

/** "Play on" (the player bar's button on the desktop), lit while the music goes (or is on
 * its way) to other speakers. Opens the menu under it. */
function PlayOnButton({ on }: { on: { glyph: string; lit: boolean; label: string } }) {
  const t = useTheme();
  const ref = useRef<ComponentRef<typeof View>>(null);
  const open = () => ref.current?.measureInWindow((x, y, w, h) => openPlayOn(x, y, w, h));
  return (
    <View ref={ref} collapsable={false}>
      <HeaderButton glyph={on.lit ? M.CAST_CONNECTED : M.CAST} size={24} filled={on.lit} label={on.label} color={on.lit ? t.color.accent : undefined} onPress={open} />
    </View>
  );
}

/** Song or Video in the header's middle, as YouTube Music's own app has it: one switch
 * of two halves, headphones and a screen. The choice is this play's only. */
function SongVideoSwitch({ picked }: { picked: boolean }) {
  const pick = (video: boolean) => video !== picked && player({ type: 'SongVideo', video });
  const half = (glyph: string, label: string, video: boolean) => (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ selected: video === picked }}
      onPress={() => pick(video)}
      // Drawn anew as it's filled: a view that was clear and then gets a fill shows it without its corners.
      key={`${video}${video === picked}`}
      style={{ width: 44, height: 32, borderRadius: 16, alignItems: 'center', justifyContent: 'center', backgroundColor: video === picked ? 'rgba(255,255,255,0.2)' : 'transparent' }}
    >
      <MIcon glyph={glyph} size={20} color="#ffffff" filled={video === picked} />
    </Pressable>
  );
  return (
    <View style={{ flexDirection: 'row', width: 96, height: 36, padding: 2, justifyContent: 'space-between', borderRadius: 18, backgroundColor: 'rgba(0,0,0,0.3)' }}>
      {half(M.HEADPHONES, tr('ui-song'), false)}
      {half(M.VIDEO, tr('ui-video'), true)}
    </View>
  );
}

const pick = (tab: NpTab) => shell({ type: 'PickNpTab', tab });
const close = () => shell({ type: 'OpenNowPlaying', open: false });

/** What the song's actions row shows of its menu, in this order (the rest is under ⋮),
 * and the icon each has there. */
const ACTIONS: [string, string][] = [
  ['AddToPlaylist', M.PLAYLIST_ADD],
  ['Share', M.SHARE],
  ['Download', M.DOWNLOAD],
  ['DeleteDownload', M.DOWNLOAD_DONE],
  ['Radio', M.RADIO],
  ['SaveToLibrary', M.LIBRARY_ADD],
];

/** One of the actions: 36 tall and round, an icon and its name. */
function ActionPill({ glyph, label, on, disabled, onPress }: { glyph: string; label: string; on?: boolean; disabled?: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={{ selected: !!on, disabled: !!disabled }}
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => ({ height: ACTIONS_H, borderRadius: ACTIONS_H / 2, paddingLeft: 13, paddingRight: 15, flexDirection: 'row', alignItems: 'center', backgroundColor: `rgba(255,255,255,${pressed ? 0.2 : 0.1})`, opacity: disabled ? 0.4 : 1 })}
    >
      <MIcon glyph={glyph} size={24} color="#ffffff" filled={!!on} />
      <Text numberOfLines={1} style={[t.font('medium', 14), { color: '#ffffff', marginLeft: 6 }]}>
        {label}
      </Text>
    </Pressable>
  );
}

/** Like and dislike in one pill, a line between them: the thumb filled once it's given.
 * With Safe likes on, a like is taken away by holding it. */
function Thumbs({ track }: { track: Track }) {
  const ratings = useRatings();
  const heard = ratings?.heard;
  const liked = !!heard?.liked;
  const guarded = liked && !!ratings?.confirm;
  const rate = (like: boolean) => act({ type: 'Like', track: heard?.track ?? track, like });
  const dislikes = !!ratings?.player && ratings.signedIn && !!heard;
  const side = { height: ACTIONS_H, alignItems: 'center' as const, justifyContent: 'center' as const };
  return (
    <View style={{ height: ACTIONS_H, borderRadius: ACTIONS_H / 2, flexDirection: 'row', alignItems: 'center', backgroundColor: 'rgba(255,255,255,0.1)' }}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={tr(liked ? 'ui-unlike' : 'ui-like')}
        accessibilityState={{ selected: liked }}
        onPress={() => !guarded && rate(!liked)}
        onLongPress={() => guarded && rate(false)}
        delayLongPress={ratings?.holdMs ?? 600}
        style={({ pressed }) => [side, { paddingLeft: 16, paddingRight: dislikes ? 14 : 16, opacity: pressed ? 0.6 : 1 }]}
      >
        <MIcon glyph={M.THUMB_UP} size={24} color="#ffffff" filled={liked} />
      </Pressable>
      {dislikes && heard ? (
        <>
          <View style={{ width: 1, height: 20, backgroundColor: 'rgba(255,255,255,0.2)' }} />
          <Pressable
            accessibilityRole="button"
            accessibilityLabel={tr(heard.disliked ? 'ui-remove-dislike' : 'ui-dislike-song')}
            accessibilityState={{ selected: heard.disliked }}
            onPress={() => act(heard.disliked ? { type: 'RemoveDislike', id: heard.track.id } : { type: 'Dislike', track: heard.track })}
            style={({ pressed }) => [side, { paddingLeft: 14, paddingRight: 16, opacity: pressed ? 0.6 : 1 }]}
          >
            <MIcon glyph={M.THUMB_DOWN} size={24} color="#ffffff" filled={heard.disliked} />
          </Pressable>
        </>
      ) : null}
    </View>
  );
}

/** The song's actions under its title, as YouTube Music's row of them: its rating, the
 * panels (lyrics, comments, related) and what its menu would do, a tap away. They
 * scroll sideways. */
const Actions = memo(function Actions({ track, lyrics, comments, onScroll }: { track: Track; lyrics: boolean; comments: boolean; onScroll(): void }) {
  const items = useMenu({ track }, track.id);
  const byType = new Map<string, MenuItem & { act: { type?: string } }>();
  for (const it of items) if (!it.divider) byType.set((it.act as { type?: string }).type ?? '', it as MenuItem & { act: { type?: string } });
  return (
    <ScrollView horizontal showsHorizontalScrollIndicator={false} overScrollMode="never" onScrollBeginDrag={onScroll} contentContainerStyle={{ paddingHorizontal: PADX, gap: 8 }}>
      <Thumbs track={track} />
      <ActionPill glyph={M.LYRICS} label={tr('settings-lyrics')} disabled={!lyrics} onPress={() => pick('Lyrics')} />
      {/* Only with Settings › Content › Show comments on. */}
      {comments ? <ActionPill glyph={M.COMMENT} label={tr('player-comments')} onPress={() => pick('Comments')} /> : null}
      {ACTIONS.map(([type, glyph]) => {
        const it = byType.get(type);
        return it && !it.divider ? <ActionPill key={type} glyph={glyph} label={it.label} on={type === 'DeleteDownload'} onPress={() => act(it.act)} /> : null;
      })}
      <ActionPill glyph={M.QUEUE_MUSIC} label={tr('player-related')} onPress={() => pick('Related')} />
    </ScrollView>
  );
});

/** A button of the transport's: a Material icon in a 56-point square; `dot`: the
 * accent's dot under one that's on. */
const Transport = memo(function Transport({ glyph, size, label, dot, onPress }: { glyph: string; size: number; label: string; dot?: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={dot == null ? undefined : { selected: dot }}
      onPress={onPress}
      style={({ pressed }) => ({ width: 56, height: 56, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
    >
      <MIcon glyph={glyph} size={size} color="#ffffff" filled />
      {dot ? <View style={{ position: 'absolute', bottom: 6, width: 4, height: 4, borderRadius: 2, backgroundColor: t.color.accent }} /> : null}
    </Pressable>
  );
});

const toggleLeft = () => shell({ type: 'ToggleTimeLeft' });
const toggleShuffle = () => player({ type: 'ToggleShuffle' });
const previous = () => player({ type: 'Prev' });
const toggle = () => player({ type: 'Toggle' });
const next = () => player({ type: 'Next' });
const repeatNext = () => player({ type: 'Repeat' });

/** The seek line with the time each side under it. They go with the song by themselves
 * (SongViews.kt): a time written here would have the whole page laid out anew each second. */
function Seek({ onTake }: { onTake(): void }) {
  const t = useTheme();
  const state = usePlayer();
  const { timeLeft } = useShell();
  const guest = !!state?.jam?.guest;
  // Still while paused, but for a jam's guest: the host can move the song then, untold.
  const { pos, total, follows, held, hold } = useLinePosition(!!state?.playing || guest, state?.abLoop != null);
  const chrome = t.tokens.preset.chrome ?? {};
  const seek = (secs: number) => {
    hold(secs);
    player({ type: 'Seek', ms: Math.round(secs * 1000) });
  };
  const font = t.font(chrome.time_weight ?? 'regular', 12);
  const time = (atEnd: boolean) => (
    <Pressable onPress={toggleLeft} style={{ width: TIME_W, height: font.lineHeight, opacity: chrome.time_alpha ?? 1 }}>
      <SongTime
        style={{ flex: 1 }}
        color={processColor(t.color.textDim)!}
        follows={follows}
        held={held ?? -1}
        atEnd={atEnd}
        left={timeLeft}
        family={font.fontFamily}
        weight={Number(font.fontWeight) || 400}
        size={font.fontSize!}
      />
    </Pressable>
  );
  // Not for a jam's guest: what plays is the host's.
  const holdAt = (secs: number, x: number, y: number) => {
    const rows = menuOf({ player: 'loop', secs });
    if (rows.length) openItems(rows, x, y);
  };
  return (
    <View>
      {/* Held, it offers an A-B loop from or to there (`ab_loop::loop_menu`). */}
      <SeekLine roomy pos={pos} total={total} follows={follows} held={held != null} seekable onSeek={seek} onTake={onTake} loop={state?.abLoop} onHold={guest ? undefined : holdAt} />
      <View style={{ height: TIMES_H, marginTop: -4, flexDirection: 'row', justifyContent: 'space-between' }}>
        {time(false)}
        {time(true)}
      </View>
    </View>
  );
}

/** The transport: shuffle, previous, play, next, repeat, across the sheet. As YouTube Music
 * places them: shuffle and repeat at the edges, previous and next nearer the play disc
 * than to them. */
function TransportRow() {
  const shuffled = usePlayerOf((p) => !!p?.shuffled);
  const playing = usePlayerOf((p) => !!p?.playing);
  const buffering = usePlayerOf((p) => !!p?.buffering);
  const repeat = usePlayerOf((p) => p?.repeat ?? 'off');
  return (
    <View style={{ height: TRANSPORT_H, marginHorizontal: 4 - PADX, flexDirection: 'row', alignItems: 'center' }}>
      <Transport glyph={M.SHUFFLE} size={30} label={tr('ui-shuffle')} dot={shuffled} onPress={toggleShuffle} />
      <View style={{ flex: 26 }} />
      <Transport glyph={M.PREVIOUS} size={48} label={tr('ui-previous')} onPress={previous} />
      <View style={{ flex: 38 }} />
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={tr(playing ? 'ui-pause' : 'ui-play')}
        onPress={toggle}
        style={({ pressed }) => ({ width: TRANSPORT_H, height: TRANSPORT_H, borderRadius: TRANSPORT_H / 2, alignItems: 'center', justifyContent: 'center', backgroundColor: '#ffffff', transform: [{ scale: pressed ? 0.94 : 1 }] })}
      >
        {buffering ? <ActivityIndicator size={30} color="#0f0f0f" /> : <MIcon glyph={playing ? M.PAUSE : M.PLAY} size={playing ? 44 : 52} color="#0f0f0f" filled />}
      </Pressable>
      <View style={{ flex: 38 }} />
      <Transport glyph={M.NEXT} size={48} label={tr('ui-next')} onPress={next} />
      <View style={{ flex: 26 }} />
      <Transport glyph={repeat === 'one' ? M.REPEAT_ONE : M.REPEAT} size={28} label={tr('ui-repeat')} dot={repeat !== 'off'} onPress={repeatNext} />
    </View>
  );
}

const Controls = memo(function Controls({ onTake }: { onTake(): void }) {
  return (
    <View>
      <Seek onTake={onTake} />
      <TransportRow />
    </View>
  );
});

const Row = memo(function Row({
  track,
  index,
  current,
  playing,
  added,
  grip,
  lifted,
  line,
  picked,
}: {
  track: Track;
  index: number;
  current: boolean;
  playing: boolean;
  added?: string | null;
  /** The queue's drag, where its rows can be moved: each has a grip, but the song playing. */
  grip?: GripCalls;
  lifted?: boolean;
  line?: 'top' | 'bottom' | null;
  /** Picking songs out of the queue: whether this one is (undefined: not picking). */
  picked?: boolean;
}) {
  const t = useTheme();
  const artists = track.artists.map((a) => a.name).join(', ');
  const picking = picked != null;
  return (
    <View style={{ opacity: lifted ? 0.35 : 1 }}>
    <Pressable
      // Picking, a tap picks it, the playing row like the rest; otherwise the playing row
      // pauses or goes on instead of starting again.
      onPress={() => (picking ? act({ type: 'QueuePick', row: index }) : player(current ? { type: 'Toggle' } : { type: 'QueueJump', index }))}
      // Its menu: Play next moves it up, and Remove from queue takes it out (not the one playing).
      onLongPress={(e) => openMenu({ track, queued: current ? undefined : index, entry: index }, e.nativeEvent.pageX, e.nativeEvent.pageY)}
      accessibilityState={picking ? { checked: picked } : undefined}
      style={({ pressed }) => ({
        flexDirection: 'row',
        alignItems: 'center',
        height: QUEUE_ROW,
        paddingLeft: 16,
        paddingRight: grip ? 0 : 16,
        backgroundColor: picked ? css(withAlpha(colorOf(t.color.accent), 0.14 + 0.06 * (pressed ? 1 : 0))) : pressed ? t.glass(0.07) : 'transparent',
      })}
    >
      {picked != null ? <PickMark on={picked} /> : null}
      <View>
        <Cover thumbs={track.thumbs} side={48} radius={t.tokens.radius.thumb} />
        {current ? (
          <View style={{ position: 'absolute', inset: 0, borderRadius: t.tokens.radius.thumb, backgroundColor: t.shade(0.5), alignItems: 'center', justifyContent: 'center' }}>
            <Equalizer side={22} playing={playing} color="#ffffff" />
          </View>
        ) : null}
      </View>
      <View style={{ flex: 1, marginLeft: 16 }}>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text }]}>
          {track.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim }]}>
          {/* Who added it first: in a narrow queue the end of the line is cut off. */}
          {[added, artists, track.duration ? fmtTime(track.duration) : null].filter(Boolean).join(' • ')}
        </Text>
      </View>
      {!grip ? null : current ? <View style={{ width: 56 }} /> : <Grip drag={grip} row={index} height={QUEUE_ROW} wide />}
    </Pressable>
    {line ? <DropLine edge={line} /> : null}
    </View>
  );
});

const NO_QUEUE: Track[] = [];
const queueKey = (track: Track, i: number) => `${i}:${track.id}`;
const queueLayout = (_: unknown, i: number) => ({ length: QUEUE_ROW, offset: QUEUE_ROW * i, index: i });
/** How many screens of the queue are kept drawn, the one on show in the middle: the rows of
 * a long queue, each with its cover, are most of what Now playing draws. */
const QUEUE_WINDOW = 7;

const UpNext = memo(function UpNext({ onScroll }: { onScroll(): void }) {
  const t = useTheme();
  const state = usePlayer();
  const account = useAccount();
  const list = useRef<FlatList<Track>>(null);
  const box = useRef<ComponentRef<typeof View>>(null);
  const index = state?.index ?? null;
  // Its songs dragged into another order by their grips, those played too, as in YouTube
  // Music's queue; not in someone else's jam (`queue_list`, `movable`).
  const queue = state?.queue ?? NO_QUEUE;
  const drag = useRowDrag(
    { list, box },
    queue.length,
    QUEUE_ROW,
    (from, gap) => {
      if (queue[from]) act({ type: 'QueueMove', from, gap, id: queue[from].id });
    },
    onScroll,
  );
  // Picking songs out of it to act on together (`shell::pick_bar`): nothing moves meanwhile.
  const picks = state?.picks ?? null;
  const picked = useMemo(() => (picks ? new Set(picks.rows) : null), [picks]);
  const movable = !state?.jam?.guest && !picks;
  const { at, grip } = drag;
  const added = state?.added;
  const playing = !!state?.playing;
  const row = useCallback(
    ({ item, index: i }: { item: Track; index: number }) => (
      <Row
        track={item}
        index={i}
        current={i === index}
        // Only the song playing shows it: the others aren't drawn again as it pauses.
        playing={i === index && playing}
        added={added?.[i]}
        grip={movable ? grip : undefined}
        lifted={at?.from === i}
        line={lineAt(at, i, queue.length)}
        picked={picked ? picked.has(i) : undefined}
      />
    ),
    [index, playing, added, movable, grip, at, queue.length, picked],
  );
  const { width } = useWindowDimensions();
  // Scrolled by hand to its end, more songs like its last one are asked for (`Player::more`);
  // not when it gets there by itself, following the song playing.
  const dragged = useRef(false);
  // When it last asked: the core is told once as the end comes, not at every step of the scroll.
  const asked = useRef(0);
  // Scrolled to the song playing when it changes.
  useEffect(() => {
    dragged.current = false;
    if (index != null && list.current) list.current.scrollToIndex({ index, animated: true, viewPosition: 0 });
  }, [index]);
  if (!state || state.queue.length === 0)
    return <Text style={[t.font('regular', 14), { color: t.color.textDim, textAlign: 'center', marginTop: 24 }]}>{tr('ui-empty-queue')}</Text>;
  return (
    <View style={{ flex: 1 }}>
      {/* Above the list, so they stay in sight however far it's scrolled. Beside what
          it's playing from, the desktop's header buttons: signed in, all of it into a
          playlist; with more than the song playing, the queue cleared. */}
      <View style={{ flexDirection: 'row', alignItems: 'center', paddingLeft: 16, paddingRight: 11, height: 34, marginBottom: 18 }}>
        <View style={{ flex: 1 }}>
          <PlayingFromLine />
        </View>
        {/* Select, then Done while picking, when Save queue and Clear queue stand down so
            neither reads as working on just the picks. */}
        <IconButton glyph={I.LIST_CHECKS} size={24} label={tr(picks ? 'ui-done' : 'ui-select')} onPress={() => act({ type: 'QueueSelect', on: !picks })} />
        {account.signedIn && !picks ? <IconButton glyph={I.LIST_PLUS} size={24} label={tr('ui-save-queue')} onPress={() => act({ type: 'SaveQueue' })} /> : null}
        {state.queue.length > (index != null ? 1 : 0) && !picks ? <IconButton glyph={I.TRASH_2} size={24} label={tr('ui-clear-queue')} onPress={() => act({ type: 'QueueClear' })} /> : null}
      </View>
      <AutoplayCheck on={state.settings?.autoplay ?? true} />
      {state.jam?.host ? <JamOrder order={state.jam.order} /> : null}
      <View ref={box} style={{ flex: 1 }}>
      <FlatList
      ref={list}
      data={state.queue}
      keyExtractor={queueKey}
      getItemLayout={queueLayout}
      initialScrollIndex={index ?? 0}
      windowSize={dragWindow(at, QUEUE_WINDOW)}
      onScrollBeginDrag={() => {
        dragged.current = true;
        onScroll();
      }}
      scrollEnabled={drag.scrollEnabled}
      onScroll={(e) => {
        drag.onScroll(e);
        const n = e.nativeEvent;
        if (dragged.current && !state.moreComing && n.contentSize.height - (n.contentOffset.y + n.layoutMeasurement.height) < 2 * QUEUE_ROW && Date.now() - asked.current > 1000) {
          asked.current = Date.now();
          act({ type: 'QueueMore' });
        }
      }}
      scrollEventThrottle={16}
      ListFooterComponent={state.moreComing ? <SkeletonRows n={2} width={width} /> : undefined}
      // Room under the last song for the pick bar, so it scrolls clear of the bar.
      contentContainerStyle={picks ? { paddingBottom: 72 } : undefined}
      renderItem={row}
      />
      <Carried drag={drag} track={drag.at ? state.queue[drag.at.from] : undefined} height={QUEUE_ROW} />
      {picks ? <PickBar picks={picks} all={picks.rows.length === state.queue.length} /> : null}
      </View>
    </View>
  );
});

/** While picking songs out of the queue: what to do with the picks, afloat over the foot
 * of the list as a list's selection bar is (`shell::pick_bar`). Back ends the picking. */
function PickBar({ picks, all }: { picks: { rows: number[]; label: string }; all: boolean }) {
  const t = useTheme();
  const c = t.color;
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      act({ type: 'QueueSelect', on: false });
      return true;
    });
    return () => sub.remove();
  }, []);
  const any = picks.rows.length > 0;
  return (
    <View pointerEvents="box-none" style={{ position: 'absolute', left: 16, right: 16, bottom: 14, alignItems: 'center' }}>
      <View
        style={{
          maxWidth: '100%',
          flexDirection: 'row',
          alignItems: 'center',
          backgroundColor: c.menuSolid,
          borderRadius: t.tokens.radius.menu,
          paddingLeft: 16,
          paddingRight: 4,
          paddingVertical: 4,
          elevation: 12,
          shadowColor: '#000',
          shadowOpacity: 0.45,
          shadowRadius: 24,
          shadowOffset: { width: 0, height: 8 },
        }}
      >
        <Text numberOfLines={1} style={[t.font('semibold', 14), { color: c.text, flexShrink: 1, marginRight: 6 }]}>
          {picks.label}
        </Text>
        {any ? (
          <>
            <IconButton glyph={I.LIST_PLUS} size={18} color={c.text} label={tr('ui-add-playlist')} onPress={() => act({ type: 'QueuePicksDo', what: 'add' })} />
            <IconButton glyph={I.TRASH_2} size={18} color={c.text} label={tr('ui-remove-queue')} onPress={() => act({ type: 'QueuePicksDo', what: 'remove' })} />
          </>
        ) : null}
        <IconButton glyph={I.LIST_CHECKS} size={18} color={c.text} label={tr(all ? 'ui-select-none' : 'ui-select-all')} onPress={() => act({ type: 'QueuePickAll' })} />
        <IconButton glyph={I.X} size={18} color={c.text} label={tr('ui-done-selecting')} onPress={() => act({ type: 'QueueSelect', on: false })} />
      </View>
    </View>
  );
}

/** "Playing from playlist", and its name, which opens it (`shell::playing_from`). */
function PlayingFromLine() {
  const t = useTheme();
  const from = usePlayingFrom();
  // Nothing it's playing from: the queue's own name, as its handle says.
  if (!from)
    return (
      <Text numberOfLines={1} style={[t.font('bold', 20), { color: t.color.text }]}>
        {tr('ui-up-next')}
      </Text>
    );
  const open = () => {
    shell({ type: 'OpenNowPlaying', open: false });
    // Liked Music is Library › Songs, where it was played from.
    if (from.liked) go({ kind: 'Library', id: 'Songs' });
    else act({ type: 'Open', target: from.target });
  };
  return (
    <Text numberOfLines={1} accessibilityRole="link" accessibilityLabel={`${from.label} ${from.name}`} onPress={open} style={[t.font('bold', 20), { color: t.color.text }]}>
      {from.name}
    </Text>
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
      style={{ flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16, paddingVertical: 6, marginBottom: 16 }}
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
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, paddingHorizontal: 16, paddingBottom: 6 }}>
      <Chip label={tr('jam-order-added')} on={order === 'added'} onPress={() => player({ type: 'JamOrder', order: 'added' })} />
      <Chip label={tr('jam-order-by-listener')} on={order === 'listener'} onPress={() => player({ type: 'JamOrder', order: 'listener' })} />
      <IconButton glyph={I.SHUFFLE} size={14} label={tr('jam-shuffle-once')} onPress={() => player({ type: 'JamShuffleOnce' })} />
    </View>
  );
}

/** The lyrics (`nowplaying::lyrics_panel`), drawn and scrolled by the core with the
 * desktop's karaoke renderer; a long press on a line pops its menu up where it was. */
const LyricsPanel = memo(function LyricsPanel({ swipeTake }: { swipeTake(): void }) {
  const at = useRef({ x: 0, y: 0 });
  // A theme's cover filling the screen is under them, drawn by the app.
  const fullbleed = usePlayerOf((p) => p?.fullbleed != null);
  useEffect(() => onLyricMenu((items) => openItems(items, at.current.x, at.current.y)), []);
  return (
    <View style={{ flex: 1 }}>
      <Stage
        kind="lyrics"
        inWindow={fullbleed}
        style={{ flex: 1 }}
        onTouchStart={(e) => {
          at.current = { x: e.nativeEvent.pageX, y: e.nativeEvent.pageY };
        }}
        // The lyrics scroll under the finger: it's not a swipe closing Now playing.
        onTouchMove={swipeTake}
      />
      {/* The lyrics' options (`lyric_options`): their source, translation, romanization,
          this song's timing, Search lyrics. */}
      <LyricsOptionsButton />
    </View>
  );
});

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
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const look = t.tokens.preset;
  const np = look.now_playing ?? {};

  const from = usePlayingFromName();
  // Where the cover fades to over a panel: the page's own colour there.
  const fade = useMemo(() => {
    const c = colorOf(tintOf(state?.cover?.accent)[0]);
    return [css([c[0], c[1], c[2], 0]), css(c)] as const;
  }, [state?.cover?.accent]);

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

  const line = t.tokens.font.ui.lineHeight;
  const pl = useMemo(() => places(width, height, insets, look, videoMode, line), [width, height, insets, look, videoMode, line]);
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
  const top = insets.top;
  const artists = track.artists.filter((a) => a.name);
  const album = track.album?.id;

  return (
    <View style={{ flex: 1, overflow: 'hidden' }} {...swipe.handlers}>
      {videoMode ? (
        <Animated.View style={{ position: 'absolute', left: pl.video.x, top: 0, transform: [{ translateY: g.videoY }] }}>
          <VideoStage track={track} w={pl.video.w} h={pl.video.h} playing={!!state?.playing} onTap={tapCover} tapped={tapped} />
        </Animated.View>
      ) : (
        // Drawn at its full side and grown from its top left corner to the screen's width.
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
          <Pressable {...tap(tapCover)} accessibilityLabel={tr(state?.playing ? 'ui-pause' : 'ui-play')} style={{ borderRadius: radius, backgroundColor: '#000' }}>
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
          {/* Over a panel it's the page's top: darker under the header, and fading into
              the page's colour under the title. */}
          <Animated.View pointerEvents="none" style={{ position: 'absolute', left: -1, right: -1, top: -1, bottom: -1, opacity: glide }}>
            <LinearGradient colors={['rgba(0,0,0,0.55)', 'rgba(0,0,0,0)']} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: '30%' }} />
            <LinearGradient colors={[fade[0], fade[1]]} style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: '62%' }} />
          </Animated.View>
        </Animated.View>
      )}

      {/* The header: close at the left, where it plays and the song's menu at the right. */}
      <View style={{ position: 'absolute', top, left: 8, right: 8, height: HEADER, flexDirection: 'row', alignItems: 'center' }}>
        <HeaderButton glyph={M.DOWN} size={30} label={tr('ui-close-now-playing')} onPress={close} />
        <View style={{ flex: 1 }} />
        {state?.playOn ? <PlayOnButton on={state.playOn} /> : null}
        {/* The song heard (the song version a music video stands in for), with what the
            player does for it: the sleep timer, Speed and effects, the video's quality. */}
        <HeaderButton glyph={M.MORE_VERT} size={24} label={tr('ui-more-options')} onPress={(x, y) => openMenu({ track: state?.playingAs ?? track, player: true, lyrics: !videoMode }, x, y)} />
      </View>
      {video?.switch ? (
        <View pointerEvents="box-none" style={{ position: 'absolute', top, left: 0, right: 0, height: HEADER, alignItems: 'center', justifyContent: 'center' }}>
          <SongVideoSwitch picked={video.picked} />
        </View>
      ) : null}

      {/* The title and who it's by, at the left as YouTube Music has them; the title
          opens the song's album. */}
      <Animated.View style={{ position: 'absolute', left: 0, top: 0, width: pl.title.w, height: pl.textH, transform: [{ translateX: g.titleX }, { translateY: g.titleY }] }}>
        {(np.show_title ?? true) ? (
          <>
            <Pressable disabled={!album} onPress={() => album && (close(), go({ kind: 'Album', id: album }))} style={{ flexDirection: 'row', alignItems: 'center' }}>
              <Text numberOfLines={1} style={[t.font('bold', titlePx), { color: '#ffffff', opacity: np.title_alpha ?? 1, flexShrink: 1 }]}>
                {track.title}
              </Text>
              {album ? <MIcon glyph={M.RIGHT} size={24} color="rgba(255,255,255,0.8)" filled style={{ marginLeft: 6 }} /> : null}
            </Pressable>
            <Text numberOfLines={1} style={[t.font('regular', artistPx), { color: t.color.textDim, opacity: np.artist_alpha ?? 1 }]}>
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

      <Animated.View pointerEvents={want ? 'none' : 'auto'} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: ACTIONS_H, opacity: g.leaving, transform: [{ translateY: g.actionsY }] }}>
        <Actions track={track} lyrics={!videoMode && !noLyrics} comments={!!frame.showComments} onScroll={swipe.take} />
      </Animated.View>

      <Animated.View style={{ position: 'absolute', left: PADX, right: PADX, top: 0, transform: [{ translateY: g.controlsY }] }}>
        <Controls onTake={swipe.take} />
      </Animated.View>

      {/* The panel: its handle and what's playing from stand at the bottom with the
          cover alone, and come up with what's picked under the handle. */}
      <Animated.View style={{ position: 'absolute', left: 0, right: 0, top: 0, height: pl.panelH, transform: [{ translateY: g.tabsY }] }}>
        <Pressable accessibilityLabel={tr('ui-up-next')} onPress={() => pick(want ? tab : 'UpNext')} style={{ height: HANDLE_H, alignItems: 'center', paddingTop: 8 }}>
          <View style={{ width: 40, height: 4, borderRadius: 2, backgroundColor: 'rgba(255,255,255,0.3)' }} />
        </Pressable>
        {/* The queue's name under the handle, as YouTube Music's sheet at rest. */}
        <Animated.View pointerEvents={want ? 'none' : 'auto'} style={{ position: 'absolute', left: 0, right: 0, top: HANDLE_H, height: TABS_H - HANDLE_H, opacity: g.leaving }}>
          <Pressable accessibilityRole="button" onPress={() => pick('UpNext')} style={{ flex: 1, alignItems: 'center', paddingTop: 6, paddingHorizontal: PADX }}>
            <Text numberOfLines={1} style={[t.font('regular', 14), { color: '#ffffff' }]}>
              {from ?? tr('ui-up-next')}
            </Text>
          </Pressable>
        </Animated.View>
        <Animated.View
          pointerEvents={want ? 'auto' : 'none'}
          style={{ flex: 1, paddingBottom: insets.bottom, opacity: panelVis, transform: [{ translateY: panelVis.interpolate({ inputRange: [0, 1], outputRange: [SLIDE, 0] }) }] }}
        >
          {panel === 'Lyrics' ? (
            <View style={{ flex: 1, paddingHorizontal: PADX - 8 }}>
              <LyricsPanel swipeTake={swipe.take} />
            </View>
          ) : panel === 'Comments' ? (
            <View style={{ flex: 1, paddingHorizontal: PADX - 8 }}>
              <CommentsPanel onScroll={swipe.take} />
            </View>
          ) : panel === 'Related' ? (
            <View style={{ flex: 1, paddingHorizontal: PADX - 4 }}>
              <RelatedPanel onScroll={swipe.take} />
            </View>
          ) : panel === 'UpNext' ? (
            <UpNext onScroll={swipe.take} />
          ) : null}
        </Animated.View>
      </Animated.View>
    </View>
  );
}

/** The name of what's playing (a playlist, an album, a radio), for the sheet's handle. */
function usePlayingFromName(): string | null {
  return usePlayingFrom()?.name ?? null;
}

/** Now playing's background: a theme whose Now playing is flat (a colour, or the cover's
 * as a soft gradient) has it as YouTube Music does, the cover's colour, dark, down the
 * whole sheet. The rest have the desktop's. */
function Under() {
  const mode = useTheme().tokens.preset.background?.mode;
  const accent = usePlayerOf((p) => p?.cover?.accent);
  const tint = useMemo(() => tintOf(accent), [accent]);
  if (mode !== 'accent_gradient' && mode !== 'solid') return <Backdrop nowPlaying />;
  // On a stage too, for the lyrics to go over it on theirs: this one's there at once.
  return (
    <>
      <LinearGradient pointerEvents="none" colors={tint} style={{ position: 'absolute', inset: 0 }} />
      <Backdrop nowPlaying tint={tint} />
    </>
  );
}

/** The sheet, `t` (eased) of the way up. It takes touches once it's all the way up. */
export const NowPlaying = memo(function NowPlaying({ t: up, open }: { t: Animated.AnimatedInterpolation<number>; open: boolean }) {
  const { height } = useWindowDimensions();
  const [ready, setReady] = useState(false);
  const [shown, setShown] = useState(open);
  // A theme's cover filling the screen goes between the core's background and its scrim.
  const fullbleed = usePlayerOf((p) => p?.fullbleed != null);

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
          <Under />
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
});
