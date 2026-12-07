// The song and card menus (`widgets::song_menu`, `card_menu_contents`), as the core lists
// them, popped up where they were asked for: a long press is the desktop's right click,
// ⋮ its button. Each row does its act and closes the menu; a tap outside or Back closes it.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { Animated, BackHandler, Pressable, Text, View, useWindowDimensions } from 'react-native';
import { act, menuOf, useInsets, type Card, type MenuItem, type Track } from '../core';
import { useTheme } from '../theme';
import { glyphOf, Icon } from './icon';

type Open = { items: MenuItem[]; x: number; y: number; at: number };

let open: Open | null = null;
const subs = new Set<() => void>();
const set = (o: Open | null) => {
  open = o;
  subs.forEach((f) => f());
};

/** Pop up `of`'s menu at the point pressed (page coordinates). */
export function openMenu(of: { track: Track; album?: string | null } | { card: Card }, x: number, y: number) {
  set({ items: menuOf(of), x, y, at: Date.now() });
}

/** Pop up rows made here (a page's ⋮, a sort's choices) at the point pressed. */
export function openItems(items: MenuItem[], x: number, y: number) {
  set({ items, x, y, at: Date.now() });
}

export const closeMenu = () => set(null);

const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

export function MenuLayer() {
  const t = useTheme();
  const shown = useSyncExternalStore(subscribe, () => open);
  const { width, height } = useWindowDimensions();
  const [size, setSize] = useState({ w: 260, h: 0 });
  const [fade] = useState(() => new Animated.Value(0));
  const insets = useInsets();

  useEffect(() => {
    if (!shown) return;
    fade.setValue(0);
    Animated.timing(fade, { toValue: 1, duration: t.dur(0.12), useNativeDriver: true }).start();
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      closeMenu();
      return true;
    });
    return () => sub.remove();
  }, [shown, fade, t]);

  if (!shown) return null;
  const look = t.tokens.preset.app?.menu_look ?? {};
  const w = Math.min(look.min_px ?? 260, width - 16);
  const rowH = Math.max(look.row_px ?? 36, 26);
  const inset = t.tokens.radius.menuInset ?? 6;
  // Where it was asked for, kept on the screen and off the system bars.
  const left = Math.max(8, Math.min(shown.x, width - w - 8));
  const floor = height - insets.bottom - 8;
  const top = size.h && shown.y + size.h > floor ? Math.max(insets.top + 8, floor - size.h) : shown.y;
  return (
    <View style={{ position: 'absolute', inset: 0 }}>
      <Pressable style={{ position: 'absolute', inset: 0 }} onPress={closeMenu} />
      <Animated.View
        onLayout={(e) => setSize({ w: e.nativeEvent.layout.width, h: e.nativeEvent.layout.height })}
        style={{
          position: 'absolute',
          left,
          top,
          width: w,
          padding: inset,
          borderRadius: t.tokens.radius.menu,
          backgroundColor: t.color.menuSolid,
          opacity: fade,
          elevation: 12,
          shadowColor: '#000',
          shadowOpacity: t.color.popupShadow,
          shadowRadius: 24,
          shadowOffset: { width: 0, height: 8 },
        }}
      >
        {shown.items.map((it, i) =>
          it.divider ? (
            <View key={i} style={{ height: 11, justifyContent: 'center' }}>
              <View style={{ height: 1, marginHorizontal: 8, backgroundColor: t.glassPanel(0.08) }} />
            </View>
          ) : (
            <Pressable
              key={i}
              accessibilityRole="menuitem"
              accessibilityLabel={it.label}
              onPress={() => {
                closeMenu();
                act(it.act);
              }}
              style={({ pressed }) => ({ height: rowH, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: pressed ? t.glass(0.12) : 'transparent', justifyContent: 'center' })}
            >
              <View style={{ position: 'absolute', left: 19 - 9, width: 18, alignItems: 'center' }}>
                {glyphOf(it.glyph) ? (
                  <Icon glyph={glyphOf(it.glyph)!} size={16} color={t.color.textDim} />
                ) : it.choice ? null : (
                  <Text style={[t.font('semibold', 17), { color: t.color.textDim }]}>↗</Text>
                )}
              </View>
              <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text, marginLeft: 40, marginRight: 10 }]}>
                {it.label}
              </Text>
            </Pressable>
          ),
        )}
      </Animated.View>
    </View>
  );
}
