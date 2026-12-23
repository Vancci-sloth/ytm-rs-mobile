// "Play on" (`pages::play_on_menu`), as the core lists it (mobile/rust/src/play_on.rs):
// this phone, then speakers on the network under the switch that looks for them. It pops
// up under what opened it (Settings › Sound's button, Now playing's), and stays open on a
// speaker picked, to watch it connect or pick again; a tap outside or Back closes it.
import { useEffect, useState, useSyncExternalStore, type ReactNode } from 'react';
import { ActivityIndicator, Animated, BackHandler, Pressable, ScrollView, Text, View, useWindowDimensions } from 'react-native';
import { readPlayOn, setSetting, share, useInsets, type PlayOn, type PlayOnSpeaker } from '../core';
import { useTheme } from '../theme';
import { I, Icon } from './icon';

/** Where it was asked for (the button's bottom edge, its right end), and what it lists. */
type Open = { right: number; top: number; above: number; at: number; view: PlayOn };

let open: Open | null = null;
const subs = new Set<() => void>();
const set = (o: Open | null) => {
  open = o;
  subs.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

/** Pops "Play on" up under the button at (x, y, w, h), in window coordinates. Opening
 * looks for speakers again, so ones that just came on turn up. */
export const openPlayOn = (x: number, y: number, w: number, h: number) => set({ right: x + w, top: y + h + 4, above: y - 4, at: Date.now(), view: readPlayOn(true) });
export const closePlayOn = () => set(null);

/** How often it's read again while open: speakers turn up and connect meanwhile. */
const POLL_MS = 400;

export function PlayOnLayer() {
  const shown = useSyncExternalStore(subscribe, () => open);
  // Each opening measures itself afresh.
  return shown ? <Popup key={shown.at} at={shown} /> : null;
}

function Popup({ at }: { at: Open }) {
  const t = useTheme();
  const view = at.view;
  const { width, height } = useWindowDimensions();
  const insets = useInsets();
  const [h, setH] = useState(0);
  const [fade] = useState(() => new Animated.Value(0));

  useEffect(() => {
    const timer = setInterval(() => {
      if (!open) return;
      // Drawn again only when a speaker came, went or connected.
      const view = share(open.view, readPlayOn(false));
      if (view !== open.view) set({ ...open, view });
    }, POLL_MS);
    fade.setValue(0);
    Animated.timing(fade, { toValue: 1, duration: t.dur(0.12), useNativeDriver: true }).start();
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      closePlayOn();
      return true;
    });
    return () => {
      clearInterval(timer);
      sub.remove();
    };
  }, [fade, t]);

  const w = Math.min(320, width - 16);
  const inset = t.tokens.radius.menuInset ?? 6;
  const left = Math.max(8, Math.min(at.right - w, width - w - 8));
  // As tall as what's in it: it scrolls only past what the screen has room for.
  const room = Math.max(200, height - insets.top - insets.bottom - 140);
  const floor = height - insets.bottom - 8;
  const top = h && at.top + h > floor ? Math.max(insets.top + 8, Math.min(at.above - h, floor - h)) : at.top;
  const pick = (id: string) => setSetting('output_device', id);
  return (
    <View style={{ position: 'absolute', inset: 0 }}>
      <Pressable style={{ position: 'absolute', inset: 0 }} onPress={closePlayOn} />
      <Animated.View
        onLayout={(e) => setH(e.nativeEvent.layout.height)}
        style={{
          position: 'absolute',
          left,
          top,
          width: w,
          maxHeight: room,
          padding: inset,
          borderRadius: t.tokens.radius.menu,
          backgroundColor: t.color.menuSolid,
          opacity: fade,
          elevation: 12,
          shadowColor: '#000',
          shadowOpacity: t.color.popupShadow,
          shadowRadius: 24,
          shadowOffset: { width: 0, height: 8 },
        }}
      >
        <ScrollView bounces={false}>
          {/* A phone plays at once: nothing to watch, so the menu closes as it did. */}
          <Row
            label={view.phone.label}
            lead={<Icon glyph={view.phone.glyph} size={16} color={t.color.textDim} />}
            picked={view.phone.picked}
            onPress={() => {
              closePlayOn();
              if (!view.phone.picked) pick('');
            }}
          />
          <View style={{ height: 11, justifyContent: 'center' }}>
            <View style={{ height: 1, marginHorizontal: 8, backgroundColor: t.glassPanel(0.08) }} />
          </View>
          <View style={{ height: 26, justifyContent: 'center' }}>
            <Text style={[t.font('semibold', 11), { color: t.color.textFaint, marginLeft: 12, marginTop: 4 }]}>{view.network.toUpperCase()}</Text>
          </View>
          <SwitchRow glyph={view.switch.glyph} label={view.switch.label} on={view.switch.on} onPress={() => setSetting('local_network', !view.switch.on)} />
          {view.speakers.map((s) => (
            <SpeakerRow key={s.id} s={s} onPress={() => pick(s.id)} />
          ))}
          {view.note ? (
            <View style={{ height: 30, flexDirection: 'row', alignItems: 'center' }}>
              <View style={{ width: 38, alignItems: 'center' }}>{view.note.looking ? <ActivityIndicator size={12} color={t.color.textFaint} /> : null}</View>
              <Text numberOfLines={1} style={[t.font('regular', 13), { color: t.color.textFaint, flex: 1, marginRight: 12 }]}>
                {view.note.text}
              </Text>
            </View>
          ) : null}
        </ScrollView>
      </Animated.View>
    </View>
  );
}

