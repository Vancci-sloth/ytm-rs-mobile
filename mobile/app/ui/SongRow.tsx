// A song in a list (`widgets::track_row`, narrow): its cover (or its number on an album),
// title and byline, its length, and ⋮ for its menu. Tapping it is the page's to decide;
// a long press opens the menu, as a right click does on the desktop.
import { memo, useEffect, useMemo, useState } from 'react';
import { Animated, Easing, Pressable, Text, View, type GestureResponderEvent, type StyleProp, type TextStyle } from 'react-native';
import { act, tr, usePlayerOf, useRatingsOf, useRowShown, type Track } from '../core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { useFar } from './arrive';
import { TOUCH_DELAY } from './controls';
import { Cover } from './Cover';
import { I, Icon, M, MIcon } from './icon';
import { openMenu } from './Menu';
import { DropLine, Grip, type GripCalls } from './rowDrag';
import { Heart, Shape } from './Rating';
import { fmtTime } from './time';

/** Each bar's two waves: their speeds (turns of a radian a second) and where it starts. */
const WAVES: [number, number, number][] = [
  [4.1, 2.3, 0],
  [3.3, 5.2, 1.9],
  [4.7, 2.9, 3.7],
];
const REST = [0.35, 0.6, 0.45];
/** Every speed is so many tenths, so the waves come round again after this many seconds. */
const EQ_LOOP = 20 * Math.PI;
/** How many points of a loop are worked out: a dozen to the quickest wave's turn. */
const EQ_STEPS = 600;
const EQ_AT = Array.from({ length: EQ_STEPS + 1 }, (_, k) => k / EQ_STEPS);
/** How tall each bar stands through a loop, 0.3 to 1 of the square. */
let eqHeights: number[][] | null = null;
function eqCurves(): number[][] {
  eqHeights ??= WAVES.map(([a, b, off]) =>
    EQ_AT.map((x) => {
      const time = x * EQ_LOOP;
      const wave = 0.5 + 0.3 * Math.sin(time * a + off) + 0.2 * Math.sin(time * b + off * 1.7);
      return 0.3 + 0.7 * Math.min(1, Math.max(0, wave));
    }),
  );
  return eqHeights;
}

/** The bars of a song playing (`widgets::equalizer`): two slow waves each, resting when
 * paused. The waves are handed to the system once, which moves the bars itself: nothing
 * is drawn anew here as they go. Each bar is a whole one slid down behind its own foot. */
export function Equalizer({ side, playing, color }: { side: number; playing: boolean; color: string }) {
  const clock = useState(() => new Animated.Value(0))[0];
  useEffect(() => {
    if (!playing) return;
    clock.setValue(0);
    const a = Animated.loop(Animated.timing(clock, { toValue: 1, duration: EQ_LOOP * 1000, easing: Easing.linear, useNativeDriver: true }));
    a.start();
    return () => a.stop();
  }, [playing, clock]);
  const barW = Math.max(side * 0.22, 2);
  const gap = barW * 0.75;
  const drops = useMemo(() => (playing ? eqCurves().map((h) => clock.interpolate({ inputRange: EQ_AT, outputRange: h.map((amp) => side - Math.max(side * amp, barW)) })) : null), [playing, clock, side, barW]);
  return (
    <View style={{ width: side, height: side, flexDirection: 'row', alignItems: 'flex-end', justifyContent: 'center' }}>
      {WAVES.map((_, i) => (
        <View key={i} style={{ width: barW, height: side, borderRadius: barW / 2, overflow: 'hidden', marginLeft: i ? gap : 0 }}>
          <Animated.View style={{ width: barW, height: side, borderRadius: barW / 2, backgroundColor: color, transform: [{ translateY: drops ? drops[i] : side - Math.max(side * REST[i], barW) }] }} />
        </View>
      ))}
    </View>
  );
}

/** Artists' names, each with a page opening it (`widgets::linked_text`). The text
 * holds the touch wherever it's tapped: what isn't a name does `onPress` and
 * `onLongPress`, those of the row or card it's in. */
