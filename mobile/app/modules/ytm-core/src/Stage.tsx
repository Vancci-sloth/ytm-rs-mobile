import { requireNativeView } from 'expo';
import type { ViewProps } from 'react-native';

export type StageProps = ViewProps & {
  /** What the core draws: the pages' background, Now playing's, its lyrics (which take
   * touches: a tap seeks, a drag scrolls, a long press asks for the line's menu), the
   * music video on show, or the cover's animated clip (both see-through until there's a
   * picture). */
  kind: 'page' | 'nowPlaying' | 'lyrics' | 'video' | 'coverClip';
  /** The pages draw light (the page background only). */
  light?: boolean;
};

/** A surface the Rust core draws on itself, with the desktop's code (mobile/rust/src/stage.rs). */
export const Stage = requireNativeView<StageProps>('YtmCore');
