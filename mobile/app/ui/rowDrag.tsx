// Dragging a song row to a new place in its list (`row_drag.rs`), by a grip at its start
// since a finger's drag elsewhere scrolls the list: the row picked up stays dimmed in its
// old place, a copy follows the finger, a line in the accent shows the gap it would go
// to, and within 56 of the list's top or bottom edge the list scrolls.
import { memo, useLayoutEffect, useMemo, useRef, useState, type ComponentRef, type RefObject } from 'react';
import { Animated, PanResponder, Text, View, type FlatList, type NativeScrollEvent, type NativeSyntheticEvent } from 'react-native';
import type { Track } from '../core';
import { useTheme } from '../theme';
import { Cover } from './Cover';

/** Within this far of the list's top or bottom edge, the list scrolls (`SCROLL_EDGE`). */
const SCROLL_EDGE = 56;
/** Scrolling speed at the very edge, in points a second (`SCROLL_SPEED`). */
const SCROLL_SPEED = 900;

/** What a grip tells its list: the same functions for as long as the list is, so handing
 * them to a row doesn't draw it again. */
export type GripCalls = {
  start(row: number, pageY: number, grab: number): void;
  move(pageY: number): void;
  end(drop: boolean): void;
};

export type RowDrag = {
  /** The row picked up and the gap it would go to (0 is above the first); null: none. */
  at: { from: number; gap: number } | null;
  /** Where the copy following the finger is, from the box's top. */
  y: Animated.Value;
  /** For the list: it keeps still while a row is dragged, and says how far it scrolled. */
  scrollEnabled: boolean;
  onScroll(e: NativeSyntheticEvent<NativeScrollEvent>): void;
  /** For its rows' grips. */
  grip: GripCalls;
};

/** The list a row is dragged in, and the box around it, for where its edges are. */
export type DragRefs = { list: RefObject<FlatList<any> | null>; box: RefObject<ComponentRef<typeof View> | null> };

/** A list's drag: `count` rows `rowH` apart, and `onDrop(from, gap)` once one is let go
 * somewhere new. `onCarry` hears a row carried: in a swipe's area (Now playing), the
 * drag is the grip's, not a swipe closing it. */
export function useRowDrag(
  { list, box }: DragRefs,
  count: number,
  rowH: number,
  onDrop: (from: number, gap: number) => void,
  onCarry?: () => void,
): RowDrag {
  const [at, setAt] = useState<RowDrag['at']>(null);
  const [y] = useState(() => new Animated.Value(0));
  const opts = useRef({ count, rowH, onDrop, onCarry });
  useLayoutEffect(() => {
    opts.current = { count, rowH, onDrop, onCarry };
  });
  const s = useRef({ from: -1, gap: -1, startY: 0, lastY: 0, grab: 0, top: 0, height: 0, scroll: 0, startScroll: 0, timer: null as ReturnType<typeof setInterval> | null });
  const calls = useMemo(() => {
    const update = () => {
      const d = s.current;
      if (d.from < 0) return;
      const { count, rowH } = opts.current;
      // The rows have moved under the finger by as far as the list scrolled.
      const dy = d.lastY - d.startY + (d.scroll - d.startScroll);
      const gap = Math.max(0, Math.min(count, Math.round(d.from + 0.5 + dy / rowH)));
      y.setValue(d.lastY - d.top - d.grab);
      if (gap !== d.gap) {
        d.gap = gap;
        setAt({ from: d.from, gap });
      }
    };
    const tick = () => {
      const d = s.current;
      const into = (edge: number) => Math.min(1, Math.max(0, 1 - edge / SCROLL_EDGE));
      const v = d.lastY < d.top + SCROLL_EDGE ? -into(d.lastY - d.top) : d.lastY > d.top + d.height - SCROLL_EDGE ? into(d.top + d.height - d.lastY) : 0;
      if (v && d.height > 0) list.current?.scrollToOffset({ offset: Math.max(0, d.scroll + (v * SCROLL_SPEED) / 60), animated: false });
      update();
    };
    return {
      onScroll: (e: NativeSyntheticEvent<NativeScrollEvent>) => {
        s.current.scroll = e.nativeEvent.contentOffset.y;
      },
      start: (row: number, pageY: number, grab: number) => {
        const d = s.current;
        Object.assign(d, { from: row, gap: -1, startY: pageY, lastY: pageY, grab, startScroll: d.scroll });
        box.current?.measure((_x, _y, _w, h, _px, py) => {
          d.top = py;
          d.height = h;
          update();
        });
        if (d.timer) clearInterval(d.timer);
        d.timer = setInterval(tick, 16);
        update();
      },
      move: (pageY: number) => {
        // Told as it moves, not as it's picked up: the grip takes the touch before the
        // swipe's area hears it start, which would forget being told.
        opts.current.onCarry?.();
        s.current.lastY = pageY;
        update();
      },
      end: (drop: boolean) => {
        const d = s.current;
        if (d.timer) clearInterval(d.timer);
        d.timer = null;
        const { from, gap } = d;
        d.from = -1;
        setAt(null);
        if (drop && from >= 0 && gap >= 0 && gap !== from && gap !== from + 1) opts.current.onDrop(from, gap);
      },
    };
  }, [list, box, y]);
  return { at, y, scrollEnabled: at == null, onScroll: calls.onScroll, grip: calls };
}