export function Linked({
  text,
  links,
  style,
  color,
  linkColor,
  lines = 1,
  onPress,
  onLongPress,
  credit,
}: {
  text: string;
  links: { name: string; id?: string | null }[];
  style: StyleProp<TextStyle>;
  color: string;
  linkColor?: string;
  lines?: number;
  onPress?(): void;
  onLongPress?(e: GestureResponderEvent): void;
  /** An album's row: the names with no link at `at` are looked up from its song `video`
   * when tapped (`Link::SongArtist`), and their artist's page opens. */
  credit?: { video: string; at: number[] } | null;
}) {
  // The names in the text, in order, each found once.
  const parts: { s: string; id?: string; ask?: boolean }[] = [];
  let rest = text;
  links.forEach((l, k) => {
    const ask = !l.id && !!credit?.at.includes(k);
    const at = l.id || ask ? rest.indexOf(l.name) : -1;
    if (at < 0 || !l.name) return;
    if (at > 0) parts.push({ s: rest.slice(0, at) });
    parts.push(l.id ? { s: l.name, id: l.id } : { s: l.name, ask });
    rest = rest.slice(at + l.name.length);
  });
  if (rest) parts.push({ s: rest });
  return (
    <Text numberOfLines={lines} style={[style, { color }]} suppressHighlighting onPress={onPress} onLongPress={onLongPress}>
      {parts.map((p, i) =>
        p.id ? (
          <Text key={i} suppressHighlighting style={linkColor ? { color: linkColor } : undefined} onPress={() => act({ type: 'Open', target: { Artist: p.id } })}>
            {p.s}
          </Text>
        ) : p.ask && credit ? (
          <Text key={i} suppressHighlighting style={linkColor ? { color: linkColor } : undefined} onPress={() => act({ type: 'SongArtist', video: credit.video, name: p.s })}>
            {p.s}
          </Text>
        ) : (
          p.s
        ),
      )}
    </Text>
  );
}

/** "E", cut out of a rounded square, after an explicit song's title. */
function Explicit({ size }: { size: number }) {
  const t = useTheme();
  const side = Math.round(size * 0.8);
  return (
    <View style={{ width: side, height: side, borderRadius: 2, backgroundColor: t.color.textDim, alignItems: 'center', justifyContent: 'center', marginLeft: side * 0.4 }}>
      <Text style={[t.font('bold', side * 0.75), { color: t.color.bg, lineHeight: side }]}>E</Text>
    </View>
  );
}

export type RowProps = {
  track: Track;
  /** The page's to do, told which row was tapped (`at`) and its song: a list hands every
   * row the same function, so a row is drawn again only when something of its own changes. */
  onPress(at: number, track: Track): void;
  /** Its place in the list on show, for `onPress` and its grip. */
  at?: number;
  /** A song card's album, for the menu's Go to album. */
  album?: string | null;
  /** Show the number (albums) instead of the cover. */
  numbered?: boolean;
  /** Its row in the playlist shown, for the menu's Remove from playlist. */
  row?: number;
  /** While selecting, whether it's picked; a tap then picks it (`RowOpts::selected`). */
  picked?: boolean;
  /** Its list's drag, where its rows can be dragged into another order: it has a grip. */
  grip?: GripCalls;
  /** Picked up and being carried: dimmed where it was. */
  lifted?: boolean;
  /** A row carried would land above it or below it. */
  line?: 'top' | 'bottom' | null;
  /** A shelf's row, as YouTube Music's Home has them: 72 tall with a 56-point cover, no length. */
  big?: boolean;
  /** A row of a playlist's panel on Home: a list's row with a shelf's title, and no length. */
  preview?: boolean;
};

/** A downloaded song's mark (`widgets::download_mark`): a down arrow in an accent dot. */
function DownloadMark() {
  const t = useTheme();
  return (
    <View style={{ width: 13, height: 13, borderRadius: 6.5, backgroundColor: t.color.accent, alignItems: 'center', justifyContent: 'center', marginRight: 5 }}>
      <Icon glyph={I.DOWNLOAD} size={8.5} color={t.color.onAccent} />
    </View>
  );
}

