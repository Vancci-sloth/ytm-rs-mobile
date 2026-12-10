// Settings' controls (`pages::toggle`, `dropdown_button` and its popup, `step_slider_home`),
// drawn as the desktop draws them; a press stands in for the hover a finger hasn't.
import { useRef, useState, type ComponentRef } from 'react';
import { Animated, Image, Modal, PixelRatio, Pressable, ScrollView, Text, View, useWindowDimensions, type GestureResponderEvent } from 'react-native';
import { tr } from '../core';
import YtmCore from '../modules/ytm-core';
import { colorOf, css, useTheme, withAlpha } from '../theme';
import { useAnimBool } from './anim';
import { I, Icon } from './icon';

const drawn = new Map<string, string | null>();

/** A Lucide outline the icon font hasn't got (`vector::lucide`): path data in its 24-unit
 * box, drawn by the core as the desktop draws it, in `color`. */
export function PathIcon({ d, size, color }: { d: string; size: number; color: string }) {
  const px = Math.round(size * PixelRatio.get());
  const key = `${px}:${d}`;
  if (!drawn.has(key)) drawn.set(key, YtmCore.iconPng(d, px));
  const uri = drawn.get(key);
  return uri ? <Image source={{ uri, width: px, height: px }} style={{ width: size, height: size, tintColor: color }} /> : null;
}

/** A switch (`toggle`): the theme's size (44×26), its knob sliding over in 0.16 s as the
 * track takes the accent. Faded while it can't be used. */
export function Toggle({ on, enabled = true, label, onChange }: { on: boolean; enabled?: boolean; label: string; onChange(on: boolean): void }) {
  const t = useTheme();
  const tl = t.tokens.preset.app?.toggle_look ?? {};
  const [w, h] = tl.size ?? [44, 26];
  const knob = (tl.knob ?? 20) / 2;
  const v = useAnimBool(on, t.dur(0.16), !!t.tokens.preset.app?.controls?.spring);
  const fade = enabled ? 1 : 0.4;
  const own: [number, number, number] | null = tl.color ?? null;
  const accent = own ? `rgb(${own[0]},${own[1]},${own[2]})` : t.color.accent;
  // A Material switch (`track_alpha`): the knob stands taller than its track and takes the
  // colour, the track a part of it.
  const material: number | null = tl.track_alpha ?? null;
  const off = tl.outline ? 'rgba(0,0,0,0)' : t.glass(material ?? 0.16);
  const onTrack = material != null && own ? `rgba(${own[0]},${own[1]},${own[2]},${material})` : material != null ? css(withAlpha(colorOf(accent), material)) : accent;
  // On a pale accent a white knob would vanish into its track.
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(accent);
  const pale = !!m && parseInt(m[1], 16) + parseInt(m[2], 16) + parseInt(m[3], 16) > 620 && !tl.on_outline;
  return (
    <Pressable
      accessibilityRole="switch"
      accessibilityLabel={label}
      accessibilityState={{ checked: on, disabled: !enabled }}
      disabled={!enabled}
      onPress={() => onChange(!on)}
      hitSlop={h < 20 ? 14 : 8}
      style={{ width: w, height: h, opacity: fade }}
    >
      <Animated.View style={{ position: 'absolute', inset: 0, borderRadius: h / 2, backgroundColor: v.interpolate({ inputRange: [0, 1], outputRange: [off, onTrack], extrapolate: 'clamp' }) }} />
      {tl.outline ? (
        <Animated.View
          style={{
            position: 'absolute',
            inset: 0,
            borderRadius: h / 2,
            borderWidth: tl.off_outline ? tl.off_outline[0] : 1.5,
            borderColor: tl.off_outline ? (t.light ? `rgba(0,0,0,${tl.off_outline[1]})` : `rgba(255,255,255,${tl.off_outline[1]})`) : t.color.textDim,
            opacity: v.interpolate({ inputRange: [0, 1], outputRange: [1, 0], extrapolate: 'clamp' }),
          }}
        />
      ) : null}
      {tl.on_outline ? (
        <Animated.View style={{ position: 'absolute', inset: 0, borderRadius: h / 2, backgroundColor: t.shade(1), borderWidth: 2, borderColor: '#ffffff', opacity: v }} />
      ) : null}
      <Animated.View
        style={{
          position: 'absolute',
          top: h / 2 - knob,
          left: h / 2 - knob,
          width: 2 * knob,
          height: 2 * knob,
          transform: [{ translateX: v.interpolate({ inputRange: [0, 1], outputRange: [0, w - h] }) }],
        }}
      >
        <View style={{ position: 'absolute', top: 1, width: 2 * knob, height: 2 * knob, borderRadius: knob, backgroundColor: t.shade(0.25) }} />
        <View style={{ width: 2 * knob, height: 2 * knob, borderRadius: knob, backgroundColor: on ? (material != null ? accent : pale ? 'rgb(24,24,24)' : '#ffffff') : tl.outline ? t.color.textDim : material != null ? 'rgb(236,236,236)' : '#ffffff' }} />
      </Animated.View>
    </Pressable>
  );
}

