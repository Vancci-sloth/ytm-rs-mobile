// The app's frame on a phone (docs/mobile/ui-spec.md §1.13), top to bottom: the
// background under the status bar, the top bar, the page, the player bar, the tabs; Now
// playing slides up over all of it behind the player bar. Where it is and what Back does
// is the core's (mobile/rust/src/shell.rs), as on the desktop; this draws it.
import { useEffect, useMemo, useState } from 'react';
import { Animated, BackHandler, Easing, View } from 'react-native';
import { StatusBar } from 'expo-status-bar';
import { shell, startCore, useInsets, usePlayerOf, useShell } from './core';
import YtmCore from './modules/ytm-core';
import { PageView } from './screens/Pages';
import { ThemeProvider, useTheme } from './theme';
import { curve, easeBack, easeOut, useLinear } from './ui/anim';
import { Backdrop, PageGlow } from './ui/Backdrop';
import { Bar, BAR_H } from './ui/Bar';
import { AccountLayer } from './ui/Account';
import { DialogLayer } from './ui/Dialogs';
import { LyricsLayer } from './ui/Lyrics';
import { MenuLayer } from './ui/Menu';
import { NewVersionLayer } from './ui/NewVersion';
import { ChoiceLayer } from './ui/Sheet';
import { NowPlaying, TABS_H } from './ui/NowPlaying';
import { PlayOnLayer } from './ui/PlayOn';
import { RecognizeCardLayer } from './ui/Recognize';
import { VideoFullLayer } from './ui/VideoFull';
import { Snackbar } from './ui/Snackbar';
import { useSwipe } from './ui/swipe';
import { TAB_H, TabBar } from './ui/TabBar';
import { ownTopBar, TOP_H, TopBar, underTopBar } from './ui/TopBar';
import { TransferCard } from './ui/TransferCard';

// The core first: the look and the frame come from it.
startCore();

export default function App() {
  return (
    <ThemeProvider>
      <Frame />
    </ThemeProvider>
  );
}

/** A page coming in (`pages.rs:21-32`): from 0.15 opaque and 18 points low (and the
 * theme's own rise), over secs(0.32), eased out. Not for a page reloaded in place. */
