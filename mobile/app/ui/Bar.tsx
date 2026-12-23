// The player bar on a phone (§1.4.7), laid out as YouTube Music's mini player: above the
// tabs, 68 points tall, the song's cover, title and byline, then where it plays and
// play/pause. Now playing slides up behind it as the bar fades away: the transport is Now
// playing's own there. Swiping it sideways is next and previous; a long press anywhere
// but its buttons is the desktop's right click there, the song's menu.
import { memo, useEffect, useRef, useState, type ComponentRef } from 'react';
import { ActivityIndicator, PixelRatio, Pressable, Text, View, processColor, useWindowDimensions, type GestureResponderEvent } from 'react-native';
import { getPlayer, go, onPlayerEvent, player, shell, useCurrent, usePlayer, usePosition, useShell, tr, type Position } from '../core';
import { SongLine } from '../modules/ytm-core';
import { colorOf, css, useTheme, withAlpha, type Theme } from '../theme';
import { Cover } from './Cover';
import { M, MIcon } from './icon';
import { openMenu } from './Menu';
import { openPlayOn } from './PlayOn';
import { tap, type Swipe } from './swipe';

export const BAR_H = 68;

/** The player bar's and the tabs' fill: the theme's bar colour, or black (white on light
 * pages), at `alpha`. */
export function barFill(t: Theme, alpha?: number): string {
  const a = alpha ?? t.tokens.preset.app.bar_alpha ?? 0.55;
  const c = t.tokens.preset.chrome?.bar_color;
  return c ? css(withAlpha(colorOf(c), a)) : t.panel(a);
}

/** How long after a seek the place is still asked for with the song paused: the sound gets
 * there once it has loaded that far. */
const AFTER_SEEK_MS = 10_000;

/** Whether a line has the song to follow: while `on`, and for a while after a seek with the
 * song paused, so the line goes where it's sent. */
export function useFollows(on: boolean) {
  const [sought, setSought] = useState(0);
  useEffect(() => onPlayerEvent((e) => e.type === 'Seeked' && !getPlayer()?.playing && setSought(Date.now())), []);
  useEffect(() => {
    if (!sought) return;
    const id = setTimeout(() => setSought(0), AFTER_SEEK_MS);
    return () => clearTimeout(id);
  }, [sought]);
  return on || sought > 0;
}

/** Where the song is (`usePosition`), for a seek line: `follows`, whether the line has it to
 * follow, and `held`, where it shows a seek until the song gets there (`seek_wheel_seeked`:
 * within a second of it, or two seconds on). The line and its times follow it by themselves:
 * unless something `drawn` here goes with it too, `pos` is only where it was when the player
 * last changed. */
export function useLinePosition(on: boolean, drawn: boolean) {
  const { width } = useWindowDimensions();
  const [held, setHeld] = useState<{ to: number; at: number; from: Position } | null>(null);
  // The knob is drawn here: where it always shows, it goes with the line.
  const knob = !!useTheme().tokens.choices.seekKnob;
  const follows = useFollows(on);
  const p = usePosition(follows && (drawn || knob || held != null), knob ? width * PixelRatio.get() : undefined);
  // There, by a place read since: let it go as it's drawn.
  if (held && p !== held.from && Math.abs(p.pos - held.to) <= 1) setHeld(null);
  useEffect(() => {
    if (!held) return;
    const id = setTimeout(() => setHeld((h) => (h === held ? null : h)), Math.max(0, held.at + 2000 - Date.now()));
    return () => clearTimeout(id);
  }, [held]);
  return { pos: held?.to ?? p.pos, total: p.total, follows, held: held?.to ?? null, hold: (to: number) => setHeld({ to, at: Date.now(), from: p }) };
}

/** How far the song is: a line the bar's width. */
function Progress({ on }: { on: boolean }) {
  const t = useTheme();
  const chrome = t.tokens.preset.chrome;
  const follows = useFollows(on);
  const px = chrome.progress_px ?? 3;
  return (
    <View pointerEvents="none" style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: px, backgroundColor: t.glass(chrome.progress_track ?? 0.12) }}>
      <SongLine color={processColor(t.color.accent)!} follows={follows} part={-1} style={{ height: px }} />
    </View>
  );
}

export const Bar = memo(function Bar({ swipe }: { swipe: Swipe }) {
  const t = useTheme();
  const state = usePlayer();
  const frame = useShell();
  const track = useCurrent();
  const chrome = t.tokens.preset.chrome;
  const open = frame.npOpen;
  const toggle = () => player({ type: 'Toggle' });
  const openNp = () => shell({ type: 'OpenNowPlaying', open: true });
  // Now playing's own menu: the song heard, the sleep timer and the rest.
  const menu = (e: GestureResponderEvent) => track && openMenu({ track: state?.playingAs ?? track, player: true }, e.nativeEvent.pageX, e.nativeEvent.pageY);
  const cast = useRef<ComponentRef<typeof View>>(null);

  if (!track) return null;
  const artists = track.artists.filter((a) => a.name);
  const thumbRadius = chrome.thumb_radius ?? t.tokens.radius.thumb;
  const on = state?.playOn;
  return (
    <View style={{ height: BAR_H, backgroundColor: barFill(t) }} {...swipe.handlers}>
      {/* A tap on the bar's empty space opens Now playing. */}
      <Pressable style={{ position: 'absolute', inset: 0 }} {...tap(openNp)} onLongPress={menu} accessibilityLabel={tr('ui-open-now-playing')} />

      <View pointerEvents={open ? 'none' : 'box-none'} style={{ position: 'absolute', inset: 0, flexDirection: 'row', alignItems: 'center', paddingLeft: 16 }}>
        <Pressable {...tap(openNp)} onLongPress={menu}>
          <Cover thumbs={track.thumbs} side={48} radius={thumbRadius} />
        </Pressable>
        <View style={{ flex: 1, marginLeft: 16, marginRight: 8 }} pointerEvents="box-none">
          <Text numberOfLines={1} onPress={openNp} onLongPress={menu} style={[t.font(chrome.bar_title_weight ?? 'regular', 14), { color: t.color.text }]}>
            {track.title}
          </Text>
          <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.textDim, opacity: chrome.bar_byline_alpha ?? 1 }]}>
            {artists.map((a, i) => (
              <Text key={i} onPress={a.id ? () => go({ kind: 'Artist', id: a.id! }) : openNp}>
                {a.name}
                {i < artists.length - 1 ? ', ' : ''}
              </Text>
            ))}
          </Text>
        </View>
        {/* Where it plays ("Play on"), then play or pause: 48-point squares to the edge. */}
        {on ? (
          <View ref={cast} collapsable={false}>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={on.label}
              onPress={() => cast.current?.measureInWindow((x, y, w, h) => openPlayOn(x, y, w, h))}
              style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
            >
              <MIcon glyph={on.lit ? M.CAST_CONNECTED : M.CAST} size={24} filled={on.lit} color={on.lit ? t.color.accent : t.color.text} />
            </Pressable>
          </View>
        ) : null}
        <Pressable
          accessibilityRole="button"
          accessibilityLabel={tr(state?.playing ? 'ui-pause' : 'ui-play')}
          onPress={toggle}
          style={({ pressed }) => ({ width: 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
        >
          {state?.buffering ? <ActivityIndicator size={26} color={t.color.text} /> : <MIcon glyph={state?.playing ? M.PAUSE : M.PLAY} size={36} filled color={t.color.text} />}
        </Pressable>
      </View>
      {/* How far the song is, along the bar's bottom edge. */}
      <Progress on={!!state?.playing && !open} />
    </View>
  );
});