type Option = { value: string; label: string };

/** A flat list's choice (`settings_flat`), as YouTube Music has it: the value in the summary's
 * grey at the row's end, and its options in a dialog (the row's name in bold 20, a radio
 * and a label of 18 on rows 48 tall, Cancel in capitals at the bottom right). `opened` is the
 * row's, when it opens the dialog too. */
function ChoiceDialog({ value, label, options, width, name, enabled, opened, onPick }: { value: string; label: string; options: Option[]; width: number; name: string; enabled: boolean; opened?: Opened; onPick(v: string): void }) {
  const t = useTheme();
  const screen = useWindowDimensions();
  const mine = useState(false);
  const [shown, setShown] = opened ?? mine;
  const own: [number, number, number] | null = t.tokens.preset.app?.toggle_look?.color ?? null;
  const accent = own ? `rgb(${own[0]},${own[1]},${own[2]})` : t.color.accent;
  const rowH = 48;
  const chosen = Math.max(0, options.findIndex((o) => o.value === value));
  const listH = Math.min(options.length * rowH, screen.height - 320);
  return (
    <>
      <Pressable accessibilityRole="button" accessibilityLabel={name} accessibilityValue={{ text: label }} disabled={!enabled} onPress={() => setShown(true)} hitSlop={14} style={{ opacity: enabled ? 1 : 0.4, maxWidth: Math.min(width, screen.width * 0.4) }}>
        <Text numberOfLines={2} style={[t.font('regular', 14), { lineHeight: 19, color: t.color.textDim, textAlign: 'right' }]}>
          {label}
        </Text>
      </Pressable>
      <Modal transparent visible={shown} animationType="fade" onRequestClose={() => setShown(false)} statusBarTranslucent navigationBarTranslucent>
        <Pressable accessibilityLabel={tr('ui-cancel')} style={{ position: 'absolute', inset: 0, backgroundColor: 'rgba(0,0,0,0.6)' }} onPress={() => setShown(false)} />
        <View pointerEvents="box-none" style={{ flex: 1, justifyContent: 'center', paddingHorizontal: 27 }}>
          <View style={{ borderRadius: 2, backgroundColor: t.color.menuSolid, elevation: 24 }}>
            <Text accessibilityRole="header" style={[t.font('bold', 20), { lineHeight: 29, color: t.color.text, marginTop: 18, marginHorizontal: 24, marginBottom: 8 }]}>
              {name}
            </Text>
            <ScrollView style={{ maxHeight: listH }} contentOffset={{ x: 0, y: Math.max(0, (chosen + 1) * rowH - listH) }}>
              {options.map((o) => {
                const sel = o.value === value;
                return (
                  <Pressable
                    key={o.value}
                    accessibilityRole="radio"
                    accessibilityState={{ checked: sel }}
                    android_ripple={{ color: t.glass(0.1) }}
                    onPress={() => {
                      setShown(false);
                      if (!sel) onPick(o.value);
                    }}
                    style={{ height: rowH, flexDirection: 'row', alignItems: 'center' }}
                  >
                    <View style={{ marginLeft: 26, width: 20, height: 20, borderRadius: 10, borderWidth: 2, borderColor: sel ? accent : t.color.textDim, alignItems: 'center', justifyContent: 'center' }}>
                      {sel ? <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: accent }} /> : null}
                    </View>
                    <Text numberOfLines={1} style={[t.font('regular', 18), { flex: 1, color: t.color.text, marginLeft: 25, marginRight: 24 }]}>
                      {o.label}
                    </Text>
                  </Pressable>
                );
              })}
            </ScrollView>
            <View style={{ height: 62, flexDirection: 'row', justifyContent: 'flex-end', alignItems: 'center', paddingHorizontal: 12 }}>
              <Pressable accessibilityRole="button" android_ripple={{ color: t.glass(0.1) }} onPress={() => setShown(false)} style={{ height: 36, paddingHorizontal: 12, justifyContent: 'center' }}>
                <Text style={[t.font('semibold', 14), { color: t.color.text, textTransform: 'uppercase' }]}>{tr('ui-cancel')}</Text>
              </Pressable>
            </View>
          </View>
        </View>
      </Modal>
    </>
  );
}

