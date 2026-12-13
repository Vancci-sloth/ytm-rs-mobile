// An album's cover, big, over the dimmed page (`dialogs::draw_album_cover`): it grows in
// from two thirds of its size, leans toward the finger held on it, and Close (or Back, or a
// tap beside it) puts it away. The desktop grays a picture of the page behind; a phone
// dims the page as the desktop does when it has none.
import { useEffect, useMemo, useRef, useState } from 'react';
import { Animated, Easing, Modal, Pressable, View, useWindowDimensions, type GestureResponderEvent } from 'react-native';
import { tr, type Thumb } from '../core';
import { useTheme } from '../theme';
import { Pill } from './controls';
import { Cover } from './Cover';

/** How far it leans at the most, in degrees (0.16 of a radian). */
const LEAN = 9;

export function CoverPreview({ thumbs, open, onClose }: { thumbs: Thumb[]; open: boolean; onClose(): void }) {
  const t = useTheme();
  const { width, height } = useWindowDimensions();
  const side = Math.max(32, Math.min(width - 72, height - 108, 800));
  const [shown] = useState(() => new Animated.Value(0));
  const [lean] = useState(() => new Animated.ValueXY({ x: 0, y: 0 }));
  const closing = useRef(false);
  useEffect(() => {
    if (!open) return;
    closing.current = false;
    shown.setValue(0);
    lean.setValue({ x: 0, y: 0 });
    const a = Animated.timing(shown, { toValue: 1, duration: t.dur(0.32), easing: Easing.out(Easing.cubic), useNativeDriver: true });
    a.start();
    return () => a.stop();
  }, [open, shown, lean, t]);
  const close = () => {
    if (closing.current) return;
    closing.current = true;
    Animated.timing(shown, { toValue: 0, duration: t.dur(0.28), easing: Easing.inOut(Easing.cubic), useNativeDriver: true }).start(() => onClose());
  };
  // Toward the finger: where it is from the cover's middle, a half side being all the way.
  const toward = (e: GestureResponderEvent) => {
    const x = Math.max(-1, Math.min(1, (e.nativeEvent.locationX - side / 2) / (side / 2)));
    const y = Math.max(-1, Math.min(1, (e.nativeEvent.locationY - side / 2) / (side / 2)));
    Animated.timing(lean, { toValue: { x, y }, duration: t.dur(0.14), useNativeDriver: true }).start();
  };
  const level = () => Animated.timing(lean, { toValue: { x: 0, y: 0 }, duration: t.dur(0.14), useNativeDriver: true }).start();
  const s = useMemo(
    () => ({
      scale: shown.interpolate({ inputRange: [0, 1], outputRange: [0.68, 1] }),
      rotateY: lean.x.interpolate({ inputRange: [-1, 1], outputRange: [`${-LEAN}deg`, `${LEAN}deg`] }),
      rotateX: lean.y.interpolate({ inputRange: [-1, 1], outputRange: [`${LEAN}deg`, `${-LEAN}deg`] }),
    }),
    [shown, lean],
  );
  const radius = Math.min(40, Math.max(0, t.tokens.radius.card + 2)) * (side / 232);
  return (
    <Modal visible={open} transparent animationType="none" statusBarTranslucent onRequestClose={close}>
      <Animated.View style={{ flex: 1, opacity: shown }}>
        <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-close')} onPress={close} style={{ position: 'absolute', inset: 0, backgroundColor: t.shade(0.6) }} />
        <View pointerEvents="box-none" style={{ flex: 1, alignItems: 'center', justifyContent: 'center' }}>
          <Animated.View
            accessible
            accessibilityLabel={tr('ui-preview-album-cover')}
            onStartShouldSetResponder={() => true}
            onResponderGrant={toward}
            onResponderMove={toward}
            onResponderRelease={level}
            onResponderTerminate={level}
            style={{ width: side, height: side, borderRadius: radius, overflow: 'hidden', transform: [{ perspective: 900 }, { scale: s.scale }, { rotateX: s.rotateX }, { rotateY: s.rotateY }] }}
          >
            <View pointerEvents="none">
              <Cover thumbs={thumbs} side={side} radius={radius} />
            </View>
          </Animated.View>
          <View style={{ marginTop: 14 }}>
            <Pill label={tr('ui-close')} primary onPress={close} />
          </View>
        </View>
      </Animated.View>
    </Modal>
  );
}
