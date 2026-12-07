// What the app is drawn over: the desktop's own background (`shell::background`, and
// Now playing's `nowplaying::backdrop`), the Kawarp shader moving the cover's colours,
// drawn by the core on a surface of its own (mobile/rust/src/stage.rs).
import { StyleSheet } from 'react-native';
import { Stage } from '../modules/ytm-core';

export function Backdrop({ light, nowPlaying }: { light?: boolean; nowPlaying?: boolean }) {
  return <Stage kind={nowPlaying ? 'nowPlaying' : 'page'} light={!!light} pointerEvents="none" style={StyleSheet.absoluteFill} />;
}