/** Whether a row's choice is open, and the way to say so: the row's own state. */
export type Opened = [boolean, (open: boolean) => void];

/** A dropdown (`dropdown_button`): the value chosen and a chevron on a glass pill 36 tall;
 * a tap opens its options (`option_row`, 34 each, the chosen one ticked), scrolling to it.
 * In a flat list it's [`ChoiceDialog`]. */
export function Dropdown(p: { value: string; label: string; options: Option[]; width: number; name: string; enabled?: boolean; opened?: Opened; onPick(v: string): void }) {
  const t = useTheme();
  return t.tokens.preset.app?.settings_flat ? <ChoiceDialog {...p} enabled={p.enabled ?? true} /> : <DropdownPill {...p} />;
}

function DropdownPill({ value, label, options, width, name, enabled = true, onPick }: { value: string; label: string; options: Option[]; width: number; name: string; enabled?: boolean; onPick(v: string): void }) {
  const t = useTheme();
  const ref = useRef<ComponentRef<typeof View>>(null);
  const [at, setAt] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const screen = useWindowDimensions();
  const open = () =>
    ref.current?.measureInWindow((x, y, w, h) => {
      setAt({ x, y, w, h });
    });
  const rowH = 34;
  const popW = Math.min(Math.max(width, 200), screen.width - 16);
  const listH = Math.min(options.length * (rowH + 2) + 12, 320);
  const chosen = Math.max(0, options.findIndex((o) => o.value === value));
  let top = 0;
  if (at) {
    const below = at.y + at.h + 4;
    top = below + listH <= screen.height - 24 ? below : Math.max(24, at.y - 4 - listH);
  }
  return (
    <>
      <Pressable ref={ref} accessibilityRole="button" accessibilityLabel={name} accessibilityValue={{ text: label }} disabled={!enabled} onPress={open} style={{ opacity: enabled ? 1 : 0.4 }}>
        {({ pressed }) => (
          <View style={{ width: Math.min(width, screen.width - 72), height: 36, borderRadius: t.corner(10), backgroundColor: t.glass(0.08 + 0.05 * (pressed || at ? 1 : 0)), justifyContent: 'center' }}>
            <Text numberOfLines={1} style={[t.font('regular', 14), { color: t.color.text, marginLeft: 14, marginRight: 30 }]}>
              {label}
            </Text>
            <Icon glyph={at ? I.CHEVRON_UP : I.CHEVRON_DOWN} size={15} color={at ? t.color.text : t.color.textDim} style={{ position: 'absolute', right: 18 - 7.5, width: 15 }} />
          </View>
        )}
      </Pressable>
      <Modal transparent visible={!!at} animationType="fade" onRequestClose={() => setAt(null)} statusBarTranslucent>
        <Pressable style={{ position: 'absolute', inset: 0 }} onPress={() => setAt(null)} />
        {at ? (
          <View
            style={{
              position: 'absolute',
              left: Math.max(8, Math.min(at.x + at.w - popW, screen.width - popW - 8)),
              top,
              width: popW,
              maxHeight: listH,
              padding: t.tokens.radius.menuInset ?? 6,
              borderRadius: t.tokens.radius.menu,
              backgroundColor: t.color.menuSolid,
              elevation: 12,
              shadowColor: '#000',
              shadowOpacity: t.color.popupShadow,
              shadowRadius: 24,
              shadowOffset: { width: 0, height: 8 },
            }}
          >
            <ScrollView contentOffset={{ x: 0, y: Math.max(0, chosen * (rowH + 2) - listH / 2 + rowH) }}>
              {options.map((o) => {
                const sel = o.value === value;
                return (
                  <Pressable
                    key={o.value}
                    accessibilityRole="menuitem"
                    accessibilityState={{ selected: sel }}
                    onPress={() => {
                      setAt(null);
                      if (!sel) onPick(o.value);
                    }}
                    style={({ pressed }) => ({ height: rowH, marginVertical: 1, borderRadius: t.tokens.radius.menuItem ?? 8, justifyContent: 'center', backgroundColor: pressed ? t.glass(0.08) : sel ? t.glass(0.05) : 'transparent' })}
                  >
                    <Text numberOfLines={1} style={[t.font(sel ? 'semibold' : 'regular', 14), { color: t.color.text, marginLeft: 12, marginRight: sel ? 32 : 12 }]}>
                      {o.label}
                    </Text>
                    {sel ? <Icon glyph={I.CHECK} size={15} color={t.color.text} style={{ position: 'absolute', right: 16 - 7.5, width: 15 }} /> : null}
                  </Pressable>
                );
              })}
            </ScrollView>
          </View>
        ) : null}
      </Modal>
    </>
  );
}

