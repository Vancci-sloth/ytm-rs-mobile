// The player bar's progress line along its top edge (`shell::player_bar`, §1.4.2): a
// track, the part played in the accent, and while a finger holds it a thicker line, a
// knob and the time under the finger above it. It takes 6 points above the edge and 14
// below it for a finger; let go, it seeks there. Now playing's own (`roomy`) stands in
// its place in the page, thicker, with rounded ends and more room for the finger.
import { useRef, useState } from 'react';
import { Animated, Text, View } from 'react-native';
import { useTheme } from '../theme';
import { useAnimBool } from './anim';
import { fmtTime } from './time';

const LIP = 6;
const BELOW = 14;
/** Now playing's line: this much above and below it for a finger. */
export const ROOMY = 12;

export function SeekLine({
  pos,
  total,
  seekable,
  onSeek,
  onTake,
  roomy,
}: {
  pos: number;
  total: number;
  seekable: boolean;
  onSeek(secs: number): void;
  /** A finger took the line: it isn't a swipe. */
  onTake?(): void;
  /** Now playing's line, in the page's flow. */
  roomy?: boolean;
}) {
  const t = useTheme();
  const chrome = t.tokens.preset.chrome;
  const [width, setWidth] = useState(0);
  const [drag, setDrag] = useState<number | null>(null);
  const h = useAnimBool(drag != null, t.dur(0.15));
  const thin = chrome.progress_px ?? 3;
  // Now playing's line is at least 4 points thick, as YouTube Music's, about the same middle.
  const px = roomy ? Math.max(4, thin) : thin;
  const lip = roomy ? ROOMY - (px - thin) / 2 : LIP;
  const below = roomy ? ROOMY - (px - thin) / 2 : BELOW;
  const shown = drag ?? pos;
  const frac = total > 0 ? Math.min(1, Math.max(0, shown / total)) : 0;
  const at = (x: number) => (Math.min(width, Math.max(0, x)) / Math.max(width, 1)) * total;
  const can = seekable && total > 0;
  // Where the line starts on the screen, from where the finger landed.
  const origin = useRef(0);

  return (
    <View
      style={roomy ? { height: lip + below + px } : { position: 'absolute', left: 0, right: 0, top: -lip, height: lip + below }}
      onLayout={(e) => setWidth(e.nativeEvent.layout.width)}
      onStartShouldSetResponder={() => can}
      onResponderTerminationRequest={() => false}
      onResponderGrant={(e) => {
        onTake?.();
        origin.current = e.nativeEvent.pageX - e.nativeEvent.locationX;
        setDrag(at(e.nativeEvent.locationX));
      }}
      onResponderMove={(e) => setDrag(at(e.nativeEvent.pageX - origin.current))}
      onResponderRelease={(e) => {
        onSeek(at(e.nativeEvent.pageX - origin.current));
        setDrag(null);
      }}
      onResponderTerminate={() => setDrag(null)}
    >
      {/* The line grows 2 points each way while held. */}
      <Animated.View
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          top: lip,
          height: px,
          borderRadius: roomy ? px / 2 : 0,
          overflow: 'hidden',
          backgroundColor: t.glass(roomy ? Math.max(chrome.progress_track ?? 0.12, 0.2) : (chrome.progress_track ?? 0.12)),
          transform: [{ scaleY: h.interpolate({ inputRange: [0, 1], outputRange: [1, (px + 2) / px] }) }],
        }}
      >
        <View style={{ width: `${frac * 100}%`, height: '100%', backgroundColor: t.color.accent }} />
      </Animated.View>
      {can ? (
        <Animated.View
          pointerEvents="none"
          style={{
            position: 'absolute',
            left: frac * width - 7,
            top: lip + px / 2 - 7,
            width: 14,
            height: 14,
            borderRadius: 7,
            backgroundColor: t.light ? '#ffffff' : t.color.accent,
            borderWidth: t.light ? 1 : 0,
            borderColor: t.shade(0.15),
            // Settings › Appearance › Always show the seek knob.
            transform: [{ scale: t.tokens.choices.seekKnob ? 1 : h }],
          }}
        />
      ) : null}
      {drag != null ? (
        <View
          pointerEvents="none"
          style={{ position: 'absolute', left: Math.min(Math.max(frac * width - 40, 0), width - 80), width: 80, bottom: below + 16, alignItems: 'center' }}
        >
          <Text
            style={[
              t.font('semibold', 12),
              { color: '#ffffff', backgroundColor: t.shade(0.75), paddingHorizontal: 12, paddingVertical: 6, borderRadius: t.tokens.radius.menu, overflow: 'hidden' },
            ]}
          >
            {fmtTime(drag)}
          </Text>
        </View>
      ) : null}
    </View>
  );
}