/** A row's pick while selecting (`widgets::checkbox`): a ring, or an accent dot with a tick. */
export function PickMark({ on }: { on: boolean }) {
  const t = useTheme();
  return (
    <View
      style={{
        width: 20,
        height: 20,
        borderRadius: 10,
        marginRight: 10,
        alignItems: 'center',
        justifyContent: 'center',
        backgroundColor: on ? t.color.accent : 'transparent',
        borderWidth: on ? 0 : 1.5,
        borderColor: t.color.textDim,
      }}
    >
      {on ? <Icon glyph={I.CHECK} size={12} color={t.color.onAccent} /> : null}
    </View>
  );
}

/** Drawn again only when what it's given changes (`memo`): give it the same `onPress` and
 * the same track each time. */
export const SongRow = memo(function SongRow({ track, onPress, at = 0, album, numbered, row, picked, grip, lifted, line, big, preview }: RowProps) {
  const t = useTheme();
  const press = () => onPress(at, track);
  // Whether it's the song in the player, and playing: all a row wants of the player.
  const state = usePlayerOf((p) => (p?.index != null && (p.queue[p.index]?.id === track.id || (p as any).playingAs?.id === track.id) ? (p.playing ? 2 : 1) : 0));
  const current = state > 0;
  const playing = state === 2;
  const look = t.tokens.preset.app?.row_look ?? {};
  const height = big ? 72 : 64;
  const thumb = big ? 56 : 48;
  const pad = 0;
  // How far the row's fill runs past its text: a list's gutter where rows are square.
  const bleed = look.radius === 0 && !big && !preview ? 16 : 8;
  const c = t.color;
  const artists = track.albumArtists ? '' : track.artists.map((a) => a.name).join(', ');
  const by = track.playsText ? (artists ? `${artists} • ${track.playsText}` : track.playsText) : artists;
  // A list's row says how long the song is after who it's by, as YouTube Music's does.
  const timed = track.duration && !big && !preview ? fmtTime(track.duration) : '';
  const sub = timed ? (by ? `${by} • ${timed}` : timed) : by;
  const menu = (e: GestureResponderEvent) => openMenu({ track, album, row }, e.nativeEvent.pageX, e.nativeEvent.pageY);
  const titleColor = current ? c.accent : c.text;
  // Its rating (`ratings::row`): what's rated is the video a song version stands in for.
  const rated = track.stands_for ?? track.id;
  // Asked for while it's near showing, not for a whole page's worth at once.
  useRowShown(rated, !useFar());
  // Its own rating and the switches it's shown by, and nothing of the other rows'.
  const rating = useRatingsOf((r) => r?.rows[rated] ?? 'none');
  const showRating = useRatingsOf((r) => !!r?.icons) && rating !== 'none';
  // A disliked song's row dims (Settings › Song ratings › Dim disliked).
  const opacity = useRatingsOf((r) => !!r?.dim) && rating === 'dislike' ? 0.58 : 1;
  const confirm = useRatingsOf((r) => !!r?.confirm);
  const holdMs = useRatingsOf((r) => r?.holdMs ?? 600);
  return (
    <View style={{ height, flexDirection: 'row', alignItems: 'center', opacity: lifted ? 0.35 : 1 }}>
      <Pressable
        onPress={press}
        onLongPress={menu}
        delayLongPress={400}
        unstable_pressDelay={TOUCH_DELAY}
        style={({ pressed }) => ({
          position: 'absolute',
          top: 0,
          bottom: 0,
          left: -bleed,
          right: -bleed,
          // A panel's rows are rounded inside it, whatever a list's are.
          borderRadius: preview ? 8 : (look.radius ?? 8),
          backgroundColor: picked
            ? css(withAlpha(colorOf(c.accent), 0.14 + 0.06 * (pressed ? 1 : 0)))
            : current
              ? t.glass((look.current ?? 0.07) + 0.05 * (pressed ? 1 : 0))
              : pressed
                ? t.glass(look.hover ?? 0.07)
                : 'transparent',
        })}
      />
      <View pointerEvents="box-none" style={{ flex: 1, flexDirection: 'row', alignItems: 'center', paddingLeft: pad, height }}>
        {picked != null ? (
          <View pointerEvents="none">
            <PickMark on={picked} />
          </View>
        ) : null}
        {numbered ? (
          <View pointerEvents="none" style={{ width: 34, height: 24, marginRight: 16, alignItems: 'center', justifyContent: 'center' }}>
            {current ? <Equalizer side={16} playing={playing} color={c.accent} /> : <Text style={[t.font('bold', 16), { color: c.text }]}>{track.number}</Text>}
          </View>
        ) : (
          <View pointerEvents="none" style={{ width: thumb, height: thumb, marginRight: 16, opacity }}>
            <Cover thumbs={track.thumbs} side={thumb} radius={t.tokens.radius.thumb} />
            {current ? (
              <View style={{ position: 'absolute', inset: 0, borderRadius: t.tokens.radius.thumb, backgroundColor: t.shade(0.45), alignItems: 'center', justifyContent: 'center' }}>
                <Equalizer side={thumb - 20} playing={playing} color="#ffffff" />
              </View>
            ) : null}
          </View>
        )}
        <View pointerEvents="box-none" style={{ flex: 1, justifyContent: 'center', opacity }}>
          <View pointerEvents="none" style={{ flexDirection: 'row', alignItems: 'center' }}>
            {track.dl && !sub ? <DownloadMark /> : null}
            <Text numberOfLines={1} style={[t.font(big || preview ? 'medium' : 'regular', 14), { color: titleColor, flexShrink: 1 }]}>
              {track.title}
            </Text>
            {track.explicit ? <Explicit size={16} /> : null}
          </View>
          {sub ? (
            <View pointerEvents="box-none" style={{ flexDirection: 'row', alignItems: 'center' }}>
              {track.dl ? <DownloadMark /> : null}
              {/* As wide as its words, so the row's own press takes the rest of the line. */}
              <View pointerEvents="box-none" style={{ flex: 1, alignItems: 'flex-start' }}>
                <Linked text={sub} links={track.albumArtists ? [] : track.artists} credit={track.credit} style={t.font('regular', 14)} color={c.textDim} onPress={press} onLongPress={menu} />
              </View>
            </View>
          ) : null}
        </View>
        {showRating ? (
          rating === 'like' ? (
            <Heart
              liked
              confirm={confirm}
              holdMs={holdMs}
              size={14}
              hit={28}
              color={c.textDim}
              fill={c.textDim}
              label={tr('ui-unlike')}
              onRate={() => act({ type: 'Like', track: { ...track, id: rated, stands_for: null }, like: false })}
            />
          ) : (
            <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-remove-dislike')} onPress={() => act({ type: 'RemoveDislike', id: rated })} hitSlop={4} style={{ width: 28, height: 28, alignItems: 'center', justifyContent: 'center' }}>
              <Shape kind="dislikeFill" size={14} color={c.textDim} />
            </Pressable>
          )
        ) : null}
        {/* Its grip, where the rows can be put in another order, before the menu. */}
        {grip ? <Grip drag={grip} row={at} height={height} /> : null}
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={track.title}
          onPress={menu}
          hitSlop={6}
          // YouTube Music's: 25 points in from the screen's edge in a list, 18 from its column's in a shelf.
          style={({ pressed }) => ({ width: big ? 37 : 50, height: big ? 56 : 40, marginRight: big ? 0 : -16, paddingLeft: big ? 6 : 0, borderRadius: 20, alignItems: big ? 'flex-start' : 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
        >
          <MIcon glyph={M.MORE_VERT} size={24} filled color={c.text} />
        </Pressable>
      </View>
      {line ? <DropLine edge={line} /> : null}
    </View>
  );
});
