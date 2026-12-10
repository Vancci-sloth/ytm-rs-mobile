// The sidebar's pages on a phone (§1.13): Home, Search, Library and Listen together
// along the bottom, with the same icons, lit in the sidebar's style (`shell::nav_bg`) on
// a pill behind the icon. Tapping the page you're on reloads it, as clicking its row does.
import { Pressable, Text, View } from 'react-native';
import { go, tr, useShell, type Page } from '../core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { I, Icon } from './icon';

export const TAB_H = 64;

const TABS: { glyph: string; label: string; page: Page; lit(p: Page): boolean }[] = [
  { glyph: I.HOUSE, label: 'settings-home', page: { kind: 'Home' }, lit: (p) => p.kind === 'Home' },
  // Search has Explore's shelves under its box, as YouTube Music's tab does; a Moods &
  // genres category is one of them.
  { glyph: I.SEARCH, label: 'settings-search', page: { kind: 'Search', id: '' }, lit: (p) => p.kind === 'Search' || p.kind === 'Explore' || p.kind === 'Mood' },
  { glyph: I.LIBRARY, label: 'nav-library', page: { kind: 'Library', id: 'Playlists' }, lit: (p) => p.kind === 'Library' },
  { glyph: I.USERS, label: 'nav-listen-together', page: { kind: 'Jam' }, lit: (p) => p.kind === 'Jam' },
];

export function TabBar({ inset }: { inset: number }) {
  const t = useTheme();
  const frame = useShell();
  const app = t.tokens.preset.app;
  const item = app.nav_item ?? {};
  // `NavStyle`, as the core names it: pill, accent, bar, text, inverse.
  const style = String(app.nav ?? 'pill').toLowerCase();
  const accent = colorOf(t.color.accent);

  return (
    <View style={{ height: TAB_H + inset, paddingBottom: inset, flexDirection: 'row', backgroundColor: t.panel(app.sidebar_alpha ?? 0.28) }}>
      {TABS.map((tab) => {
        // Settings open over the page, the page's tab isn't the one you're on.
        const s = tab.lit(frame.page) && !frame.settingsOpen;
        const dim = colorOf(t.color.textDim);
        const text = colorOf(t.color.text);
        const plain = s ? text : dim;
        const fg = style === 'text' || style === 'accent' ? (s ? accent : dim) : style === 'inverse' ? (s ? colorOf(t.color.onText) : dim) : plain;
        const fill =
          style === 'pill'
            ? s
              ? typeof item.selected_fill === 'string' && item.selected_fill.startsWith('#')
                ? css(withAlpha(colorOf(item.selected_fill), item.selected ?? 0.1))
                : t.glass(item.selected ?? 0.1)
              : 'transparent'
            : style === 'inverse' && s
              ? t.color.text
              : style === 'accent' && s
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
              // As Android's own navigation bar: the icon on a pill that's filled for the
              // page you're on, its name under it.
              <View style={{ alignItems: 'center' }}>
                {/* Drawn anew as it's filled: a view that was clear and then gets a fill
                    shows it without its corners. (Not as it's pressed: taking the view
                    from under the finger ends the touch.) */}
                <View
                  key={s ? 'on' : 'off'}
                  style={{
                    width: 60,
                    height: 30,
                    borderRadius: 15,
                    alignItems: 'center',
                    justifyContent: 'center',
                    backgroundColor: fill,
                    opacity: pressed && !s ? 0.6 : 1,
                  }}
                >
                  {style === 'bar' && s ? (
                    <View style={{ position: 'absolute', bottom: 0, width: item.bar_px ?? 20, height: 3, borderRadius: 2, backgroundColor: t.color.accent }} />
                  ) : null}
                  <Icon glyph={tab.glyph} size={21} color={css(fg)} />
                </View>
                <Text numberOfLines={1} style={[t.font(s ? 'bold' : 'regular', 11), { color: css(style === 'inverse' ? plain : fg), marginTop: 4 }]}>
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
