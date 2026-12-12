// The desktop's buttons on content pages (`widgets::pill`, `more_pill`, `chip`,
// `icon_button`): sizes, fills and the press that shrinks them, as the theme sets them.
import { Pressable, Text, View, type GestureResponderEvent } from 'react-native';
import { useTheme } from '../theme';
import { I, Icon, MIcon } from './icon';

/** How long a finger rests on something in a list before it shows as pressed
 * (`unstable_pressDelay`): Android's own wait, so that a finger that came to scroll
 * leaves the row or the card as it was. A tap still shows. */
export const TOUCH_DELAY = 100;

/** Text that reads on `hex` (`theme::on_fill`). */
export function onFill(hex: string): string {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(hex);
  if (!m) return '#ffffff';
  const [r, g, b] = [m[1], m[2], m[3]].map((x) => parseInt(x, 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.6 ? '#0c0c0c' : '#ffffff';
}

/** A pill: 38 tall, the label semibold 14, an icon 17 before it. Primary is the page's main one. */
export function Pill({ label, glyph, primary, disabled, onPress }: { label: string; glyph?: string; primary?: boolean; disabled?: boolean; onPress?(e: GestureResponderEvent): void }) {
  const t = useTheme();
  const c = t.tokens.preset.app?.controls ?? {};
  const shrink = (1 - (c.press_scale ?? 0.9)) * 10;
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} disabled={disabled} onPress={onPress} hitSlop={4}>
      {({ pressed }) => {
        let fill: string;
        let fg: string;
        if (primary && c.accent_primary) {
          fill = t.color.accent;
          fg = onFill(t.color.accent);
        } else if (primary) {
          fill = t.light ? (pressed ? '#000000' : t.color.text) : pressed ? '#ffffff' : 'rgb(240,240,240)';
          fg = t.light ? '#ffffff' : 'rgb(12,12,12)';
        } else {
          fill = t.glass((c.button_fill ?? 0.1) + (c.button_hover ?? 0.08) * (pressed ? 1 : 0));
          fg = t.color.text;
        }
        return (
          <View
            style={{
              height: 38,
              borderRadius: 19,
              paddingHorizontal: 18,
              flexDirection: 'row',
              alignItems: 'center',
              backgroundColor: fill,
              opacity: disabled ? 0.45 : 1,
              transform: [{ scaleX: pressed ? 1 - (2 * shrink) / 120 : 1 }, { scaleY: pressed ? 1 - (2 * shrink) / 38 : 1 }],
            }}
          >
            {glyph ? <Icon glyph={glyph} size={17} color={fg} style={{ width: 17, marginRight: 7 }} /> : null}
            <Text numberOfLines={1} style={[t.font('semibold', 14), { color: fg }]}>
              {label}
            </Text>
          </View>
        );
      }}
    </Pressable>
  );
}

/** A round button a pill's height, for a menu (`more_pill`). */
export function MorePill({ label, onPress }: { label: string; onPress(e: GestureResponderEvent): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} hitSlop={4}>
      {({ pressed }) => (
        <View style={{ width: 38, height: 38, borderRadius: 19, alignItems: 'center', justifyContent: 'center', backgroundColor: t.glass(0.1 + 0.08 * (pressed ? 1 : 0)) }}>
          <Icon glyph={I.ELLIPSIS_VERTICAL} size={18} />
        </View>
      )}
    </Pressable>
  );
}

/** A round button with an icon alone, 48 across (a page's actions beside its big Play).
 * `glyph` is of the first set (`I`), or with `symbol` of the second (`M`). */
export function RoundButton({ glyph, symbol, label, onPress, disabled }: { glyph: string; symbol?: boolean; label: string; onPress(e: GestureResponderEvent): void; disabled?: boolean }) {
  const t = useTheme();
  const c = t.tokens.preset.app?.controls ?? {};
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} disabled={disabled} hitSlop={4}>
      {({ pressed }) => (
        <View
          style={{
            width: 48,
            height: 48,
            borderRadius: 24,
            alignItems: 'center',
            justifyContent: 'center',
            backgroundColor: t.glass((c.button_fill ?? 0.1) + (c.button_hover ?? 0.08) * (pressed ? 1 : 0)),
            opacity: disabled ? 0.45 : 1,
          }}
        >
          {symbol ? <MIcon glyph={glyph} size={24} /> : <Icon glyph={glyph} size={21} />}
        </View>
      )}
    </Pressable>
  );
}

/** A chip, as YouTube Music's: 32 tall with small corners; picked, it's filled with the text's colour. */
export function Chip({ label, selected, onPress }: { label: string; selected: boolean; onPress(): void }) {
  const t = useTheme();
  const look = t.tokens.preset.app?.chip_look ?? {};
  const height = 32;
  const radius = t.tokens.preset.app?.chip_radius ?? Math.min(16, Math.max(4, t.tokens.radius.widget * 0.55));
  return (
    <Pressable accessibilityRole="button" accessibilityState={{ selected }} accessibilityLabel={label} onPress={onPress} unstable_pressDelay={TOUCH_DELAY}>
      {({ pressed }) => (
        <View
          style={{
            height,
            borderRadius: radius,
            paddingHorizontal: 12,
            justifyContent: 'center',
            backgroundColor: selected ? t.color.text : t.glass((look.fill ?? 0.1) + 0.06 * (pressed ? 1 : 0)),
          }}
        >
          <Text numberOfLines={1} style={[t.font(look.weight ?? 'regular', 14), { color: selected ? t.color.onText : t.color.text }]}>
            {label}
          </Text>
        </View>
      )}
    </Pressable>
  );
}

/** A glyph button of the player's: `size` points in a `size + 16` square, dimmed as it's
 * pressed, with the theme's icon scale; `dot`: the accent's dot under one that's on. */
export function GlyphButton({ glyph, size, label, onPress, color, dot }: { glyph: string; size: number; label: string; onPress(e: GestureResponderEvent): void; color?: string; dot?: boolean }) {
  const t = useTheme();
  const side = size + 16;
  const chrome = t.tokens.preset.chrome ?? {};
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      accessibilityState={dot == null ? undefined : { selected: dot }}
      onPress={onPress}
      hitSlop={6}
      style={({ pressed }) => ({ width: side, height: side, alignItems: 'center', justifyContent: 'center', opacity: (chrome.icon_alpha ?? 1) * (pressed ? 0.6 : 1) })}
    >
      <Icon glyph={glyph} size={size * (chrome.icon_scale ?? 1)} color={color} />
      {dot ? <View style={{ position: 'absolute', bottom: 0, width: 4, height: 4, borderRadius: 2, backgroundColor: t.color.accent }} /> : null}
    </Pressable>
  );
}

/** An icon in a 34-point circle that lights up as it's pressed (`icon_button`). */
export function IconButton({ glyph, size, label, onPress, disabled, color }: { glyph: string; size: number; label: string; onPress(e: GestureResponderEvent): void; disabled?: boolean; color?: string }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={label} onPress={onPress} disabled={disabled} hitSlop={4}>
      {({ pressed }) => (
        <View style={{ width: 34, height: 34, borderRadius: 17, alignItems: 'center', justifyContent: 'center', backgroundColor: pressed ? t.glass(0.1) : 'transparent', opacity: disabled ? 0.35 : 1 }}>
          <Icon glyph={glyph} size={size} color={color} />
        </View>
      )}
    </Pressable>
  );
}
