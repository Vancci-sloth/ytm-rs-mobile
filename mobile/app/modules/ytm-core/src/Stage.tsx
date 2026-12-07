import { requireNativeView } from 'expo';
import type { ViewProps } from 'react-native';

export type StageProps = ViewProps & {
  /** What the core draws: the pages' background, Now playing's, or its lyrics (which
   * take touches: a tap seeks, a drag scrolls, a long press asks for the line's menu). */
  kind: 'page' | 'nowPlaying' | 'lyrics';
  /** The pages draw light (the page background only). */
  light?: boolean;
};

/** A surface the Rust core draws on itself, with the desktop's code (mobile/rust/src/stage.rs). */
export const Stage = requireNativeView<StageProps>('YtmCore');
