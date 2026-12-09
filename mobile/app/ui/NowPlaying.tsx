// Now playing (§3), as a phone shows it: the whole screen, sliding up behind the player
// bar, always dark. The stacked layout a portrait window gets on the desktop
// (`nowplaying::portrait_panel`): the artwork alone in the middle, or above a panel (Up
// next) that comes up from below as the cover glides up and shrinks. A chip picks the
// panel; the one showing, picked again, leaves the artwork alone. Swiping down closes it.
import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { Animated, Easing, FlatList, Pressable, ScrollView, Text, useWindowDimensions, View } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { go, onLyricMenu, player, shell, tr, useCurrent, useInsets, usePlayer, useShell, type NpTab, type Track } from '../core';
import { ForceDark, useTheme } from '../theme';
import { Stage } from '../modules/ytm-core';
import { curve, easeOut, smoothstep, useLinear } from './anim';
import { Backdrop } from './Backdrop';
import { BAR_H } from './Bar';
import { CommentsPanel } from './Comments';
import { Cover } from './Cover';
import { I, Icon } from './icon';
import { openItems } from './Menu';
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

const Row = memo(function Row({ track, index, current }: { track: Track; index: number; current: boolean }) {
  const t = useTheme();
  return (
    <Pressable
      onPress={() => player({ type: 'QueueJump', index })}
      style={({ pressed }) => ({
        flexDirection: 'row',
        alignItems: 'center',
        height: 56,
        paddingHorizontal: 8,
        borderRadius: 8,
        backgroundColor: pressed || current ? t.glass(0.07) : 'transparent',
      })}
    >
      <Cover thumbs={track.thumbs} side={40} radius={t.tokens.radius.thumb} />
      <View style={{ flex: 1, marginLeft: 12 }}>
        <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: current ? t.color.accent : t.color.text }]}>
          {track.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim }]}>
          {track.artists.map((a) => a.name).join(', ')}
        </Text>
      </View>
      {track.duration ? <Text style={[t.font('regular', 13), { color: t.color.textDim, marginLeft: 8 }]}>{fmtTime(track.duration)}</Text> : null}
    </Pressable>
  );
});

function UpNext({ onScroll }: { onScroll(): void }) {
  const t = useTheme();
  const state = usePlayer();
  const list = useRef<FlatList<Track>>(null);
  const index = state?.index ?? null;
  // Scrolled to the song playing when it changes.
  useEffect(() => {
    if (index != null && list.current) list.current.scrollToIndex({ index, animated: true, viewPosition: 0 });
  }, [index]);
  if (!state || state.queue.length === 0)
    return <Text style={[t.font('regular', 14), { color: t.color.textDim, textAlign: 'center', marginTop: 24 }]}>{tr('ui-empty-queue')}</Text>;
  return (
    <FlatList
      ref={list}
      data={state.queue}
      keyExtractor={(tr, i) => `${i}:${tr.id}`}
      getItemLayout={(_, i) => ({ length: 56, offset: 56 * i, index: i })}
      initialScrollIndex={index ?? 0}
      onScrollBeginDrag={onScroll}
      renderItem={({ item, index: i }) => <Row track={item} index={i} current={i === index} />}
    />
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
  // The panel: Up next, or the lyrics (drawn by the core: `LyricsPanel`). Related comes
  // later; till then its chip is off, and the artwork shows alone.
  const want = tab === 'UpNext' || tab === 'Lyrics' || tab === 'Comments';
  const p = useLinear(want, t.durTimed(0.6));
  const glide = useMemo(() => curve(p, smoothstep), [p]);
  const panelVis = useMemo(
    () => (want ? curve(p, (x) => easeOut((x - 0.3) / 0.7)) : curve(p, (x) => 1 - easeOut((1 - x) / 0.45))),
    [p, want],
  );

  const top = insets.top + PAD[1];
  const content: Box = { x: PAD[0], y: top + HEADER + 12, w: width - 2 * PAD[0], h: height - insets.bottom - BAR_H - PAD[1] - (top + HEADER + 12) };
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
  }, [glide, width, height, insets.top, insets.bottom, look]);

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
        <View style={{ flex: 1 }} />
        {/* Four chips may not fit beside the close button: they scroll then. */}
        <ScrollView horizontal showsHorizontalScrollIndicator={false} style={{ flexGrow: 0, flexShrink: 1 }} contentContainerStyle={{ flexDirection: 'row', gap: 8 }}>
          <Chip label={tr('settings-lyrics')} on={tab === 'Lyrics'} onPress={() => pick('Lyrics')} />
          <Chip label={tr('ui-up-next')} on={tab === 'UpNext'} onPress={() => pick('UpNext')} />
          <Chip label={tr('player-related')} on={false} disabled onPress={() => pick('Related')} />
          {/* Only with Settings › Content › Show comments on. */}
          {frame.showComments ? <Chip label={tr('player-comments')} on={tab === 'Comments'} onPress={() => pick('Comments')} /> : null}
        </ScrollView>
      </View>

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

      {/* The panel, rising 72 points as it fades in, clipped at its top. */}
      <View pointerEvents={want ? 'auto' : 'none'} style={{ position: 'absolute', left: content.x - 8, right: content.x - 8, top: g.panelTop, bottom: insets.bottom + BAR_H + PAD[1], overflow: 'hidden' }}>
        <Animated.View style={{ flex: 1, opacity: panelVis, transform: [{ translateY: panelVis.interpolate({ inputRange: [0, 1], outputRange: [SLIDE, 0] }) }] }}>
          {tab === 'Lyrics' ? <LyricsPanel swipeTake={swipeTake} /> : tab === 'Comments' ? <CommentsPanel onScroll={swipeTake} /> : <UpNext onScroll={swipeTake} />}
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
          <Sheet swipeTake={swipe.take} />
        </ForceDark>
      ) : null}
    </Animated.View>
  );
}