export type SliderSpec = { value: number; min: number; max: number; step: number; fillFrom: number | null; home: number | null; lo: string; hi: string; labels: string[] };

/** A step slider (`step_slider_home`): the low end's label, a 4-point track filled in the
 * accent from `fillFrom` to the knob, the high end's, then the value. A tap or a drag
 * sets it to the nearest step; a double tap goes home. While it's held, the page doesn't
 * scroll (`hold`). */
export function StepSlider({ spec, name, enabled = true, hold, onChange }: { spec: SliderSpec; name: string; enabled?: boolean; hold?(held: boolean): void; onChange(v: number): void }) {
  const t = useTheme();
  const { min, max, step } = spec;
  const [dragging, setDragging] = useState<number | null>(null);
  const shown = dragging ?? spec.value;
  const box = useRef({ x: 0, w: 1 });
  const track = useRef<ComponentRef<typeof View>>(null);
  const lastTap = useRef(0);
  const sent = useRef(spec.value);
  const snap = (v: number) => Math.min(max, Math.max(min, Math.round((v - min) / step) * step + min));
  const at = (pageX: number) => snap(min + ((pageX - box.current.x - 8) / Math.max(1, box.current.w - 16)) * (max - min));
  const send = (v: number) => {
    setDragging(v);
    if (v !== sent.current) {
      sent.current = v;
      onChange(v);
    }
  };
  const done = () => {
    hold?.(false);
    setDragging(null);
  };
  const handlers = {
    onStartShouldSetResponder: () => enabled,
    onMoveShouldSetResponder: () => enabled,
    onResponderTerminationRequest: () => false,
    onResponderGrant: (e: GestureResponderEvent) => {
      hold?.(true);
      sent.current = spec.value;
      const now = e.nativeEvent.timestamp;
      if (spec.home != null && now - lastTap.current < 300) {
        lastTap.current = 0;
        send(spec.home);
        return;
      }
      lastTap.current = now;
      const pageX = e.nativeEvent.pageX;
      track.current?.measure((_x, _y, w, _h, px) => {
        box.current = { x: px, w };
        send(at(pageX));
      });
    },
    onResponderMove: (e: GestureResponderEvent) => send(at(e.nativeEvent.pageX)),
    onResponderRelease: done,
    onResponderTerminate: done,
  };
  const frac = (v: number) => (v - min) / (max - min);
  const from = frac(spec.fillFrom ?? min);
  const k = frac(shown);
  const i = Math.round((shown - min) / step);
  const label = spec.labels[i] ?? '';
  const r = 7 + (dragging != null ? 1 : 0);
  return (
    <View accessibilityRole="adjustable" accessibilityLabel={name} accessibilityValue={{ text: label }} style={{ flexDirection: 'row', alignItems: 'center', height: 26, flexShrink: 1, opacity: enabled ? 1 : 0.45 }}>
      <Text style={[t.font('regular', 12), { color: t.color.textDim }]}>{spec.lo}</Text>
      <View ref={track} {...handlers} style={{ width: 170, minWidth: 60, flexShrink: 1, height: 26, marginHorizontal: 6, justifyContent: 'center' }}>
        <View style={{ marginHorizontal: 8, height: 4, borderRadius: 2, backgroundColor: t.glass(0.15) }}>
          <View style={{ position: 'absolute', top: 0, bottom: 0, left: `${Math.min(from, k) * 100}%`, width: `${Math.abs(k - from) * 100}%`, borderRadius: 2, backgroundColor: t.color.accent }} />
        </View>
        <View pointerEvents="none" style={{ position: 'absolute', left: 8, right: 8, top: 0, bottom: 0 }}>
          <View style={{ position: 'absolute', left: `${k * 100}%`, top: 13 - r + 1, marginLeft: -r, width: 2 * r, height: 2 * r, borderRadius: r, backgroundColor: t.shade(0.25) }} />
          <View style={{ position: 'absolute', left: `${k * 100}%`, top: 13 - r, marginLeft: -r, width: 2 * r, height: 2 * r, borderRadius: r, backgroundColor: '#ffffff' }} />
        </View>
      </View>
      <Text style={[t.font('regular', 12), { color: t.color.textDim }]}>{spec.hi}</Text>
      <Text numberOfLines={1} style={[t.font('semibold', 13), { color: t.color.text, width: 52, marginLeft: 6, textAlign: 'right' }]}>
        {label}
      </Text>
    </View>
  );
}

