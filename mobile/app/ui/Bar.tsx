// The player bar on a phone (§1.4.7): above the tabs, the song's cover, title and
// byline with play/pause and next, the progress line along its top. Now playing slides
// up behind it, and as it does the bar becomes the desktop bar's transport (shuffle,
// previous, play, next, repeat, with the time each side) and the line becomes seekable.
import { useEffect, useMemo, useState } from 'react';
import { Animated, Pressable, Text, View } from 'react-native';
import { act, go, player, shell, useCurrent, usePlayer, usePosition, useRatings, useShell, tr } from '../core';
import { useTheme } from '../theme';
import { Cover } from './Cover';
import { I, Icon } from './icon';
import { PlayButton } from './PlayButton';
import { DislikeButton, Heart, RED } from './Rating';
import { SeekLine } from './SeekLine';
import { tap, type Swipe } from './swipe';
import { fmtEnd, fmtTime } from './time';

export const BAR_H = 64;

/** A glyph button: `size` points, in a `size + 16` square (`widgets::icon_button`). */
function IconButton({ glyph, size, label, onPress, color, dot }: { glyph: string; size: number; label: string; onPress(): void; color?: string; dot?: boolean }) {
  const t = useTheme();
  const side = size + 16;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      hitSlop={6}
      style={({ pressed }) => ({ width: side, height: side, alignItems: 'center', justifyContent: 'center', opacity: (t.tokens.preset.chrome.icon_alpha ?? 1) * (pressed ? 0.6 : 1) })}
    >
      <Icon glyph={glyph} size={size * (t.tokens.preset.chrome.icon_scale ?? 1)} color={color} />
      {/* The active dot under a button that's on. */}
      {dot ? <View style={{ position: 'absolute', bottom: -4, width: 4, height: 4, borderRadius: 2, backgroundColor: t.color.accent }} /> : null}
    </Pressable>
  );
}

/** Where the bar shows a seek until the song gets there (`seek_wheel_seeked`): within a
 * second of it, or two seconds on. */
export function useHeldSeek(pos: number) {
  const [held, setHeld] = useState<{ to: number; at: number } | null>(null);
  // There: let it go as it's drawn.
  if (held && Math.abs(pos - held.to) <= 1) setHeld(null);
  useEffect(() => {
    if (!held) return;
    const id = setTimeout(() => setHeld((h) => (h === held ? null : h)), Math.max(0, held.at + 2000 - Date.now()));
    return () => clearTimeout(id);
  }, [held]);
  return [held ? held.to : pos, (to: number) => setHeld({ to, at: Date.now() })] as const;
}

