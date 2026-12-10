// The top of the screen on a phone (§1.13): back when there's a page behind, Home's
// logo (the sidebar's), then the account (searching is a tab; its page has the box where
// this bar would be). Forward has no
// button: the way forward is kept, as the desktop keeps it, but a phone has no gesture
// for it.
import { useSyncExternalStore } from 'react';
import { Animated, Image, Pressable, Text, View } from 'react-native';
import { Triangle } from './shapes';
import { go, openSettings, shell, tr, useAccount, useShell } from '../core';
import { useTheme } from '../theme';
import { css, lerpColor, parse } from '../theme/color';
import { I, Icon } from './icon';

export const TOP_H = 56;

/** A page whose picture runs up under the bar (an album, a playlist, an artist): the bar
 * is clear over it, and fills in with the page's `title` once it's scrolled `at` points. */
type Hero = { title: string; at: number };
let hero: Hero | null = null;
const heroSubs = new Set<() => void>();
const heroY = new Animated.Value(0);
export function setTopHero(h: Hero | null) {
  if (h?.title === hero?.title && h?.at === hero?.at) return;
  hero = h;
  if (!h) heroY.setValue(0);
  heroSubs.forEach((f) => f());
}
/** How far the page under the bar has scrolled. */
export const topHeroScroll = (y: number) => heroY.setValue(y);
const heroSubscribe = (f: () => void) => {
  heroSubs.add(f);
  return () => {
    heroSubs.delete(f);
  };
};
/** The search page has its box where the bar would be. */
export const ownTopBar = (kind: string) => kind === 'Search';
/** The pages drawn from the top of the screen, under the bar. */
export const underTopBar = (kind: string) => kind === 'Album' || kind === 'Playlist' || kind === 'Artist';

/** The tabs' pages, and what the bar calls them ('' for Home: its logo says it). */
const ROOTS: Record<string, string | undefined> = { Home: '', Explore: 'nav-explore', Library: 'nav-library', Jam: 'nav-listen-together' };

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

/** The account button (`shell::account_button`): signed in, the account's picture on a
 * disc of the accent darkened, or its name's first letter; signed out, a person on glass.
 * It opens Settings › Account. */
function AccountButton() {
  const t = useTheme();
  const a = useAccount();
  const r = 18;
  const initial = a.name ? [...a.name][0] : '?';
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={tr('settings-account')} onPress={() => openSettings('Account')} hitSlop={4} style={{ width: 40, height: 40, alignItems: 'center', justifyContent: 'center' }}>
      <View
        style={{
          width: 2 * r,
          height: 2 * r,
          borderRadius: r,
          overflow: 'hidden',
          alignItems: 'center',
          justifyContent: 'center',
          backgroundColor: a.signedIn ? css(lerpColor(parse(t.color.accent), [0, 0, 0, 255], 0.35)) : t.glass(0.12),
        }}
      >
        {!a.signedIn ? (
          <Icon glyph={I.USER} size={18} color={t.color.textDim} />
        ) : a.avatar ? (
          <Image source={{ uri: a.avatar }} style={{ width: 2 * r, height: 2 * r }} />
        ) : (
          <Text style={[t.font('bold', 16), { color: '#ffffff' }]}>{initial}</Text>
        )}
      </View>
    </Pressable>
  );
}

export function TopBar({ inset }: { inset: number }) {
  const t = useTheme();
  const frame = useShell();
  const over = useSyncExternalStore(heroSubscribe, () => hero);
  const page = frame.page;
  const logo = t.tokens.preset.app.top_bar ?? {};
  // The pages the tabs lead to have no way back shown (Android's Back still goes back):
  // they say what they are instead, Home with the logo.
  const root = !frame.settingsOpen && ROOTS[page.kind];
  const back = frame.settingsOpen || (frame.canGoBack && root == null);
  // The other pages draw their own title, as the desktop's `page_title`.
  const title = frame.settingsOpen ? frame.settingsTitle : root ? tr(root) : '';
  // Over a page's picture: clear, then filled in with its title as the picture leaves.
  const clear = !frame.settingsOpen && underTopBar(page.kind);
  const filled = over && clear ? heroY.interpolate({ inputRange: [Math.max(0, over.at - 48), Math.max(1, over.at)], outputRange: [0, 1], extrapolate: 'clamp' }) : null;
  return (
    <View style={{ paddingTop: inset }}>
      {clear ? <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, backgroundColor: t.color.bg, opacity: filled ?? 0 }} /> : null}
      <View style={{ height: TOP_H, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 8 }}>
        {back ? <Button glyph={I.CHEVRON_LEFT} label={tr('nav-back')} onPress={() => shell({ type: 'Back' })} /> : <View style={{ width: 8 }} />}
        {page.kind === 'Home' && !frame.settingsOpen ? (
          <Pressable onPress={() => go({ kind: 'Home' })} style={{ flexDirection: 'row', alignItems: 'center', marginLeft: 4 }}>
            <Logo />
            <Text style={[t.font('bold', logo.logo_text ? 17 : 22), { color: t.color.text, marginLeft: 8 }]}>{logo.logo_text || 'Music'}</Text>
          </Pressable>
        ) : filled && over ? (
          <Animated.Text numberOfLines={1} style={[t.font('bold', 18), { color: t.color.text, marginLeft: 4, flexShrink: 1, opacity: filled }]}>
            {over.title}
          </Animated.Text>
        ) : (
          <Text numberOfLines={1} style={[t.font('bold', root ? 24 : 20), { color: t.color.text, marginLeft: 4, flexShrink: 1 }]}>
            {title}
          </Text>
        )}
        <View style={{ flex: 1 }} />
        {frame.settingsOpen ? null : (
<AccountButton />
        )}
      </View>
    </View>
  );
}
