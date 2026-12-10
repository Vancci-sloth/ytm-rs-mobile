// What every content page shares (`pages.rs:21-196`): one vertical scroll with the page's
// margins, pulled down to reload as its tab tapped again does; the title; the skeleton
// while there's nothing to show, the retry when it couldn't load, and the offline page.
import { useRef, type ReactNode } from 'react';
import { RefreshControl, ScrollView, Text, View, useWindowDimensions, type NativeScrollEvent } from 'react-native';
import { act, go, tr, useInsets, type PageState } from '../core';
import { useTheme } from '../theme';
import { PageScrollProvider, usePageScroll } from '../ui/arrive';
import { Pill } from '../ui/controls';
import { I } from '../ui/icon';
import { GUTTER } from '../ui/Shelf';
import { Skeleton } from '../ui/skeleton';
import { TOP_H, topHeroScroll } from '../ui/TopBar';

/** A page's scroll: `onNearEnd` when its end is less than 700 points away (Home's more).
 * `hero`: the page starts with a picture under the top bar, which is told how far it
 * has scrolled. */
export function PageScroll({ children, onNearEnd, hero }: { children: ReactNode; onNearEnd?(): void; hero?: boolean }) {
  const t = useTheme();
  const insets = useInsets();
  const { scroll, onScroll, onLayout } = usePageScroll();
  const near = (e: { nativeEvent: NativeScrollEvent }) => {
    const n = e.nativeEvent;
    if (onNearEnd && n.contentSize.height - (n.contentOffset.y + n.layoutMeasurement.height) < 700) onNearEnd();
  };
  return (
    <ScrollView
      onLayout={onLayout}
      onScroll={(e) => {
        onScroll(e);
        near(e);
        if (hero) topHeroScroll(e.nativeEvent.contentOffset.y);
      }}
      onContentSizeChange={() => onNearEnd && scroll.h > 0 && onNearEnd()}
      scrollEventThrottle={hero ? 16 : 32}
      keyboardDismissMode="on-drag"
      keyboardShouldPersistTaps="handled"
      contentContainerStyle={{ paddingHorizontal: GUTTER, paddingBottom: 40 }}
      refreshControl={
        <RefreshControl refreshing={false} progressViewOffset={hero ? insets.top + TOP_H : 0} onRefresh={() => act({ type: 'Refresh' })} colors={[t.color.accent]} progressBackgroundColor={t.color.menuSolid} />
      }
    >
      <PageScrollProvider scroll={scroll}>{children}</PageScrollProvider>
    </ScrollView>
  );
}

/** Chips on one line that scrolls sideways, from edge to edge of the screen: a phone has
 * no room to wrap them over three (YouTube Music's row). Inside a page's scroll. */
export function ChipRow({ children, gap = 8 }: { children: ReactNode; gap?: number }) {
  return (
    <ScrollView
      horizontal
      showsHorizontalScrollIndicator={false}
      overScrollMode="never"
      keyboardShouldPersistTaps="handled"
      style={{ marginHorizontal: -GUTTER, flexGrow: 0 }}
      contentContainerStyle={{ paddingHorizontal: GUTTER, columnGap: gap, alignItems: 'center' }}
    >
      {children}
    </ScrollView>
  );
}

/** A page's big title (`page_title`). */
export function PageTitle({ text }: { text: string }) {
  const t = useTheme();
  return <Text style={[t.font('bold', 34), { color: t.color.text, marginTop: 14 }]}>{text}</Text>;
}

/** Nothing to show yet: the skeleton, or why it isn't coming (`placeholder`). */
export function Placeholder({ state, rows, card }: { state: PageState; rows: number; card: number }) {
  const t = useTheme();
  if (state.failed && state.offline) return <Offline />;
  if (state.failed)
    return (
      <View style={{ paddingTop: 40, alignItems: 'flex-start' }}>
        <Text style={[t.font('regular', 14), { color: t.color.textDim }]}>{tr('nav-load-failed')}</Text>
        <View style={{ height: 12 }} />
        <Pill label={tr('ui-try-again')} onPress={() => act({ type: 'Refresh' })} />
      </View>
    );
  return <Skeleton rows={rows} card={card} />;
}

/** Lucide's wifi-off, drawn with views: three arcs and a dot, struck through. */
function WifiOff({ size, color }: { size: number; color: string }) {
  const k = size / 24;
  const arc = (r: number, cy: number) => (
    <View
      style={{
        position: 'absolute',
        left: 12 * k - r * k,
        top: cy * k - r * k,
        width: 2 * r * k,
        height: 2 * r * k,
        borderRadius: r * k,
        borderWidth: 2 * k,
        borderColor: 'transparent',
        borderTopColor: color,
        transform: [{ rotate: '0deg' }],
      }}
    />
  );
  return (
    <View style={{ width: size, height: size }}>
      {arc(10.5, 15.5)}
      {arc(7, 16.5)}
      {arc(3.5, 18)}
      <View style={{ position: 'absolute', left: 11 * k, top: 19 * k, width: 2 * k, height: 2 * k, borderRadius: k, backgroundColor: color }} />
      <View style={{ position: 'absolute', left: 12 * k - 14 * k, top: 11 * k, width: 28 * k, height: 2 * k, borderRadius: k, backgroundColor: color, transform: [{ rotate: '45deg' }] }} />
    </View>
  );
}

/** You're offline: centred in what shows of the page, with Try again and Downloads. */
function Offline() {
  const t = useTheme();
  const { height } = useWindowDimensions();
  return (
    <View style={{ minHeight: Math.max(200, height * 0.55), justifyContent: 'center', alignItems: 'center', paddingTop: 24 }}>
      <WifiOff size={56} color={t.color.textDim} />
      <View style={{ height: 18 }} />
      <Text style={[t.font('bold', 20), { color: t.color.text }]}>{tr('nav-offline')}</Text>
      <View style={{ height: 8 }} />
      <Text style={[t.font('regular', 14), { color: t.color.textDim, textAlign: 'center' }]}>{tr('backend-offline')}</Text>
      <View style={{ height: 20 }} />
      <View style={{ flexDirection: 'row' }}>
        <Pill label={tr('ui-try-again')} onPress={() => act({ type: 'Refresh' })} />
        <View style={{ width: 16 }} />
        <Pill label={tr('settings-downloads')} glyph={I.DOWNLOAD} onPress={() => go({ kind: 'Library', id: 'Downloads' })} />
      </View>
    </View>
  );
}

/** A line of dim text, as a page says it has nothing (`nav-empty`). */
export function Note({ text, top = 40 }: { text: string; top?: number }) {
  const t = useTheme();
  return <Text style={[t.font('regular', 14), { color: t.color.textDim, marginTop: top }]}>{text}</Text>;
}

export const useOnce = () => useRef(false);