export function Bar({ np, swipe }: { np: Animated.AnimatedInterpolation<number>; swipe: Swipe }) {
  const t = useTheme();
  const state = usePlayer();
  const frame = useShell();
  const track = useCurrent();
  const chrome = t.tokens.preset.chrome;
  const p = usePosition(!!state?.playing || frame.npOpen);
  const [shownPos, hold] = useHeldSeek(p.pos);
  const [width, setWidth] = useState(0);
  const ratings = useRatings();
  const open = frame.npOpen;

  const seek = (secs: number) => {
    hold(secs);
    player({ type: 'Seek', ms: Math.round(secs * 1000) });
  };
  const toggle = () => player({ type: 'Toggle' });
  const openNp = (on: boolean) => shell({ type: 'OpenNowPlaying', open: on });

  // The mini player leaves over the first half of the slide, the transport comes over the second.
  const miniOpacity = useMemo(() => np.interpolate({ inputRange: [0, 0.5, 1], outputRange: [1, 0, 0] }), [np]);
  const transportOpacity = useMemo(() => np.interpolate({ inputRange: [0, 0.5, 1], outputRange: [0, 0, 1] }), [np]);

  if (!track) return null;
  const artists = track.artists.filter((a) => a.name);
  const art = 48;
  const thumbRadius = chrome.thumb_radius ?? t.tokens.radius.thumb + 1;
  // The desktop's transport offsets, tighter on a narrow bar (`shell.rs:2110-2180`).
  const tight = width < 2 * (124 + 17) + 2 * 64;
  const [far, near] = tight ? [108, 56] : [124, 64];
  const timeStyle = [t.font(chrome.time_weight ?? 'regular', 13), { color: t.color.textDim, opacity: chrome.time_alpha ?? 1 }];

  return (
    <View
      style={{ height: BAR_H, backgroundColor: t.panel(open ? (chrome.bar_np_alpha ?? t.tokens.preset.app.bar_alpha ?? 0.55) : (t.tokens.preset.app.bar_alpha ?? 0.55)) }}
      onLayout={(e) => setWidth(e.nativeEvent.layout.width)}
      {...swipe.handlers}
    >
      {/* A tap on the bar's empty space opens Now playing, or closes it. */}
      <Pressable style={{ position: 'absolute', inset: 0 }} {...tap(() => openNp(!open))} accessibilityLabel={tr(open ? 'ui-close-now-playing' : 'ui-open-now-playing')} />

      <Animated.View pointerEvents={open ? 'none' : 'box-none'} style={{ position: 'absolute', inset: 0, opacity: miniOpacity, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16 }}>
        <Pressable {...tap(() => openNp(true))}>
          <Cover thumbs={track.thumbs} side={art} radius={thumbRadius} />
        </Pressable>
        <View style={{ flex: 1, marginLeft: 14, marginRight: 8 }} pointerEvents="box-none">
          <Text numberOfLines={1} onPress={() => openNp(true)} style={[t.font(chrome.bar_title_weight ?? 'semibold', chrome.bar_title_px ?? 15), { color: t.color.text }]}>
            {track.title}
          </Text>
          <Text numberOfLines={1} style={[t.font('regular', chrome.bar_byline_px ?? 13.5), { color: t.color.textDim, opacity: chrome.bar_byline_alpha ?? 1 }]}>
            {artists.map((a, i) => (
              <Text key={i} onPress={a.id ? () => go({ kind: 'Artist', id: a.id! }) : () => openNp(true)}>
                {a.name}
                {i < artists.length - 1 ? ', ' : ''}
              </Text>
            ))}
            {track.album?.name ? (
              <Text onPress={track.album.id ? () => go({ kind: 'Album', id: track.album!.id! }) : undefined}>{` • ${track.album.name}`}</Text>
            ) : null}
          </Text>
        </View>
        {/* Like the song heard (`shell::player_bar`), and dislike it with the player's button on. */}
        <Heart
          liked={!!ratings?.heard?.liked}
          confirm={!!ratings?.confirm}
          holdMs={ratings?.holdMs ?? 600}
          size={19}
          hit={36}
          color={RED}
          fill={RED}
          label={tr(ratings?.heard?.liked ? 'ui-unlike' : 'ui-like')}
          onRate={(like) => act({ type: 'Like', track: ratings?.heard?.track ?? track, like })}
        />
        {ratings?.player && ratings.signedIn && ratings.heard ? (
          <DislikeButton
            disliked={ratings.heard.disliked}
            size={19}
            hit={34}
            onPress={() => act(ratings.heard!.disliked ? { type: 'RemoveDislike', id: ratings.heard!.track.id } : { type: 'Dislike', track: ratings.heard!.track })}
          />
        ) : null}
        <PlayButton playing={!!state?.playing} buffering={!!state?.buffering} onPress={toggle} />
        <View style={{ width: 8 }} />
        <IconButton glyph={I.SKIP_FORWARD} size={22} label={tr('ui-next')} onPress={() => player({ type: 'Next' })} />
      </Animated.View>

      <Animated.View pointerEvents={open ? 'box-none' : 'none'} style={{ position: 'absolute', inset: 0, opacity: transportOpacity, flexDirection: 'row', alignItems: 'center' }}>
        <Text style={[timeStyle, { position: 'absolute', left: 16 }]} onPress={() => shell({ type: 'ToggleTimeLeft' })}>
          {fmtTime(shownPos)}
        </Text>
        <Text style={[timeStyle, { position: 'absolute', right: 16 }]} onPress={() => shell({ type: 'ToggleTimeLeft' })}>
          {fmtEnd(shownPos, p.total, frame.timeLeft)}
        </Text>
        {[
          { dx: -far, el: <IconButton glyph={I.SHUFFLE} size={18} label={tr('ui-shuffle')} dot={state?.shuffled} onPress={() => player({ type: 'ToggleShuffle' })} /> },
          { dx: -near, el: <IconButton glyph={I.SKIP_BACK} size={22} label={tr('ui-previous')} onPress={() => player({ type: 'Prev' })} /> },
          { dx: 0, el: <PlayButton playing={!!state?.playing} buffering={!!state?.buffering} onPress={toggle} /> },
          { dx: near, el: <IconButton glyph={I.SKIP_FORWARD} size={22} label={tr('ui-next')} onPress={() => player({ type: 'Next' })} /> },
          {
            dx: far,
            el: (
              <IconButton
                glyph={state?.repeat === 'one' ? I.REPEAT_1 : I.REPEAT}
                size={18}
                label={tr('ui-repeat')}
                dot={!!state && state.repeat !== 'off'}
                onPress={() => player({ type: 'Repeat' })}
              />
            ),
          },
        ].map(({ dx, el }) => (
          <View key={dx} pointerEvents="box-none" style={{ position: 'absolute', left: width / 2 + dx - 30, width: 60, top: 0, bottom: 0, alignItems: 'center', justifyContent: 'center' }}>
            {el}
          </View>
        ))}
      </Animated.View>

      <SeekLine pos={shownPos} total={p.total} seekable={open} onSeek={seek} onTake={swipe.take} />
    </View>
  );
}
