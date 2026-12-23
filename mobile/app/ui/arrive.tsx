// Things arriving on a page in a cascade (`ui::arrive`): each comes in from a little
// below, fading in, a moment after the one before it, as its group first shows on the
// page. Going to the page plays it again (the page is drawn anew).
import { createContext, startTransition, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Animated, Easing, View, type LayoutChangeEvent, type NativeScrollEvent, type NativeSyntheticEvent, type StyleProp, type ViewStyle } from 'react-native';
import { useTheme } from '../theme';
import { curve } from './anim';

/** One item's own fade and how far apart two start, at the app's usual speed (0.56 s, 45 ms). */
const FADE = 0.86;
const STEP = 0.07;
/** Past this many, items come in with the last. */
const MAX_SEQ = 14;
/** A theme's slow fades slow the cascade, up to this much. */
const SLOWEST = 1.5;
/** A group starts once this much of its top is on screen. */
const SEEN = 24;
/** How far below the screen a `Later` starts drawing what it holds, in screens. */
const AHEAD = 1.5;
/** How far from the screen what a `Later` holds lets go of its pictures, in screens. */
const FAR = 2.5;

/** Where the page's scroll is, and who wants to know when it moves. */
class Scroll {
  y = 0;
  h = 0;
  subs = new Set<() => void>();
  set(y: number | null, h: number) {
    if (y != null) this.y = y;
    this.h = h;
    this.subs.forEach((f) => f());
  }
}
const ScrollContext = createContext<Scroll | null>(null);
/** When the group came into view (ms), or null while it hasn't. */
const GroupContext = createContext<number | null>(0);
/** Where the view a group is laid out in starts in the page's scroll content; null till
 * that's known. */
const OffsetContext = createContext<number | null>(0);
/** Whether what's drawn here is far from showing. */
const FarContext = createContext(false);

/** Whether this is far from showing, in a `Later`: a picture isn't drawn then. Android
 * hands the graphics card every picture a page holds, shown or not, each frame it draws:
 * a long page's worth doesn't fit there, and each frame then waits on pictures going
 * back in. */
export const useFar = () => useContext(FarContext);

/** What the page's scroll view reports, for its groups to know when they show. */
export function usePageScroll() {
  const [scroll] = useState(() => new Scroll());
  return {
    scroll,
    onScroll: (e: NativeSyntheticEvent<NativeScrollEvent>) => scroll.set(e.nativeEvent.contentOffset.y, e.nativeEvent.layoutMeasurement.height),
    onLayout: (e: LayoutChangeEvent) => scroll.set(null, e.nativeEvent.layout.height),
  };
}

/** Around what a scroll view holds: the page's, or a list's of its own inside it. */
export function PageScrollProvider({ scroll, children }: { scroll: Scroll; children: ReactNode }) {
  return (
    <ScrollContext.Provider value={scroll}>
      <OffsetContext.Provider value={0}>{children}</OffsetContext.Provider>
    </ScrollContext.Provider>
  );
}

/** A view in the page's scroll content with groups or `Later`s of its own in it: it tells
 * them where it starts, which they can't say themselves. Straight in the scroll content,
 * or in another of these. */
