import { requireNativeView } from 'expo';
import type { ProcessedColorValue, ViewProps } from 'react-native';

export type StageProps = ViewProps & {
  /** What the core draws: the pages' background, Now playing's, its lyrics (which take
   * touches: a tap seeks, a drag scrolls, a long press asks for the line's menu), the
   * music video on show, the cover's animated clip, or the video in full screen (all
   * see-through until there's a picture). */
  kind: 'page' | 'nowPlaying' | 'lyrics' | 'video' | 'coverClip' | 'videoFull' | 'npOver';
  /** The pages draw light (the page background only). */
  light?: boolean;
  /** Now playing's background as one colour fading into another, instead of the theme's. */
  tint?: ProcessedColorValue[] | null;
  /** The lyrics go over something the app itself draws, not over a stage. */
  inWindow?: boolean;
};

/** A surface the Rust core draws on itself, with the desktop's code (mobile/rust/src/stage.rs). */
export const Stage = requireNativeView<StageProps>('YtmCore');

/** How much of the song has played, from the left (SongViews.kt). It goes on with the song
 * by itself while it `follows`, and shows `part` (0 to 1) instead when that's not under 0. */
export const SongLine = requireNativeView<ViewProps & { color: ProcessedColorValue; follows: boolean; part: number }>('YtmCore', 'SongLine');

/** The time under a progress line's start (how far the song is), or `atEnd` (how long it is,
 * or what's `left` of it): it goes on by itself while it `follows`, and stands at `held`
 * seconds instead when that's not under 0. `family`, `weight` and `size`: its text's. */
export const SongTime = requireNativeView<
  ViewProps & { color: ProcessedColorValue; follows: boolean; held: number; atEnd?: boolean; left?: boolean; family?: string; weight: number; size: number }
>('YtmCore', 'SongTime');

/** The bars of a song playing, moving by themselves; at rest while it doesn't. */
export const SoundBars = requireNativeView<ViewProps & { color: ProcessedColorValue; playing: boolean }>('YtmCore', 'SoundBars');
