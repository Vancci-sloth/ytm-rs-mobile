// A sheet up from the screen's foot, as YouTube Music's: a grabber, its name in bold, then
// what it holds. One that stands in from the sides holds a few choices (New, in Library);
// one across the screen holds a list with its own foot (Add to playlist). Pulling its head
// down or a tap outside closes it; Back is its owner's.
import { useEffect, useMemo, useState, useSyncExternalStore, type ReactNode } from 'react';
import { Animated, BackHandler, Dimensions, Easing, Keyboard, PanResponder, Pressable, Text, View, useWindowDimensions, type KeyboardMetrics } from 'react-native';
import { tr, useInsets } from '../core';
import { useTheme } from '../theme';
import { MIcon } from './icon';

/** Slide the sheet away, then do `then`. */
export type Leave = (then?: () => void) => void;

const EDGE = 8;

// From the keyboard's top to the window's foot: its own height leaves out the system's bar
// under it.
const covered = (m?: KeyboardMetrics | null) => (m ? Math.max(m.height, Dimensions.get('window').height - m.screenY) : 0);

/** How much of the screen's foot the keyboard covers: the window doesn't shrink for it. */
export function useKeyboard() {
  const [h, setH] = useState(() => (Keyboard.isVisible() ? covered(Keyboard.metrics()) : 0));
  useEffect(() => {
    const show = Keyboard.addListener('keyboardDidShow', (e) => setH(covered(e.endCoordinates)));
    const hide = Keyboard.addListener('keyboardDidHide', () => setH(0));
    return () => {
      show.remove();
      hide.remove();
    };
  }, []);
  return h;
}

export function BottomSheet({ title, right, floating, onClose, children }: { title: string; right?: ReactNode; floating?: boolean; onClose(): void; children(leave: Leave): ReactNode }) {
  const t = useTheme();
  const { height } = useWindowDimensions();
  const insets = useInsets();
  // 0 down, 1 up; `drag` is the finger pulling it down.
  const [up] = useState(() => new Animated.Value(0));
  const [drag] = useState(() => new Animated.Value(0));

  useEffect(() => {
    Animated.timing(up, { toValue: 1, duration: t.dur(0.24), easing: Easing.out(Easing.cubic), useNativeDriver: true }).start();
  }, [up, t]);
  const leave: Leave = (then) =>
    Animated.timing(up, { toValue: 0, duration: t.dur(0.16), easing: Easing.in(Easing.quad), useNativeDriver: true }).start(() => {
      onClose();
      then?.();
    });

  const pull = useMemo(
    () =>
      PanResponder.create({
        onMoveShouldSetPanResponder: (_e, g) => g.dy > 6 && Math.abs(g.dy) > Math.abs(g.dx),
        onPanResponderMove: (_e, g) => drag.setValue(Math.max(0, g.dy)),
        onPanResponderRelease: (_e, g) => {
          if (g.dy > 90 || g.vy > 0.6) leave();
          else Animated.timing(drag, { toValue: 0, duration: 140, useNativeDriver: true }).start();
        },
        onPanResponderTerminate: () => drag.setValue(0),
      }),
    // `leave` only reads what never changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [drag],
  );

  const keys = useKeyboard();
  const foot = Math.max(insets.bottom, keys);
  const room = height - insets.top - 48 - (keys ? keys : 0);
  return (
    <View style={{ position: 'absolute', inset: 0, justifyContent: 'flex-end' }}>
      <Animated.View style={{ position: 'absolute', inset: 0, backgroundColor: 'rgba(0,0,0,0.6)', opacity: up }}>
        <Pressable accessibilityLabel={tr('ui-close')} style={{ flex: 1 }} onPress={() => leave()} />
      </Animated.View>
      <Animated.View
        style={{
          maxHeight: floating ? room - insets.bottom - EDGE : Math.min(room, Math.round(height * 0.61)) + foot,
          marginHorizontal: floating ? EDGE : 0,
          marginBottom: floating ? foot + EDGE : 0,
          paddingBottom: floating ? EDGE : foot,
          borderTopLeftRadius: 12,
          borderTopRightRadius: 12,
          borderBottomLeftRadius: floating ? 12 : 0,
          borderBottomRightRadius: floating ? 12 : 0,
          overflow: 'hidden',
          backgroundColor: t.color.menuSolid,
          elevation: 16,
          transform: [{ translateY: Animated.add(up.interpolate({ inputRange: [0, 1], outputRange: [height, 0] }), drag) }],
        }}
      >
        <View {...pull.panHandlers} style={{ height: floating ? 72 : 64 }}>
          <View style={{ alignSelf: 'center', marginTop: 8, width: 40, height: 4, borderRadius: 2, backgroundColor: t.glass(0.36) }} />
          <View style={{ position: 'absolute', left: 16, right: 4, top: 14, height: 48, flexDirection: 'row', alignItems: 'center' }}>
            <Text numberOfLines={1} style={[t.font('bold', 20), { flex: 1, color: t.color.text }]}>
              {title}
            </Text>
            {right}
          </View>
        </View>
        {children(leave)}
      </Animated.View>
    </View>
  );
}

/** One of a sheet's choices: what it makes, and a line about it. */
export type Choice = { glyph: string; label: string; sub: string; onPress(): void };
type Shown = { title: string; rows: Choice[]; at: number };

let shown: Shown | null = null;
const subs = new Set<() => void>();
const set = (s: Shown | null) => {
  shown = s;
  subs.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

/** Bring up a sheet of choices under `title`. */
export const openChoices = (title: string, rows: Choice[]) => set({ title, rows, at: Date.now() });

export function ChoiceLayer() {
  const t = useTheme();
  const s = useSyncExternalStore(subscribe, () => shown);
  useEffect(() => {
    if (!s) return;
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      set(null);
      return true;
    });
    return () => sub.remove();
  }, [s]);
  if (!s) return null;
  return (
    <BottomSheet key={s.at} title={s.title} floating onClose={() => set(null)}>
      {(leave) =>
        s.rows.map((r, i) => (
          <Pressable
            key={i}
            accessibilityRole="menuitem"
            accessibilityLabel={r.label}
            onPress={() => leave(r.onPress)}
            style={({ pressed }) => ({ height: 72, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 16, backgroundColor: pressed ? t.glass(0.1) : 'transparent' })}
          >
            <MIcon glyph={r.glyph} size={24} color={t.color.text} />
            <View style={{ flex: 1, marginLeft: 24 }}>
              <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text, lineHeight: 22 }]}>
                {r.label}
              </Text>
              <Text numberOfLines={1} style={[t.font('regular', 12), { color: t.color.textDim, lineHeight: 16, marginTop: 3 }]}>
                {r.sub}
              </Text>
            </View>
          </Pressable>
        ))
      }
    </BottomSheet>
  );
}
