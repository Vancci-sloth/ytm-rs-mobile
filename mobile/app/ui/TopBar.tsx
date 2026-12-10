// The top of the screen on a phone (§1.13): back when there's a page behind, Home's
// logo (the sidebar's), then the account (searching is a tab; its page has the box where
// this bar would be). Forward has no
// button: the way forward is kept, as the desktop keeps it, but a phone has no gesture
// for it.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { Animated, Image, Pressable, Text, View, type GestureResponderEvent } from 'react-native';
import { Triangle } from './shapes';
import { go, shell, tr, useAccount, useShell } from '../core';
import { openAccount } from './Account';
import { useTheme } from '../theme';
import { css, lerpColor, parse } from '../theme/color';
import { I, Icon, M, MIcon } from './icon';

export const TOP_H = 48;

/** A page whose picture runs up under the bar (an album, a playlist, an artist): the bar
 * is clear over it, and fills in with the page's `title` once it's scrolled `at` points.
 * `more`: the page's ⋮, at the bar's end where the account would be. */
type Hero = { title: string; at: number; more?(x: number, y: number): void };
let hero: Hero | null = null;
const heroSubs = new Set<() => void>();
const heroY = new Animated.Value(0);
export function setTopHero(h: Hero | null) {
  if (h?.title === hero?.title && h?.at === hero?.at && !h?.more === !hero?.more) {
    // The same page: its ⋮ may list something else now.
    if (hero && h) hero.more = h.more;
    return;
  }
  hero = h;
  if (!h) heroY.setValue(0);
  heroSubs.forEach((f) => f());
}
/** How far the page under the bar has scrolled. */
export const topHeroScroll = (y: number) => heroY.setValue(y);
/** The same, to animate by. */
export const topScrollY: Animated.Value = heroY;
/** Whether the page under the bar has scrolled past `y`: its big Play has left the screen,
 * and one floats in its place. */
export function useScrolledPast(y: number) {
  // How far it had scrolled when last told, kept with the mark it's held against.
  const [seen, setSeen] = useState(0);
  useEffect(() => {
    const id = heroY.addListener(({ value }) => setSeen(value > y ? y + 1 : 0));
    return () => heroY.removeListener(id);
  }, [y]);
  return seen > y;
}
const heroSubscribe = (f: () => void) => {
  heroSubs.add(f);
  return () => {
    heroSubs.delete(f);
  };
};
/** What a page further in is called, beside the way back (YouTube Music's toolbar title). */
let named = '';
const setTopTitle = (s: string) => {
  if (s === named) return;
  named = s;
  heroSubs.forEach((f) => f());
};
/** The page drawing names itself in the bar while it's shown. */
export function useTopTitle(title: string) {
  useEffect(() => {
    setTopTitle(title);
    return () => setTopTitle('');
  }, [title]);
}
/** The search page has its box where the bar would be. */
export const ownTopBar = (kind: string) => kind === 'Search';
/** The pages drawn from the top of the screen, under the bar. */
export const underTopBar = (kind: string) => kind === 'Album' || kind === 'Playlist' || kind === 'Artist';

/** The tabs' pages, and what the bar calls them ('' for Home: its logo says it). */
const ROOTS: Record<string, string | undefined> = { Home: '', Library: 'nav-library', Jam: 'nav-listen-together' };

/** The sidebar's logo mark: a red disc with a white ring and play triangle (`shell.rs:599`). */
function Logo() {
  // 26 points across, as YouTube Music's: the sidebar's 32-point mark, scaled.
  const k = 26 / 32;
  return (
    <View style={{ width: 26, height: 26, borderRadius: 13, backgroundColor: 'rgb(255,0,51)' }}>
      <View style={{ position: 'absolute', left: 13 - 10.3 * k, top: 13 - 10.3 * k, width: 20.6 * k, height: 20.6 * k, borderRadius: 10.3 * k, borderWidth: 1.4, borderColor: '#ffffff' }} />
      <View style={{ position: 'absolute', left: 0.4, top: 0, width: 26, height: 26 }}>
        <Triangle r={4.6 * k} color="#ffffff" box={26} />
      </View>
    </View>
  );
}

/** One of the bar's icons: 24 points in a 48-point square (Back's is 56 wide). */
function Button({ glyph, label, onPress, wide }: { glyph: string; label: string; onPress(e: GestureResponderEvent): void; wide?: boolean }) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      style={({ pressed }) => ({ width: wide ? 56 : 48, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}
    >
      <MIcon glyph={glyph} size={24} />
    </Pressable>
  );
}

/** The account button (`shell::account_button`): signed in, the account's picture on a
 * disc of the accent darkened, or its name's first letter; signed out, a person on glass.
 * It opens the account's page (./Account). */