export type EqSpec = { gains: number[]; curve: number[]; max: number; labels: string[]; freqs: string[] };

/** The equalizer's bands (`eq_bands`): ten vertical sliders 210 tall over the curve they
 * make together, ±12 dB down the side and the bands' frequencies under them. A finger on
 * a column sets it in half decibels; a double tap puts it back to 0 dB. */
export function EqBands({ spec, enabled, zero, hold, onChange }: { spec: EqSpec; enabled: boolean; zero: string; hold?(held: boolean): void; onChange(band: number, db: number): void }) {
  const t = useTheme();
  const [w, setW] = useState(0);
  const [held, setHeld] = useState<{ band: number; db: number } | null>(null);
  const lastTap = useRef({ band: -1, at: 0 });
  const H = 210;
  const GUTTER = 34;
  const top = 26;
  const bottom = H - 30;
  const mid = (top + bottom) / 2;
  const max = spec.max;
  const fade = enabled ? 1 : 0.45;
  const colW = (w - GUTTER) / 10;
  const xOf = (i: number) => GUTTER + colW * (i + 0.5);
  const yOf = (db: number) => mid - (db / max) * ((bottom - top) / 2);
  const gains = spec.gains.map((g, i) => (held?.band === i ? held.db : g));
  const dbAt = (y: number) => Math.min(max, Math.max(-max, Math.round(((mid - y) / ((bottom - top) / 2)) * max * 2) / 2));
  const label = (v: number) => (Math.abs(v) < 0.05 ? zero : v > 0 ? `+${v} dB` : `−${-v} dB`);
  const set = (band: number, db: number) => {
    setHeld({ band, db });
    if (db !== spec.gains[band]) onChange(band, db);
  };
  const bandOf = (x: number) => Math.min(9, Math.max(0, Math.floor((x - GUTTER) / Math.max(colW, 1))));
  // The curve as short lines between its samples.
  const pts = spec.curve.map((db, k) => ({ x: xOf((9 * k) / (spec.curve.length - 1)), y: yOf(db) }));
  return (
    <View
      onLayout={(e) => setW(e.nativeEvent.layout.width)}
      style={{ height: H, opacity: fade }}
      onStartShouldSetResponder={() => enabled}
      onMoveShouldSetResponder={() => enabled}
      onResponderTerminationRequest={() => false}
      onResponderGrant={(e) => {
        const { locationX: x, locationY: y, timestamp } = e.nativeEvent;
        if (x < GUTTER - 6) return;
        hold?.(true);
        const band = bandOf(x);
        if (lastTap.current.band === band && timestamp - lastTap.current.at < 300) {
          lastTap.current = { band: -1, at: 0 };
          set(band, 0);
          return;
        }
        lastTap.current = { band, at: timestamp };
        set(band, dbAt(y));
      }}
      onResponderMove={(e) => held && set(held.band, dbAt(e.nativeEvent.locationY))}
      onResponderRelease={() => {
        hold?.(false);
        setHeld(null);
      }}
      onResponderTerminate={() => {
        hold?.(false);
        setHeld(null);
      }}
    >
      {w ? (
        <View pointerEvents="none" style={{ position: 'absolute', inset: 0 }}>
          {[
            [max, '+12'],
            [0, '0'],
            [-max, '−12'],
          ].map(([db, text]) => (
            <Text key={text} style={[t.font('regular', 11.5), { position: 'absolute', left: 0, top: yOf(db as number) - 8, color: t.color.textDim }]}>
              {text}
            </Text>
          ))}
          <View style={{ position: 'absolute', left: xOf(-0.5), width: colW * 10, top: mid, height: 1, backgroundColor: t.glass(0.1) }} />
          {pts.slice(1).map((b, k) => {
            const a = pts[k];
            const len = Math.hypot(b.x - a.x, b.y - a.y);
            const angle = Math.atan2(b.y - a.y, b.x - a.x);
            return (
              <View
                key={k}
                style={{ position: 'absolute', left: (a.x + b.x) / 2 - len / 2, top: (a.y + b.y) / 2 - 1, width: len + 0.6, height: 2, backgroundColor: t.color.accent, opacity: 0.55, transform: [{ rotate: `${angle}rad` }] }}
              />
            );
          })}
          {gains.map((g, i) => {
            const x = xOf(i);
            const ky = yOf(g);
            const r = 7 + (held?.band === i ? 1 : 0);
            return (
              <View key={i}>
                <View style={{ position: 'absolute', left: x - 2, top, width: 4, height: bottom - top, borderRadius: 2, backgroundColor: t.glass(0.15) }} />
                <View style={{ position: 'absolute', left: x - 2, top: Math.min(mid, ky), width: 4, height: Math.abs(ky - mid), borderRadius: 2, backgroundColor: t.color.accent }} />
                <View style={{ position: 'absolute', left: x - r, top: ky - r + 1, width: 2 * r, height: 2 * r, borderRadius: r, backgroundColor: t.shade(0.25) }} />
                <View style={{ position: 'absolute', left: x - r, top: ky - r, width: 2 * r, height: 2 * r, borderRadius: r, backgroundColor: '#ffffff' }} />
                {held?.band === i ? (
                  <Text style={[t.font('semibold', 12), { position: 'absolute', left: x - 40, width: 80, top: 9 - 8, textAlign: 'center', color: t.color.text }]}>{label(g)}</Text>
                ) : null}
                <Text style={[t.font('regular', 12), { position: 'absolute', left: x - 24, width: 48, top: H - 12 - 8, textAlign: 'center', color: t.color.textDim }]}>{spec.freqs[i]}</Text>
              </View>
            );
          })}
        </View>
      ) : null}
    </View>
  );
}

