// The colour picker (`colorpick.rs`): a swatch that opens a saturation × value square, a
// hue bar and the hex field, 216 wide. The colour applies while it's dragged.
import { useRef, useState, type ComponentRef } from 'react';
import { Modal, Pressable, TextInput, View, useWindowDimensions, type GestureResponderEvent } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { useTheme } from '../theme';

const WIDTH = 216;
const SV_H = 150;
const HUE_H = 14;

type Hsv = [number, number, number];

function parseHex(s: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(s.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

const toHex = ([r, g, b]: [number, number, number]) => '#' + [r, g, b].map((x) => Math.round(x).toString(16).padStart(2, '0')).join('');

function rgbToHsv([r, g, b]: [number, number, number]): Hsv {
  const [R, G, B] = [r / 255, g / 255, b / 255];
  const max = Math.max(R, G, B);
  const d = max - Math.min(R, G, B);
  let h = 0;
  if (d) h = max === R ? ((G - B) / d) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return [((h * 60 + 360) % 360) / 360, max ? d / max : 0, max];
}

function hsvToRgb([h, s, v]: Hsv): [number, number, number] {
  const f = (n: number) => {
    const k = (n + h * 6) % 6;
    return 255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1)));
  };
  return [f(5), f(3), f(1)];
}

/** A knob over the picker (`knob`): a dark ring, the colour under it, a white rim. */
function Knob({ x, y, color }: { x: number; y: number; color: string }) {
  return (
    <View pointerEvents="none" style={{ position: 'absolute', left: x - 9.5, top: y - 9.5, width: 19, height: 19, borderRadius: 9.5, borderWidth: 1, borderColor: 'rgba(0,0,0,0.35)', alignItems: 'center', justifyContent: 'center' }}>
      <View style={{ width: 16, height: 16, borderRadius: 8, backgroundColor: color, borderWidth: 2, borderColor: '#ffffff' }} />
    </View>
  );
}

/** A colour's swatch (`colorpick::button`): a disc in it inside a ring; a tap opens the picker. */
export function ColorSwatch({ color, name, onChange }: { color: string; name: string; onChange(hex: string): void }) {
  const t = useTheme();
  const ref = useRef<ComponentRef<typeof View>>(null);
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  // Kept between moves, so dragging through grey or black doesn't lose the hue.
  const [hsv, setHsv] = useState<Hsv>(() => rgbToHsv(parseHex(color) ?? [255, 48, 72]));
  const [text, setText] = useState(color);
  const screen = useWindowDimensions();
  const pick = (next: Hsv) => {
    setHsv(next);
    const hex = toHex(hsvToRgb(next));
    setText(hex);
    onChange(hex);
  };
  const open = () =>
    ref.current?.measureInWindow((x, y, _w, h) => {
      setHsv(rgbToHsv(parseHex(color) ?? [255, 48, 72]));
      setText(color);
      setAt({ x, y: y + h + 6 });
    });
  const area = (set: (x: number, y: number) => void) => ({
    onStartShouldSetResponder: () => true,
    onMoveShouldSetResponder: () => true,
    onResponderTerminationRequest: () => false,
    onResponderGrant: (e: GestureResponderEvent) => set(e.nativeEvent.locationX, e.nativeEvent.locationY),
    onResponderMove: (e: GestureResponderEvent) => set(e.nativeEvent.locationX, e.nativeEvent.locationY),
  });
  const clamp = (v: number) => Math.min(1, Math.max(0, v));
  const boxW = WIDTH + 2 * 14;
  const boxH = SV_H + 12 + HUE_H + 12 + 36 + 2 * 14;
  const pure = toHex(hsvToRgb([hsv[0], 1, 1]));
  return (
    <>
      <Pressable ref={ref} accessibilityRole="button" accessibilityLabel={name} onPress={open} hitSlop={6} style={{ width: 30, height: 30, alignItems: 'center', justifyContent: 'center' }}>
        <View style={{ width: 28, height: 28, borderRadius: 14, borderWidth: 1.5, borderColor: t.glass(at ? 0.45 : 0.18), alignItems: 'center', justifyContent: 'center' }}>
          <View style={{ width: 22, height: 22, borderRadius: 11, backgroundColor: color }} />
        </View>
      </Pressable>
      <Modal transparent visible={!!at} animationType="fade" onRequestClose={() => setAt(null)} statusBarTranslucent>
        <Pressable style={{ position: 'absolute', inset: 0 }} onPress={() => setAt(null)} />
        {at ? (
          <View
            style={{
              position: 'absolute',
              left: Math.max(8, Math.min(at.x + 30 - boxW, screen.width - boxW - 8)),
              top: at.y + boxH > screen.height - 24 ? Math.max(24, at.y - 36 - 12 - boxH) : at.y,
              padding: 14,
              borderRadius: t.tokens.radius.menu,
              backgroundColor: t.color.menuSolid,
              elevation: 12,
            }}
          >
            {/* Saturation across, value up. */}
            <View {...area((x, y) => pick([hsv[0], clamp(x / WIDTH), clamp(1 - y / SV_H)]))} style={{ width: WIDTH, height: SV_H, borderRadius: t.tokens.radius.menuItem ?? 8, overflow: 'hidden' }}>
              <LinearGradient colors={['#ffffff', pure]} start={{ x: 0, y: 0 }} end={{ x: 1, y: 0 }} style={{ position: 'absolute', inset: 0 }} />
              <LinearGradient colors={['rgba(0,0,0,0)', '#000000']} start={{ x: 0, y: 0 }} end={{ x: 0, y: 1 }} style={{ position: 'absolute', inset: 0 }} />
              <Knob x={Math.min(WIDTH - 4, Math.max(4, hsv[1] * WIDTH))} y={Math.min(SV_H - 4, Math.max(4, (1 - hsv[2]) * SV_H))} color={toHex(hsvToRgb(hsv))} />
            </View>
            <View {...area((x) => pick([clamp(x / WIDTH) * 0.9999, hsv[1], hsv[2]]))} style={{ width: WIDTH, height: HUE_H, marginTop: 12, borderRadius: HUE_H / 2 }}>
              <LinearGradient
                colors={['#ff0000', '#ffff00', '#00ff00', '#00ffff', '#0000ff', '#ff00ff', '#ff0000']}
                start={{ x: 0, y: 0 }}
                end={{ x: 1, y: 0 }}
                style={{ position: 'absolute', inset: 0, borderRadius: HUE_H / 2 }}
              />
              <Knob x={Math.min(WIDTH - 4, Math.max(4, hsv[0] * WIDTH))} y={HUE_H / 2} color={pure} />
            </View>
            {/* Takes a colour typed or pasted as soon as it's one. */}
            <TextInput
              value={text}
              onChangeText={(v) => {
                setText(v);
                const rgb = parseHex(v);
                if (rgb) {
                  setHsv(rgbToHsv(rgb));
                  onChange(toHex(rgb));
                }
              }}
              autoCapitalize="none"
              autoCorrect={false}
              selectionColor={t.color.accent}
              style={[t.font('regular', 14), { width: WIDTH, height: 36, marginTop: 12, borderRadius: t.tokens.radius.menuItem ?? 8, paddingHorizontal: 12, paddingVertical: 0, color: t.color.text, backgroundColor: t.glass(0.08) }]}
            />
          </View>
        ) : null}
      </Modal>
    </>
  );
}