function AccountButton() {
  const t = useTheme();
  const a = useAccount();
  const r = 16;
  const initial = a.name ? [...a.name][0] : '?';
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={tr('settings-account')} onPress={openAccount} hitSlop={4} style={{ width: 52, height: 48, paddingRight: 4, alignItems: 'center', justifyContent: 'center' }}>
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
          <Icon glyph={I.USER} size={16} color={t.color.textDim} />
        ) : a.avatar ? (
          <Image source={{ uri: a.avatar }} style={{ width: 2 * r, height: 2 * r }} />
        ) : (
          <Text style={[t.font('bold', 14), { color: '#ffffff' }]}>{initial}</Text>
        )}
      </View>
    </Pressable>
  );
}

export function TopBar({ inset }: { inset: number }) {
  const t = useTheme();
  const frame = useShell();
  const over = useSyncExternalStore(heroSubscribe, () => hero);
  const name = useSyncExternalStore(heroSubscribe, () => named);
  const page = frame.page;
  const logo = t.tokens.preset.app.top_bar ?? {};
  // The pages the tabs lead to have no way back shown (Android's Back still goes back):
  // they say what they are instead, Home with the logo.
  // What was played is a page of its own, come to from Library or the account.
  const history = !frame.settingsOpen && page.kind === 'Library' && page.id === 'History';
  const root = frame.settingsOpen || history ? undefined : ROOTS[page.kind];
  const back = frame.settingsOpen || (frame.canGoBack && root == null);
  // The other pages name themselves (`useTopTitle`), or draw their own title.
  const title = frame.settingsOpen ? frame.settingsTitle : history ? tr('nav-history') : root ? tr(root) : name;
  // Over a page's picture: clear, then filled in with its title as the picture leaves.
  const clear = !frame.settingsOpen && underTopBar(page.kind);
  const filled = over && clear ? heroY.interpolate({ inputRange: [Math.max(0, over.at - 48), Math.max(1, over.at)], outputRange: [0, 1], extrapolate: 'clamp' }) : null;
  return (
    <View style={{ paddingTop: inset }}>
      {clear ? <Animated.View pointerEvents="none" style={{ position: 'absolute', inset: 0, backgroundColor: t.color.bg, opacity: filled ?? 0 }} /> : null}
      <View style={{ height: TOP_H, flexDirection: 'row', alignItems: 'center' }}>
        {back ? <Button wide glyph={M.BACK} label={tr('nav-back')} onPress={() => shell({ type: 'Back' })} /> : <View style={{ width: 16 }} />}
        {page.kind === 'Home' && !frame.settingsOpen ? (
          <Pressable onPress={() => go({ kind: 'Home' })} style={{ flexDirection: 'row', alignItems: 'center' }}>
            <Logo />
            {/* The wordmark: bold and narrow, close against the mark. */}
            <Text allowFontScaling={false} style={[t.font('bold', logo.logo_text ? 17 : 21), { color: t.color.text, marginLeft: 3, letterSpacing: -0.8, lineHeight: 26, transform: [{ scaleX: 0.86 }], transformOrigin: 'left' }]}>
              {logo.logo_text || 'Music'}
            </Text>
          </Pressable>
        ) : filled && over ? (
          <Animated.Text numberOfLines={1} style={[t.font('regular', 20), { color: t.color.text, flexShrink: 1, opacity: filled }]}>
            {over.title}
          </Animated.Text>
        ) : (
          // A tab's page says its name big, bold and narrow; a page further in, plainly and
          // 72 points in, after its way back.
          <Text numberOfLines={1} style={[t.font(root ? 'bold' : 'regular', root ? 24 : 20), { color: t.color.text, flexShrink: 1 }, root ? { letterSpacing: -0.6, transform: [{ scaleX: 0.86 }], transformOrigin: 'left' } : { marginLeft: 16 }]}>
            {title}
          </Text>
        )}
        <View style={{ flex: 1 }} />
        {frame.settingsOpen ? null : clear ? (
          over?.more ? (
            <View style={{ marginRight: 4 }}>
              <Button glyph={M.MORE_VERT} label={tr('ui-more-options')} onPress={(e) => over.more?.(e.nativeEvent.pageX, e.nativeEvent.pageY)} />
            </View>
          ) : null
        ) : (
          <>
            {/* Library has what was played and searching beside the account, as YouTube Music's. */}
            {page.kind === 'Library' && !history ? (
              <>
                <Button glyph={M.HISTORY} label={tr('nav-history')} onPress={() => go({ kind: 'Library', id: 'History' })} />
                <Button glyph={M.SEARCH} label={tr('settings-search')} onPress={() => go({ kind: 'Search', id: '' })} />
              </>
            ) : null}
            <AccountButton />
          </>
        )}
      </View>
    </View>
  );
}
