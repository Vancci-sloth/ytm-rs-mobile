// The player bar on a phone (§1.4.7): above the tabs, the song's cover, title and
// byline with play/pause and next, the progress line along its top. Now playing slides
// up behind it as the bar fades away: the transport is Now playing's own there.
import { useEffect, useState } from 'react';
import { Pressable, Text, View } from 'react-native';
import { act, go, player, shell, useCurrent, usePlayer, usePosition, useRatings, useShell, tr } from '../core';
import { useTheme } from '../theme';
import { Cover } from './Cover';
import { GlyphButton } from './controls';
import { I } from './icon';
import { PlayButton } from './PlayButton';
import { DislikeButton, Heart, RED } from './Rating';
import { SeekLine } from './SeekLine';
import { tap, type Swipe } from './swipe';

export const BAR_H = 64;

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

export function Bar({ swipe }: { swipe: Swipe }) {
  const t = useTheme();
  const state = usePlayer();
  const frame = useShell();
  const track = useCurrent();
  const chrome = t.tokens.preset.chrome;
  const p = usePosition(!!state?.playing && !frame.npOpen);
  const ratings = useRatings();
  const open = frame.npOpen;
  const toggle = () => player({ type: 'Toggle' });
  const openNp = () => shell({ type: 'OpenNowPlaying', open: true });

  if (!track) return null;
  const artists = track.artists.filter((a) => a.name);
  const art = 48;
  const thumbRadius = chrome.thumb_radius ?? t.tokens.radius.thumb + 1;
  return (
    <View
      style={{ height: BAR_H, backgroundColor: t.panel(t.tokens.preset.app.bar_alpha ?? 0.55) }}
      {...swipe.handlers}
    >
      {/* A tap on the bar's empty space opens Now playing. */}
      <Pressable style={{ position: 'absolute', inset: 0 }} {...tap(openNp)} accessibilityLabel={tr('ui-open-now-playing')} />

      <View pointerEvents={open ? 'none' : 'box-none'} style={{ position: 'absolute', inset: 0, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16 }}>
        <Pressable {...tap(openNp)}>
          <Cover thumbs={track.thumbs} side={art} radius={thumbRadius} />
        </Pressable>
        <View style={{ flex: 1, marginLeft: 14, marginRight: 8 }} pointerEvents="box-none">
          <Text numberOfLines={1} onPress={openNp} style={[t.font(chrome.bar_title_weight ?? 'semibold', chrome.bar_title_px ?? 15), { color: t.color.text }]}>
            {track.title}
          </Text>
          <Text numberOfLines={1} style={[t.font('regular', chrome.bar_byline_px ?? 13.5), { color: t.color.textDim, opacity: chrome.bar_byline_alpha ?? 1 }]}>
            {artists.map((a, i) => (
              <Text key={i} onPress={a.id ? () => go({ kind: 'Artist', id: a.id! }) : openNp}>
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
        <PlayButton plain radius={21} playing={!!state?.playing} buffering={!!state?.buffering} onPress={toggle} />
        <View style={{ width: 2 }} />
        <GlyphButton glyph={I.SKIP_FORWARD} size={22} label={tr('ui-next')} onPress={() => player({ type: 'Next' })} />
      </View>

      <SeekLine pos={p.pos} total={p.total} seekable={false} onSeek={() => {}} />
    </View>
  );
}
