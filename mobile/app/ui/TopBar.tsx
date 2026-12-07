// The top of the screen on a phone (§1.13): back when there's a page behind, the
// page's name (Home has the sidebar's logo), then search and the account. Forward has no
// button: the way forward is kept, as the desktop keeps it, but a phone has no gesture
// for it.
import { Pressable, Text, View } from 'react-native';
import { Triangle } from './shapes';
import { go, shell, tr, useShell, type Page } from '../core';
import { useTheme } from '../theme';
import { I, Icon } from './icon';

export const TOP_H = 56;

/** The sidebar's logo mark: a red disc with a white ring and play triangle (`shell.rs:599`). */
function Logo() {
  return (
    <View style={{ width: 32, height: 32, borderRadius: 16, backgroundColor: 'rgb(255,48,72)' }}>
      <View style={{ position: 'absolute', left: 16 - 9.5 - 0.8, top: 16 - 9.5 - 0.8, width: 2 * 10.3, height: 2 * 10.3, borderRadius: 10.3, borderWidth: 1.6, borderColor: '#ffffff' }} />
      <View style={{ position: 'absolute', left: 0.5, top: 0, width: 32, height: 32 }}>
        <Triangle r={4.6} color="#ffffff" box={32} />
      </View>
    </View>
  );
}

/** A page's name, where it has one before it loads. */
export function pageTitle(page: Page): string {
  switch (page.kind) {
    case 'Explore':
    case 'Mood':
      return tr('nav-explore');
    case 'Library':
      return tr('nav-library');
    case 'Jam':
      return tr('nav-listen-together');
    case 'Search':
      return page.id;
    default:
      return '';
  }
}

function Button({ glyph, label, onPress }: { glyph: string; label: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      hitSlop={4}
      style={({ pressed }) => ({ width: 40, height: 40, borderRadius: 20, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.08) : 'transparent' })}
    >
      <Icon glyph={glyph} size={glyph === I.CIRCLE_USER ? 24 : 20} />
    </Pressable>
  );
}

export function TopBar() {
  const t = useTheme();
  const frame = useShell();
  const page = frame.page;
  const logo = t.tokens.preset.app.top_bar ?? {};
  const back = frame.settingsOpen || frame.canGoBack;
  const title = frame.settingsOpen ? tr('settings-title') : pageTitle(page);
  return (
    <View style={{ height: TOP_H, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8 }}>
      {back ? <Button glyph={I.CHEVRON_LEFT} label={tr('nav-back')} onPress={() => shell({ type: 'Back' })} /> : <View style={{ width: 8 }} />}
      {page.kind === 'Home' && !frame.settingsOpen ? (
        <Pressable onPress={() => go({ kind: 'Home' })} style={{ flexDirection: 'row', alignItems: 'center', marginLeft: 4 }}>
          <Logo />
          <Text style={[t.font('bold', logo.logo_text ? 17 : 22), { color: t.color.text, marginLeft: 8 }]}>{logo.logo_text || 'Music'}</Text>
        </Pressable>
      ) : (
        <Text numberOfLines={1} style={[t.font('bold', 20), { color: t.color.text, marginLeft: 4, flexShrink: 1 }]}>
          {title}
        </Text>
      )}
      <View style={{ flex: 1 }} />
      {frame.settingsOpen ? null : (
        <>
          <Button glyph={I.SEARCH} label={tr('nav-search-music')} onPress={() => go({ kind: 'Search', id: '' })} />
          <Button glyph={I.CIRCLE_USER} label={tr('settings-account')} onPress={() => go({ kind: 'Settings' })} />
        </>
      )}
    </View>
  );
}
