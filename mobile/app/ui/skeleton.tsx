// Shimmering placeholders while a page's data is on its way (`widgets::skeleton`,
// `skeleton_rows`): blocks in a faint glass, and a lighter band sweeping across them once
// every two seconds.
import { createContext, memo, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Animated, Easing, ScrollView, View, useWindowDimensions } from 'react-native';
import { useTheme } from '../theme';

type Sweep = { t: Animated.Value; left: number; width: number };
const SweepContext = createContext<Sweep | null>(null);

/** The band's clock: 0→1 every 2 s (`phase = (time·0.8 mod 1.6) − 0.3`). */
function useSweep(): Animated.Value {
  const t = useState(() => new Animated.Value(0))[0];
  useEffect(() => {
    const a = Animated.loop(Animated.timing(t, { toValue: 1, duration: 2000, easing: Easing.linear, useNativeDriver: true }));
    a.start();
    return () => a.stop();
  }, [t]);
  return t;
}

/** A shimmering block, `x` points from the sweep's left edge. */
function Block({ x, w, h, r, style }: { x: number; w: number; h: number; r: number; style?: object }) {
  const t = useTheme();
  const s = useContext(SweepContext);
  // The band's centre runs from `left − 200 − 0.3·(w+400)` to `left − 200 + 1.3·(w+400)`.
  const span = (s?.width ?? 400) + 400;
  const from = -200 - 0.3 * span - 120 - x;
  const to = -200 + 1.3 * span - 120 - x;
  return (
    <View style={[{ width: w, height: h, borderRadius: r, overflow: 'hidden', backgroundColor: t.glassPanel(0.06) }, style]}>
      {s ? (
        <Animated.View
          style={{ position: 'absolute', top: 0, bottom: 0, width: 240, backgroundColor: t.glassPanel(0.04), transform: [{ translateX: s.t.interpolate({ inputRange: [0, 1], outputRange: [from, to] }) }] }}
        />
      ) : null}
    </View>
  );
}

function SweepArea({ children }: { children: ReactNode }) {
  const t = useSweep();
  const [width, setWidth] = useState(useWindowDimensions().width);
  return (
    <View onLayout={(e) => setWidth(e.nativeEvent.layout.width)}>
      <SweepContext.Provider value={useMemo(() => ({ t, left: 0, width }), [t, width])}>{children}</SweepContext.Provider>
    </View>
  );
}

/** `rows` shelves of `card`-wide cards: a title bar, then a row of covers with two lines. */
export const Skeleton = memo(function Skeleton({ rows, card }: { rows: number; card: number }) {
  return (
    <SweepArea>
      <ScrollView scrollEnabled={false} showsVerticalScrollIndicator={false}>
        {Array.from({ length: rows }, (_, r) => (
          <View key={r}>
            <View style={{ height: 26 }} />
            <Block x={0} w={220} h={26} r={6} />
            <View style={{ height: 14 }} />
            <View style={{ flexDirection: 'row', overflow: 'hidden' }}>
              {Array.from({ length: 8 }, (_, i) => {
                const x = i * (card + 8);
                return (
                  <View key={i} style={{ width: card, height: card + 50, marginRight: 8 }}>
                    <Block x={x} w={card} h={card} r={8} />
                    <Block x={x} w={card * 0.8} h={12} r={4} style={{ position: 'absolute', top: card + 12 }} />
                    <Block x={x} w={card * 0.5} h={10} r={4} style={{ position: 'absolute', top: card + 32 }} />
                  </View>
                );
              })}
            </View>
          </View>
        ))}
      </ScrollView>
    </SweepArea>
  );
});

/** `n` song rows still to come at a list's end. */
export function SkeletonRows({ n, width }: { n: number; width: number }) {
  const t = useTheme();
  const rowH = t.tokens.preset.app?.row_look?.height ?? 56;
  return (
    <SweepArea>
      {Array.from({ length: n }, (_, i) => (
        <View key={i} style={{ height: rowH, marginBottom: 6 }}>
          <Block x={10} w={40} h={40} r={t.tokens.radius.thumb} style={{ position: 'absolute', left: 10, top: rowH / 2 - 20 }} />
          <Block x={64} w={Math.min(0.3 * width, 260)} h={11} r={4} style={{ position: 'absolute', left: 64, top: rowH / 2 - 13 }} />
          <Block x={64} w={Math.min(0.18 * width, 160)} h={9} r={4} style={{ position: 'absolute', left: 64, top: rowH / 2 + 4 }} />
        </View>
      ))}
    </SweepArea>
  );
}
