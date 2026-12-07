// What the app has to say (§1.7): one message at a time, centred 18 points above the
// player bar, fading in over secs(0.25) as it rises 14 points, held 4.1 s, fading out
// over secs(0.4). A finger on it holds it. An Undo toast stays 7 s, its Undo at its end.
import { useEffect, useState } from 'react';
import { Animated, Easing, Pressable, Text, View } from 'react-native';
import { dismissToast, tr, undoToast, useToast } from '../core';
import { useTheme } from '../theme';

export function Snackbar({ bottom }: { bottom: number }) {
  const t = useTheme();
  const toast = useToast();
  const look = t.tokens.preset.app.toast_look ?? {};
  const shown = useState(() => new Animated.Value(0))[0];
  const [held, setHeld] = useState(false);

  useEffect(() => {
    if (!toast || held) return;
    // The theme's hold, at least 1.5 s; with an Undo, long enough to reach it (`toast_hold`).
    const secs = Math.max(look.secs ?? 4.1, 1.5);
    const hold = (toast.undo ? Math.max(secs, 7) : secs) * 1000;
    const a = Animated.sequence([
      Animated.timing(shown, { toValue: 1, duration: t.durHand(0.25), easing: Easing.out(Easing.cubic), useNativeDriver: true }),
      Animated.delay(hold),
      Animated.timing(shown, { toValue: 0, duration: t.durHand(0.4), easing: Easing.linear, useNativeDriver: true }),
    ]);
    a.start(({ finished }) => finished && dismissToast());
    return () => a.stop();
  }, [toast, held, shown, t, look.secs]);

  if (!toast) return null;
  return (
    <Animated.View
      pointerEvents="box-none"
      style={{
        position: 'absolute',
        left: 16,
        right: 16,
        bottom: bottom + 18,
        alignItems: 'center',
        opacity: shown,
        transform: [{ translateY: shown.interpolate({ inputRange: [0, 1], outputRange: [14, 0] }) }],
      }}
    >
      <Pressable
        onPressIn={() => {
          setHeld(true);
          shown.setValue(1);
        }}
        onPressOut={() => setHeld(false)}
        style={{
          maxWidth: 520,
          backgroundColor: t.color.menuSolid,
          borderRadius: Math.min(40, Math.max(0, look.radius ?? 12)),
          paddingHorizontal: 18,
          paddingVertical: 12,
          elevation: 8,
          shadowColor: '#000',
          shadowOpacity: 0.45,
          shadowRadius: 24,
          shadowOffset: { width: 0, height: 8 },
        }}
      >
        <View style={{ flexDirection: 'row', alignItems: 'center' }}>
          <Text style={[t.font('regular', 14), { color: t.color.text, flexShrink: 1 }]}>{toast.text}</Text>
          {toast.undo ? (
            <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-undo')} onPress={undoToast} hitSlop={12} style={{ marginLeft: 10 }}>
              <Text style={[t.font('semibold', 14), { color: t.color.text }]}>{tr('ui-undo')}</Text>
            </Pressable>
          ) : null}
        </View>
      </Pressable>
    </Animated.View>
  );
}
