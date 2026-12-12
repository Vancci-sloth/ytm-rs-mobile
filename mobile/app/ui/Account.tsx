// The account's page, from the top bar's picture (YouTube Music's "Account"): who's signed
// in, then where the picture leads: what's downloaded, what was played, Your Recap, a transfer from
// Spotify, Settings. It covers the whole screen, the player and the tabs too, and Back or
// its X closes it.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { Animated, BackHandler, Image, Pressable, Text, View } from 'react-native';
import { act, go, openSettings, tr, useAccount, useInsets } from '../core';
import { useTheme } from '../theme';
import { css, lerpColor, parse } from '../theme/color';
import { M, MIcon } from './icon';

let shown = false;
const subs = new Set<() => void>();
const set = (on: boolean) => {
  if (on === shown) return;
  shown = on;
  subs.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};
export const openAccount = () => set(true);

/** One of the page's rows: 48 tall, its icon at the gutter, its name 56 points in. */
function Row({ glyph, label, onPress }: { glyph: string; label: string; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} android_ripple={{ color: t.glass(0.1) }} style={{ height: 48, flexDirection: 'row', alignItems: 'center', paddingLeft: 16 }}>
      <MIcon glyph={glyph} size={24} />
      <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text, marginLeft: 16, flex: 1 }]}>
        {label}
      </Text>
    </Pressable>
  );
}

function Page() {
  const t = useTheme();
  const insets = useInsets();
  const a = useAccount();
  const [rise] = useState(() => new Animated.Value(0));
  useEffect(() => {
    Animated.timing(rise, { toValue: 1, duration: t.dur(0.16), useNativeDriver: true }).start();
  }, [rise, t]);
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      set(false);
      return true;
    });
    return () => sub.remove();
  }, []);
  // Each row closes the page as it goes where it leads.
  const to = (f: () => void) => () => {
    set(false);
    f();
  };
  const initial = a.name ? [...a.name][0] : '?';
  return (
    <Animated.View style={{ position: 'absolute', inset: 0, backgroundColor: t.color.bg, paddingTop: insets.top, paddingBottom: insets.bottom, opacity: rise, transform: [{ translateY: rise.interpolate({ inputRange: [0, 1], outputRange: [24, 0] }) }] }}>
      <View style={{ height: 48, flexDirection: 'row', alignItems: 'center' }}>
        <Pressable accessibilityRole="button" accessibilityLabel={tr('ui-close')} onPress={() => set(false)} style={({ pressed }) => ({ width: 56, height: 48, alignItems: 'center', justifyContent: 'center', opacity: pressed ? 0.6 : 1 })}>
          <MIcon glyph={M.CLOSE} size={24} />
        </Pressable>
        <Text numberOfLines={1} style={[t.font('regular', 20), { color: t.color.text, marginLeft: 4 }]}>
          {tr('settings-account')}
        </Text>
      </View>
      {/* Who's signed in: Settings › Account has the rest (signing out, the other accounts). */}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={a.signedIn && a.name ? a.name : tr('settings-sign-in-with-google')}
        onPress={to(() => (a.signedIn ? openSettings('Account') : act({ type: 'SignIn' })))}
        android_ripple={{ color: t.glass(0.1) }}
        style={{ marginTop: 16, height: 64, flexDirection: 'row', alignItems: 'center', paddingLeft: 16, paddingRight: 16 }}
      >
        <View style={{ width: 36, height: 36, borderRadius: 18, overflow: 'hidden', alignItems: 'center', justifyContent: 'center', backgroundColor: a.signedIn ? css(lerpColor(parse(t.color.accent), [0, 0, 0, 255], 0.35)) : t.glass(0.12) }}>
          {!a.signedIn ? <MIcon glyph={M.PERSON} size={22} color={t.color.textDim} /> : a.avatar ? <Image source={{ uri: a.avatar }} style={{ width: 36, height: 36 }} /> : <Text style={[t.font('bold', 15), { color: '#ffffff' }]}>{initial}</Text>}
        </View>
        <Text numberOfLines={1} style={[t.font('regular', 16), { color: t.color.text, marginLeft: 16, flex: 1 }]}>
          {a.signedIn && a.name ? a.name : tr('settings-sign-in-with-google')}
        </Text>
        <MIcon glyph={M.RIGHT} size={24} />
      </Pressable>
      <View style={{ height: 1, marginTop: 16, backgroundColor: t.glass(0.2) }} />
      <View style={{ height: 8 }} />
      <Row glyph={M.DOWNLOAD} label={tr('settings-downloads')} onPress={to(() => go({ kind: 'Library', id: 'Downloads' }))} />
      <Row glyph={M.HISTORY} label={tr('nav-history')} onPress={to(() => go({ kind: 'Library', id: 'History' }))} />
      <Row glyph={M.TRENDING} label={tr('nav-recap')} onPress={to(() => go({ kind: 'Recap' }))} />
      <Row glyph={M.SWAP} label={tr('transfer-title')} onPress={to(() => go({ kind: 'Transfer' }))} />
      <Row glyph={M.SETTINGS} label={tr('settings-title')} onPress={to(() => openSettings(null))} />
    </Animated.View>
  );
}

/** The account's page, when it's open. */
export function AccountLayer() {
  const on = useSyncExternalStore(subscribe, () => shown);
  return on ? <Page /> : null;
}