/** A row with its icon, its label and a check on the one picked (`option_row_marked`). */
function Row({ label, lead, picked, onPress }: { label: string; lead: ReactNode; picked: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="menuitem"
      accessibilityLabel={label}
      accessibilityState={{ selected: picked }}
      onPress={onPress}
      style={({ pressed }) => ({ height: 40, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: t.glass((picked ? 0.05 : 0) + (pressed ? 0.08 : 0)), flexDirection: 'row', alignItems: 'center' })}
    >
      <View style={{ width: 38, alignItems: 'center' }}>{lead}</View>
      <Text numberOfLines={1} style={[t.font(picked ? 'semibold' : 'regular', 14), { color: t.color.text, flex: 1 }]}>
        {label}
      </Text>
      {picked ? <Icon glyph={I.CHECK} size={15} color={t.color.text} style={{ width: 32, textAlign: 'center' }} /> : null}
    </Pressable>
  );
}

/** Find speakers on your network, a switch at the row's end: a tap anywhere turns it over
 * (`switch_row`). It's the setting in Settings › Sound, so it stays on. */
function SwitchRow({ glyph, label, on, onPress }: { glyph: string; label: string; on: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked: on }}
      onPress={onPress}
      style={({ pressed }) => ({ minHeight: 40, paddingVertical: 8, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: t.glass(pressed ? 0.08 : 0), flexDirection: 'row', alignItems: 'center' })}
    >
      <View style={{ width: 38, alignItems: 'center' }}>
        <Icon glyph={glyph} size={15} color={t.color.textDim} />
      </View>
      <Text style={[t.font('regular', 14), { color: t.color.text, flex: 1 }]}>{label}</Text>
      <View style={{ width: 34, height: 20, borderRadius: 10, marginHorizontal: 12, backgroundColor: on ? t.color.accent : t.glass(0.16), justifyContent: 'center' }}>
        <View style={{ width: 14, height: 14, borderRadius: 7, marginLeft: on ? 17 : 3, backgroundColor: '#ffffff' }} />
      </View>
    </Pressable>
  );
}

/** A speaker on the network (`speaker_row`): its kind's icon, its name and kind, and on the
 * one picked a check, a spinner while it connects, or why it isn't playing under it. */
function SpeakerRow({ s, onPress }: { s: PlayOnSpeaker; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable
      accessibilityRole="menuitem"
      accessibilityLabel={s.name}
      accessibilityState={{ selected: s.picked, busy: s.connecting }}
      onPress={onPress}
      style={({ pressed }) => ({ minHeight: 40, paddingVertical: 6, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: t.glass((s.picked ? 0.05 : 0) + (pressed ? 0.08 : 0)), justifyContent: 'center' })}
    >
      <View style={{ flexDirection: 'row', alignItems: 'center' }}>
        <View style={{ width: 38, alignItems: 'center' }}>
          <Icon glyph={s.glyph} size={15} color={t.color.textDim} />
        </View>
        <Text numberOfLines={1} style={[t.font(s.picked ? 'semibold' : 'regular', 14), { color: t.color.text, flex: 1 }]}>
          {s.name}
        </Text>
        <Text style={[t.font('regular', 12), { color: t.color.textFaint, marginLeft: 10, marginRight: s.picked ? 0 : 12 }]}>{s.kind}</Text>
        {s.picked ? (
          <View style={{ width: 32, alignItems: 'center' }}>{s.connecting ? <ActivityIndicator size={14} color={t.color.text} /> : <Icon glyph={I.CHECK} size={15} color={t.color.text} />}</View>
        ) : null}
      </View>
      {s.failed ? (
        <Text numberOfLines={2} style={[t.font('regular', 12), { color: t.color.textDim, marginLeft: 38, marginRight: 16, marginTop: 2 }]}>
          {s.failed}
        </Text>
      ) : null}
    </Pressable>
  );
}