function usePageIn(visits: number) {
  const t = useTheme();
  const v = useState(() => new Animated.Value(1))[0];
  useEffect(() => {
    v.setValue(0);
    const a = Animated.timing(v, { toValue: 1, duration: t.durHand(0.32), easing: Easing.out(Easing.cubic), useNativeDriver: true });
    a.start();
    return () => a.stop();
    // A new visit starts it, not a new look.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visits, v]);
  const rise = 18 + (t.tokens.preset.app.page_rise_px ?? 0);
  return {
    opacity: v.interpolate({ inputRange: [0, 1], outputRange: [0.15, 1] }),
    transform: [{ translateY: v.interpolate({ inputRange: [0, 1], outputRange: [rise, 0] }) }],
  };
}

function Frame() {
  const t = useTheme();
  const insets = useInsets();
  // Where Now playing's content ends, over its panel's tabs: the visualizer stands there.
  useEffect(() => YtmCore.setNpBottom(insets.bottom + TABS_H), [insets.bottom]);
  const frame = useShell();
  // Whether there's a song in the player: all the frame wants of it, so that a pause or
  // the next song doesn't draw the page and everything around it again.
  const track = usePlayerOf((p) => p?.index != null && !!p.queue[p.index]);
  const open = frame.npOpen && track;

  // Now playing's slide: the theme's length, eased out; a springing theme's overshoot
  // isn't for this (it would leave a gap at the bottom), so it stops at the top.
  const spring = !!t.tokens.preset.app.controls?.spring;
  const lin = useLinear(open, t.durTimed(t.tokens.preset.app.np_open_secs ?? 0.42));
  const np = useMemo(() => curve(lin, spring ? (x) => Math.min(1, easeBack(x)) : easeOut), [lin, spring]);
  const [npUp, setNpUp] = useState(open);
  useEffect(() => {
    const id = np.addListener(({ value }: { value: number }) => {
      setNpUp(value >= 1);
    });
    return () => np.removeListener(id);
  }, [np]);

  // Android's Back goes as the desktop's: Now playing, then Settings, then the page
  // before; with nothing to go back to, Android has it (the app goes to the background).
  useEffect(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => shell({ type: 'Back' }));
    return () => sub.remove();
  }, []);

  const barSwipe = useSwipe((up) => shell({ type: 'OpenNowPlaying', open: up }));
  const pageIn = usePageIn(frame.visits);
  // Settings has the whole screen, as YouTube Music's: no player bar and no tabs under it.
  const bare = frame.settingsOpen;
  const barRoom = track && !bare ? BAR_H : 0;
  const tabRoom = bare ? 0 : TAB_H;
  const under = !frame.settingsOpen && underTopBar(frame.page.kind);
  const own = !frame.settingsOpen && ownTopBar(frame.page.kind);

  return (
    <View style={{ flex: 1, backgroundColor: t.color.bg }}>
      <StatusBar style={npUp || !t.light ? 'light' : 'dark'} />
      {/* Nothing drawn under Now playing once it's all the way up; the page keeps where it was. */}
      <View style={{ flex: 1, display: npUp ? 'none' : 'flex' }}>
        <Backdrop light={t.light} />
        {/* Home glows in the playing song's colour at its top. */}
        {frame.page.kind === 'Home' && !frame.settingsOpen ? <PageGlow /> : null}
        <View style={{ flex: 1, paddingBottom: tabRoom + insets.bottom + barRoom }}>
          {/* A page with a picture at its top (an album, an artist) starts at the top of
              the screen, the bar over it; searching has its box for a bar; the rest start
              under the bar. */}
          <Animated.View style={[{ flex: 1, paddingTop: under ? 0 : own ? insets.top : insets.top + TOP_H }, pageIn]}>
            <PageView key={JSON.stringify(frame.page) + frame.settingsOpen} />
          </Animated.View>
          {/* A Spotify transfer's progress, above the player while browsing. */}
          <TransferCard />
          {own ? null : (
            <View style={{ position: 'absolute', left: 0, right: 0, top: 0 }}>
              <TopBar inset={insets.top} />
            </View>
          )}
        </View>
        {bare ? null : (
          <View style={{ position: 'absolute', left: 0, right: 0, bottom: 0 }}>
            <TabBar inset={insets.bottom} />
          </View>
        )}
      </View>
      <NowPlaying t={np} open={open} />
      {/* The bar over Now playing, gone by the time it's half way up: the transport is
          Now playing's own. */}
      <Animated.View
        pointerEvents={open || bare ? 'none' : 'auto'}
        style={{
          position: 'absolute',
          left: 0,
          right: 0,
          bottom: TAB_H + insets.bottom,
          display: bare && !open ? 'none' : 'flex',
          opacity: np.interpolate({ inputRange: [0, 0.5, 1], outputRange: [1, 0, 0] }),
        }}
      >
        <Bar swipe={barSwipe} />
      </Animated.View>
      {/* Recognize song's card, above the player bar wherever it is. */}
      <RecognizeCardLayer bottom={insets.bottom + barRoom + (open ? 0 : tabRoom)} />
      {/* The account's page, from the top bar's picture: over the page, the bar and the tabs. */}
      <AccountLayer />
      {/* A sheet of choices (New, in Library). */}
      <ChoiceLayer />
      {/* Add to playlist, New playlist: over the page and the bar. */}
      <DialogLayer />
      {/* Now playing's lyrics options, and Search lyrics over the screen. */}
      <LyricsLayer />
      {/* The music video in full screen or in picture in picture, over everything. */}
      <VideoFullLayer />
      {/* A song's or card's menu, over the page and the bar. */}
      <MenuLayer />
      {/* "Play on", from Settings › Sound or Now playing. */}
      <PlayOnLayer />
      {/* Over everything, 18 points above the bar wherever it is. */}
      <Snackbar bottom={insets.bottom + barRoom + (open ? 0 : tabRoom)} />
      {/* A newer build to install, in a window of its own over all of it. */}
      <NewVersionLayer />
    </View>
  );
}
