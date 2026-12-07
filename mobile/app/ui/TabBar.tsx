// The sidebar's pages on a phone (§1.13): Home, Explore, Library and Listen together
// along the bottom, with the same icons, lit as the sidebar lights its rows
// (`shell::nav_bg`). Tapping the page you're on reloads it, as clicking its row does.
import { Pressable, Text, View } from 'react-native';
import { go, tr, useShell, type Page } from '../core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { I, Icon } from './icon';

export const TAB_H = 64;

const TABS: { glyph: string; label: string; page: Page; lit(p: Page): boolean }[] = [
  { glyph: I.HOUSE, label: 'settings-home', page: { kind: 'Home' }, lit: (p) => p.kind === 'Home' },
  // A Moods & genres category is one of Explore's.
  { glyph: I.COMPASS, label: 'nav-explore', page: { kind: 'Explore' }, lit: (p) => p.kind === 'Explore' || p.kind === 'Mood' },
  { glyph: I.LIBRARY, label: 'nav-library', page: { kind: 'Library', id: 'Playlists' }, lit: (p) => p.kind === 'Library' },
  { glyph: I.USERS, label: 'nav-listen-together', page: { kind: 'Jam' }, lit: (p) => p.kind === 'Jam' },
];

export function TabBar({ inset }: { inset: number }) {
  const t = useTheme();
  const frame = useShell();
  const app = t.tokens.preset.app;
  const item = app.nav_item ?? {};
  const radius = item.radius ?? Math.min(16, Math.max(4, (t.tokens.preset.chrome.radius ?? 18) * 0.6));
  const style: string = app.nav ?? 'Pill';
  const accent = colorOf(t.color.accent);

  return (
    <View style={{ height: TAB_H + inset, paddingBottom: inset, flexDirection: 'row', backgroundColor: t.panel(app.sidebar_alpha ?? 0.28) }}>
      {TABS.map((tab) => {
        // Settings open over the page, the page's tab isn't the one you're on.
        const s = tab.lit(frame.page) && !frame.settingsOpen;
        const dim = colorOf(t.color.textDim);
        const text = colorOf(t.color.text);
        const plain = s ? text : dim;
        const fg = style === 'Text' || style === 'Accent' ? (s ? accent : dim) : style === 'Inverse' ? (s ? colorOf(t.color.onText) : dim) : plain;
        const fill =
          style === 'Pill'
            ? s
              ? typeof item.selected_fill === 'string' && item.selected_fill.startsWith('#')
                ? css(withAlpha(colorOf(item.selected_fill), item.selected ?? 0.1))
                : t.glass(item.selected ?? 0.1)
              : 'transparent'
            : style === 'Inverse' && s
              ? t.color.text
              : style === 'Accent' && s
                ? css(withAlpha(accent, 0.22))
                : 'transparent';
        return (
          <Pressable
            key={tab.label}
            accessibilityRole="tab"
            accessibilityState={{ selected: s }}
            accessibilityLabel={tr(tab.label)}
            onPress={() => go(tab.page)}
            style={{ flex: 1, alignItems: 'center', justifyContent: 'center' }}
          >
            {({ pressed }) => (
              <View
                style={{
                  minWidth: 64,
                  height: 52,
                  paddingHorizontal: 8,
                  borderRadius: radius,
                  alignItems: 'center',
                  justifyContent: 'center',
                  backgroundColor: pressed && !s ? t.glass(item.hover ?? 0.05) : fill,
                }}
              >
                {style === 'Bar' && s ? (
                  <View style={{ position: 'absolute', left: 1, width: 3, height: item.bar_px ?? 20, borderRadius: 2, backgroundColor: t.color.accent }} />
                ) : null}
                {/* As on a labelled rail: the icon over a small label. */}
                <Icon glyph={tab.glyph} size={19} color={css(fg)} />
                <Text numberOfLines={1} style={[t.font(s ? 'semibold' : 'regular', 10.5), { color: css(fg), marginTop: 5 }]}>
                  {tr(tab.label)}
                </Text>
              </View>
            )}
          </Pressable>
        );
      })}
    </View>
  );
}