/** A lyrics source's row (`settings_lyrics`, Lyrics sources): its switch, name and kind
 * of timing, and ↑ ↓ to move it in the order. */
export function SourceRow({ name, on, sync, up, down, upTip, downTip, onChange }: { name: string; on: boolean; sync: string; up: boolean; down: boolean; upTip: string; downTip: string; onChange(act: 'toggle' | 'up' | 'down'): void }) {
  const t = useTheme();
  const arrow = (dir: 'up' | 'down', can: boolean, tip: string) => (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={tip}
      disabled={!can}
      onPress={() => onChange(dir)}
      hitSlop={4}
      style={({ pressed }) => ({ minWidth: 28, height: 24, borderRadius: t.corner(6), alignItems: 'center', justifyContent: 'center', backgroundColor: t.glass(pressed ? 0.16 : 0.08), opacity: can ? 1 : 0.4 })}
    >
      <Text style={[t.font('regular', 14), { color: t.color.text }]}>{dir === 'up' ? '↑' : '↓'}</Text>
    </Pressable>
  );
  return (
    <View style={{ height: 34, flexDirection: 'row', alignItems: 'center', marginVertical: 2 }}>
      <Toggle on={on} label={name} onChange={() => onChange('toggle')} />
      <Text numberOfLines={1} style={[t.font('semibold', 13.5), { color: on ? t.color.text : t.color.textDim, marginLeft: 10, flexShrink: 1 }]}>
        {name}
      </Text>
      <Text style={[t.font('regular', 12), { color: t.color.textDim, marginLeft: 6 }]}>{sync}</Text>
      <View style={{ flex: 1 }} />
      <View style={{ flexDirection: 'row', columnGap: 6 }}>
        {arrow('up', up, upTip)}
        {arrow('down', down, downTip)}
      </View>
    </View>
  );
}
