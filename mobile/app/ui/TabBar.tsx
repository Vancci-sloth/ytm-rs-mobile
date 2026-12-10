// The sidebar's pages on a phone (§1.13): Home, Search, Library and Listen together
// along the bottom, laid out as YouTube Music's own bar: 48 points tall, a 24-point icon
// with its name under it, the icon filled for the page you're on. Tapping the page you're
// on reloads it, as clicking its row does.
import { Pressable, Text, View } from 'react-native';
import { go, tr, useShell, type Page } from '../core';
import { useTheme } from '../theme';
import { barFill } from './Bar';
import { M, MIcon } from './icon';

export const TAB_H = 48;

const TABS: { glyph: string; off?: string; label: string; page: Page; lit(p: Page): boolean }[] = [
  { glyph: M.HOME, label: 'settings-home', page: { kind: 'Home' }, lit: (p) => p.kind === 'Home' },
  // Search has Explore's shelves under its box, as YouTube Music's tab does; a Moods &
  // genres category is one of them.
  { glyph: M.SEARCH, label: 'settings-search', page: { kind: 'Search', id: '' }, lit: (p) => p.kind === 'Search' || p.kind === 'Explore' || p.kind === 'Mood' },
  { glyph: M.BOOKMARK, label: 'nav-library', page: { kind: 'Library', id: 'Playlists' }, lit: (p) => p.kind === 'Library' },
  { glyph: M.GROUP, label: 'nav-listen-together', page: { kind: 'Jam' }, lit: (p) => p.kind === 'Jam' },
];

export function TabBar({ inset }: { inset: number }) {
  const t = useTheme();
  const frame = useShell();
  // `NavStyle`, as the core names it: a theme that lights its entries in the accent does here too.
  const style = String(t.tokens.preset.app.nav ?? 'pill').toLowerCase();
  const lit = style === 'text' || style === 'accent' ? t.color.accent : t.color.text;

  return (
    <View style={{ height: TAB_H + inset, paddingBottom: inset, flexDirection: 'row', backgroundColor: barFill(t) }}>
      {TABS.map((tab) => {
        // Settings open over the page, the page's tab isn't the one you're on.
        const s = tab.lit(frame.page) && !frame.settingsOpen;
        const fg = s ? lit : t.color.text;
        return (
          <Pressable
            key={tab.label}
            accessibilityRole="tab"
            accessibilityState={{ selected: s }}
            accessibilityLabel={tr(tab.label)}
            onPress={() => go(tab.page)}
            android_ripple={{ color: t.glass(0.12), borderless: true, radius: 44 }}
            style={{ flex: 1, alignItems: 'center', paddingTop: 6 }}
          >
            <MIcon glyph={s ? tab.glyph : (tab.off ?? tab.glyph)} size={24} filled={s} color={fg} />
            <Text numberOfLines={1} allowFontScaling={false} style={[t.font('regular', 10), { color: fg, lineHeight: 14, marginTop: 1 }]}>
              {tr(tab.label)}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );
}