export function ScrollPart({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const offset = useContext(OffsetContext);
  const [y, setY] = useState<number | null>(null);
  return (
    <View style={style} onLayout={(e) => setY(e.nativeEvent.layout.y)}>
      <OffsetContext.Provider value={y == null || offset == null ? null : offset + y}>{children}</OffsetContext.Provider>
    </View>
  );
}

/** A group of items, laid out straight in the page's scroll content (or a `Later` in it):
 * its clock starts the first time its top shows. Outside a page's scroll, it starts at once. */
export function ArriveGroup({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const t = useTheme();
  const scroll = useContext(ScrollContext);
  const offset = useContext(OffsetContext);
  const [since, setSince] = useState<number | null>(() => (scroll || t.tokens.motion.off ? null : Date.now()));
  // Where it is in what it's laid out in: that itself moves up the page as the shelves
  // above it are drawn shorter than the room kept for them, without this being laid out
  // again.
  const y = useRef<number | null>(null);
  useEffect(() => {
    if (!scroll || since != null) return;
    const check = () => {
      if (offset != null && y.current != null && scroll.h > 0 && offset + y.current + SEEN <= scroll.y + scroll.h) setSince(Date.now());
    };
    scroll.subs.add(check);
    check();
    return () => {
      scroll.subs.delete(check);
    };
  }, [scroll, since, offset]);
  return (
    <View
      style={style}
      onLayout={(e) => {
        y.current = e.nativeEvent.layout.y;
        if (scroll && since == null && offset != null && scroll.h > 0 && offset + y.current + SEEN <= scroll.y + scroll.h) setSince(Date.now());
      }}
    >
      <GroupContext.Provider value={t.tokens.motion.off ? -1 : since}>{children}</GroupContext.Provider>
    </View>
  );
}

/** What it holds is drawn once it's within `AHEAD` screens of showing, and kept: till
 * then, room `height` tall. A long page (a mood's dozens of shelves) comes in at once
 * without building every card it has. Its pictures go while it's `FAR` from showing
 * (`useFar`) and are back before it shows. Laid out straight in the page's scroll content,
 * or in a `ScrollPart`. `now`: it's drawn with the page, without waiting to know where it is. */
export function Later({ height, now, children }: { height: number; now?: boolean; children: ReactNode }) {
  const scroll = useContext(ScrollContext);
  const offset = useContext(OffsetContext);
  const [y, setY] = useState<number | null>(null);
  const top = y == null || offset == null ? null : offset + y;
  const [near, setNear] = useState(!scroll || !!now);
  const [far, setFar] = useState(false);
  const tall = useRef(height);
  useEffect(() => {
    if (!scroll || top == null) return;
    const check = () => {
      if (scroll.h <= 0) return;
      // Built in the gaps between what the listener does: a shelf's worth of cards would
      // otherwise hold up a tap or a scroll's next answer till it's all drawn.
      if (top <= scroll.y + scroll.h * (1 + AHEAD)) startTransition(() => setNear(true));
      // How far it is from showing: under the screen's end, or over its start.
      const away = Math.max(top - (scroll.y + scroll.h), scroll.y - (top + tall.current)) / scroll.h;
      if (away > FAR) setFar(true);
      else if (away <= AHEAD) setFar(false);
    };
    scroll.subs.add(check);
    check();
    return () => {
      scroll.subs.delete(check);
    };
  }, [scroll, top]);
  return (
    <View
      style={near ? undefined : { height }}
      onLayout={(e) => {
        tall.current = e.nativeEvent.layout.height;
        setY(e.nativeEvent.layout.y);
      }}
    >
      {near ? (
        <OffsetContext.Provider value={top}>
          <FarContext.Provider value={far}>{children}</FarContext.Provider>
        </OffsetContext.Provider>
      ) : null}
    </View>
  );
}

/** A long list down a page, arriving as one group: `per` of its `count` items to a block,
 * and each block drawn as it comes near showing (`Later`), the first with the page.
 * `block`: the items `from` up to `to`; `height`: how tall those are, exact where it can be,
 * so nothing moves as they're drawn. */
export function LaterList({ count, per, height, block }: { count: number; per: number; height(from: number, to: number): number; block(from: number, to: number): ReactNode }) {
  const starts = Array.from({ length: Math.ceil(count / per) }, (_, b) => b * per);
  return (
    <ScrollPart>
      <ArriveGroup>
        {starts.map((from) => {
          const to = Math.min(count, from + per);
          return (
            <Later key={from} now={from === 0} height={height(from, to)}>
              <Block from={from} to={to} block={block} />
            </Later>
          );
        })}
      </ArriveGroup>
    </ScrollPart>
  );
}

/** What a block holds, made only once the block is drawn. */
function Block({ from, to, block }: { from: number; to: number; block(from: number, to: number): ReactNode }) {
  return block(from, to);
}

const quint = (t: number) => 1 - Math.pow(1 - t, 5);
const smooth = (t: number) => {
  const x = Math.min(1, Math.max(0, t / 0.85));
  return x * x * (3 - 2 * x);
};

/** Item `seq` of its group, rising `rise` points as it fades in. */
export function Arrive({ seq, rise, children, style }: { seq: number; rise: number; children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const t = useTheme();
  const since = useContext(GroupContext);
  const { speed, fade, animSpeed } = t.tokens.motion;
  const k = Math.min(speed * fade * animSpeed, SLOWEST) / animSpeed;
  const delay = Math.min(seq, MAX_SEQ) * STEP * k * 1000;
  const dur = FADE * k * 1000;
  const progress = () => (since === -1 ? 1 : since == null ? 0 : Math.min(1, Math.max(0, (Date.now() - since - delay) / dur)));
  const [p] = useState(() => new Animated.Value(progress()));
  // Once in, it's drawn plainly: an item that mounts as its page fills in can miss the
  // native animation's frames, and would wait unseen for the next scroll.
  const [doneSince, setDoneSince] = useState<number | null | undefined>(undefined);
  const done = since === -1 || (since != null && doneSince === since);
  useEffect(() => {
    const now = progress();
    p.setValue(now);
    if (since == null || since === -1 || now >= 1) return;
    const wait = Math.max(0, since + delay - Date.now());
    const a = Animated.timing(p, { toValue: 1, duration: dur * (1 - now), delay: wait, easing: Easing.linear, useNativeDriver: true });
    a.start(({ finished }) => finished && setDoneSince(since));
    return () => a.stop();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [since, delay, dur]);
  const s = useMemo(() => ({ y: curve(p, (x) => rise * (1 - quint(x))), o: curve(p, smooth) }), [p, rise]);
  return <Animated.View style={[style, done ? { opacity: 1, transform: [{ translateY: 0 }] } : { opacity: s.o, transform: [{ translateY: s.y }] }]}>{children}</Animated.View>;
}
