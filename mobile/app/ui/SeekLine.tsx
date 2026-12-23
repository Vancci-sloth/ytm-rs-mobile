// The player bar's progress line along its top edge (`shell::player_bar`, §1.4.2): a
// track, the part played in the accent, and while a finger holds it a thicker line, a
// knob and the time under the finger above it. It takes 6 points above the edge and 14
// below it for a finger; let go, it seeks there. Now playing's own (`roomy`) stands in
// its place in the page, thicker, with rounded ends and more room for the finger. Held
// still there, it asks for the point's menu (an A-B loop from or to it, `ab_loop`) and
// doesn't seek; a loop shows on it as the desktop's does.
import { useEffect, useRef, useState } from 'react';
import { Animated, Text, View, processColor } from 'react-native';
import { SongLine } from '../modules/ytm-core';
import { useTheme } from '../theme';
import { useAnimBool } from './anim';
import { fmtTime } from './time';

const LIP = 6;
const BELOW = 14;
/** Now playing's line: this much above and below it for a finger. */
export const ROOMY = 12;
/** A finger still this long, within `STILL` points, holds the line. */
const HOLD_MS = 500;
const STILL = 8;

/** An A-B loop, seconds: `end` is there once it loops (the player's state's `abLoop`). */
export type Loop = { start: number; end: number | null };

export function SeekLine({
  pos,
  total,
  follows,
  held,
  seekable,
  onSeek,
  onTake,
  onHold,
  loop,
  roomy,
}: {
  pos: number;
  total: number;
  /** The song goes on, and the line with it by itself, more often than `pos` comes. */
  follows: boolean;
  /** `pos` isn't where the song is, but where it's been sent: the line waits there. */
  held: boolean;
  seekable: boolean;
  onSeek(secs: number): void;
  /** A finger took the line: it isn't a swipe. */
  onTake?(): void;
  /** A finger held still on the line at `secs`, at that point on the screen. */
  onHold?(secs: number, x: number, y: number): void;
  loop?: Loop | null;
  /** Now playing's line, in the page's flow. */
  roomy?: boolean;
}) {
  const t = useTheme();
  const chrome = t.tokens.preset.chrome;
  const [width, setWidth] = useState(0);
  const [drag, setDrag] = useState<number | null>(null);
  // Where the finger last had the knob: let go, it shrinks there.
  const [knob, setKnob] = useState(0);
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
  const take = (secs: number) => {
    setDrag(secs);
    setKnob(total > 0 ? secs / total : 0);
  };
  // Where the line starts on the screen, from where the finger landed.
  const origin = useRef(0);
  // Where it landed, and whether it was held there (the menu's up: no seek).
  const landed = useRef({ x: 0, y: 0 });
  const menued = useRef(false);
  const holding = useRef<ReturnType<typeof setTimeout> | null>(null);
  const letGo = () => {
    if (holding.current) clearTimeout(holding.current);
    holding.current = null;
  };
  useEffect(() => letGo, []);
  const x = (s: number) => (total > 0 ? Math.min(1, Math.max(0, s / total)) * width : 0);
  const looping = loop && loop.end != null && total > 0 ? { start: x(loop.start), end: x(loop.end) } : null;

  return (
    <View
      style={roomy ? { height: lip + below + px } : { position: 'absolute', left: 0, right: 0, top: -lip, height: lip + below }}
      onLayout={(e) => setWidth(e.nativeEvent.layout.width)}
      onStartShouldSetResponder={() => can}
      onResponderTerminationRequest={() => false}
      onResponderGrant={(e) => {
        onTake?.();
        const { pageX, pageY, locationX } = e.nativeEvent;
        origin.current = pageX - locationX;
        landed.current = { x: pageX, y: pageY };
        menued.current = false;
        const secs = at(locationX);
        take(secs);
        letGo();
        if (onHold)
          holding.current = setTimeout(() => {
            holding.current = null;
            menued.current = true;
            setDrag(null);
            onHold(secs, pageX, pageY);
          }, HOLD_MS);
      }}
      onResponderMove={(e) => {
        if (menued.current) return;
        const { pageX, pageY } = e.nativeEvent;
        if (Math.abs(pageX - landed.current.x) > STILL || Math.abs(pageY - landed.current.y) > STILL) letGo();
        take(at(pageX - origin.current));
      }}
      onResponderRelease={(e) => {
        letGo();
        if (!menued.current) onSeek(at(e.nativeEvent.pageX - origin.current));
        setDrag(null);
      }}
      onResponderTerminate={() => {
        letGo();
        setDrag(null);
      }}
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
        <SongLine color={processColor(t.color.accent)!} follows={follows} part={drag == null && !held ? -1 : frac} style={{ height: '100%' }} />
        {/* Looping: what's before the start dimmed, the stretch it plays in the accent. */}
        {looping ? (
          <>
            <View style={{ position: 'absolute', left: 0, top: 0, bottom: 0, width: Math.min(looping.start, frac * width), backgroundColor: t.shade(0.55) }} />
            <View style={{ position: 'absolute', left: looping.start, top: 0, bottom: 0, width: Math.max(0, looping.end - looping.start), backgroundColor: t.color.accent, opacity: 0.35 }} />
          </>
        ) : null}
      </Animated.View>
      {/* The loop's ends: its start once set, its end once it loops. */}
      {loop && total > 0
        ? [x(loop.start), ...(looping ? [looping.end] : [])].map((mark, i) => (
            <View
              key={i}
              pointerEvents="none"
              style={{ position: 'absolute', left: mark - 1, top: lip - 4, width: 2, height: px + 8, borderRadius: 1, backgroundColor: t.color.accent, opacity: 0.9, borderWidth: 0.5, borderColor: t.shade(0.35) }}
            />
          ))
        : null}
      {can ? (
        <Animated.View
          pointerEvents="none"
          style={{
            position: 'absolute',
            left: (drag == null && !t.tokens.choices.seekKnob ? knob : frac) * width - 7,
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
