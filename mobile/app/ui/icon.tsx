// The desktop's icons: Lucide glyphs from the bundled subset font, by the codepoints
// `theme::icon` names them with (src/theme.rs).
import { Text, type StyleProp, type TextStyle } from 'react-native';
import { useTheme } from '../theme';

export const I = {
  HOUSE: '\u{e0f5}',
  COMPASS: '\u{e09b}',
  LIBRARY: '\u{e100}',
  USERS: '\u{e1a4}',
  CROWN: '\u{e1d6}',
  HEADPHONES: '\u{e0f1}',
  SETTINGS: '\u{e154}',
  VOLUME_2: '\u{e1ab}',
  CIRCLE_USER: '\u{e461}',
  USER: '\u{e19f}',
  SEARCH: '\u{e151}',
  HISTORY: '\u{e1f5}',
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
  ELLIPSIS_VERTICAL: '\u{e0b7}',
  THUMBS_DOWN: '\u{e189}',
  THUMBS_UP: '\u{e18a}',
  TRASH_2: '\u{e18e}',
  LIST_PLUS: '\u{e23f}',
  LIST_MINUS: '\u{e23e}',
  LIST_CHECKS: '\u{e1d0}',
  RADIO: '\u{e142}',
  DISC_3: '\u{e494}',
  CHECK: '\u{e06c}',
  EXPAND: '\u{e21a}',
  SHRINK: '\u{e220}',
  PICTURE_IN_PICTURE: '\u{e3af}',
  MAXIMIZE_2: '\u{e113}',
  UPLOAD: '\u{e19e}',
  LOG_OUT: '\u{e10e}',
  LINK: '\u{e102}',
  COPY: '\u{e09e}',
  DOWNLOAD: '\u{e0b2}',
  FOLDER_OPEN: '\u{e247}',
  PIN: '\u{e259}',
  PIN_OFF: '\u{e2b6}',
} as const;

/** A glyph by the name the core gives it (a menu row's), as `theme::icon` names it. */
export const glyphOf = (name: string | null | undefined): string | null => (name ? ((I as Record<string, string>)[name] ?? null) : null);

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
