// The desktop's icons: Lucide glyphs from the bundled subset font, by the codepoints
// `theme::icon` names them with (src/theme.rs).
import { Text, type StyleProp, type TextStyle } from 'react-native';
import { useTheme } from '../theme';

export const I = {
  HOUSE: '\u{e0f5}',
  COMPASS: '\u{e09b}',
  LIBRARY: '\u{e100}',
  USERS: '\u{e1a4}',
  SETTINGS: '\u{e154}',
  CIRCLE_USER: '\u{e461}',
  USER: '\u{e19f}',
  SEARCH: '\u{e151}',
  X: '\u{e1b2}',
  CHEVRON_LEFT: '\u{e06e}',
  CHEVRON_RIGHT: '\u{e06f}',
  CHEVRON_UP: '\u{e070}',
  CHEVRON_DOWN: '\u{e06d}',
  SHUFFLE: '\u{e15e}',
  SKIP_BACK: '\u{e15f}',
  SKIP_FORWARD: '\u{e160}',
  REPEAT: '\u{e146}',
  REPEAT_1: '\u{e1fd}',
  PLAY: '\u{e13c}',
  PAUSE: '\u{e12e}',
  LIST_MUSIC: '\u{e2e0}',
  MIC_VOCAL: '\u{e349}',
  HEART: '\u{e0f2}',
  MUSIC: '\u{e122}',
} as const;

/** A glyph `size` points tall, in the text colour unless told. */
export function Icon({ glyph, size, color, style }: { glyph: string; size: number; color?: string; style?: StyleProp<TextStyle> }) {
  const t = useTheme();
  return (
    <Text
      allowFontScaling={false}
      style={[
        { fontFamily: t.tokens.font.icons || 'lucide', fontSize: size, lineHeight: size, includeFontPadding: false, textAlign: 'center', color: color ?? t.color.text },
        style,
      ]}
    >
      {glyph}
    </Text>
  );
}