/** How many screens of rows a list keeps drawn, `usual` at rest: more as a row is carried
 * away, for the one picked up to stay among them. The finger is its grip's, and the drag
 * would end with it. */
export function dragWindow(at: RowDrag['at'], usual: number): number {
  return at ? Math.min(21, Math.max(usual, 3 + 2 * Math.ceil(Math.abs(at.gap - at.from) / 3))) : usual;
}

/** Six dots, two by three: a row's handle for dragging it. */
function Dots({ color }: { color: string }) {
  const dot = { width: 3.5, height: 3.5, borderRadius: 1.75, backgroundColor: color, margin: 1.75 };
  return (
    <View style={{ flexDirection: 'row' }}>
      {[0, 1].map((c) => (
        <View key={c}>
          {[0, 1, 2].map((r) => (
            <View key={r} style={dot} />
          ))}
        </View>
      ))}
    </View>
  );
}

/** A row's grip: pressed and moved, it carries its row (`row_drag::grip`). Two lines where
 * the theme draws Material's symbols, as YouTube Music's queue; `wide`, it ends the row. */
export const Grip = memo(function Grip({ drag, row, height, wide }: { drag: GripCalls; row: number; height: number; wide?: boolean }) {
  const t = useTheme();
  const lines = t.tokens.preset.app?.icon_set === 'material';
  const { start, move, end } = drag;
  const responder = useMemo(
    () =>
      PanResponder.create({
        onStartShouldSetPanResponder: () => true,
        onMoveShouldSetPanResponder: () => true,
        onPanResponderTerminationRequest: () => false,
        onShouldBlockNativeResponder: () => true,
        onPanResponderGrant: (e) => start(row, e.nativeEvent.pageY, e.nativeEvent.locationY),
        onPanResponderMove: (e) => move(e.nativeEvent.pageY),
        onPanResponderRelease: () => end(true),
        onPanResponderTerminate: () => end(false),
      }),
    [start, move, end, row],
  );
  return (
    <View {...responder.panHandlers} accessibilityRole="adjustable" style={{ width: wide ? 56 : 28, height, alignItems: 'center', justifyContent: 'center', marginLeft: wide ? 0 : 4 }}>
      {lines ? (
        <View style={{ width: 18, height: 11.2, justifyContent: 'space-between' }}>
          <View style={{ height: 1.6, borderRadius: 1, backgroundColor: t.color.text }} />
          <View style={{ height: 1.6, borderRadius: 1, backgroundColor: t.color.text }} />
        </View>
      ) : (
        <Dots color={t.color.textDim} />
      )}
    </View>
  );
});

/** The line row `k` shows, of `count`: over the gap above it where a row would land
 * there, or below the last one for the end; none where it would stay where it was. */
export function lineAt(at: RowDrag['at'], k: number, count: number): 'top' | 'bottom' | null {
  if (!at || at.gap === at.from || at.gap === at.from + 1) return null;
  if (at.gap === k) return 'top';
  return at.gap === count && k === count - 1 ? 'bottom' : null;
}

/** Where a row would land: a line in the accent, over the gap above it or below it. */
export function DropLine({ edge }: { edge: 'top' | 'bottom' }) {
  const t = useTheme();
  return <View pointerEvents="none" style={{ position: 'absolute', left: 8, right: 8, height: 2, borderRadius: 1, backgroundColor: t.color.accent, [edge]: -4 }} />;
}

/** The row being carried, following the finger over the list (`row_drag::carried`). */
export function Carried({ drag, track, height, inset = 0 }: { drag: RowDrag; track: Track | undefined; height: number; inset?: number }) {
  const t = useTheme();
  if (!drag.at || !track) return null;
  const artists = track.artists.map((a) => a.name).join(', ');
  return (
    <Animated.View
      pointerEvents="none"
      style={{
        position: 'absolute',
        left: inset,
        right: inset,
        top: 0,
        height,
        transform: [{ translateY: drag.y }],
        flexDirection: 'row',
        alignItems: 'center',
        paddingHorizontal: 10,
        borderRadius: 8,
        backgroundColor: t.color.menuSolid,
        elevation: 10,
        shadowColor: '#000',
        shadowOpacity: 0.35,
        shadowRadius: 16,
        shadowOffset: { width: 0, height: 6 },
      }}
    >
      <Cover thumbs={track.thumbs} side={40} radius={t.tokens.radius.thumb} />
      <View style={{ flex: 1, marginLeft: 12 }}>
        <Text numberOfLines={1} style={[t.font('semibold', 14.5), { color: t.color.text }]}>
          {track.title}
        </Text>
        {artists ? (
          <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textDim }]}>
            {artists}
          </Text>
        ) : null}
      </View>
    </Animated.View>
  );
}
