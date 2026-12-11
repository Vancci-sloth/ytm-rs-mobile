// Onii-Sound's icons, from the fonts mobile/tools/onii_icons builds: each a drawing in the
// text's colour and a small red seal. `I` is the desktop's set, by the codepoints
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
  SLIDERS: '\u{ee00}',
  CLAPPERBOARD: '\u{ee01}',
  SHIELD: '\u{ee02}',
  PALETTE: '\u{ee03}',
  PAINTBRUSH: '\u{ee04}',
  IMAGE: '\u{ee05}',
  GAMEPAD: '\u{ee06}',
  KEYBOARD: '\u{ee07}',
  WRENCH: '\u{ee08}',
  INFO: '\u{ee09}',
  PENCIL: '\u{ee0a}',
  SLIDERS_HORIZONTAL: '\u{ee0b}',
  WIFI_OFF: '\u{ee0c}',
  SMARTPHONE: '\u{ee0d}',
  HEART_FILL: '\u{ee0e}',
  THUMBS_DOWN_FILL: '\u{ee0f}',
  THUMBS_UP_FILL: '\u{ee10}',
  ROTATE_CW: '\u{ee11}',
} as const;

/** The second set, by the codepoints of the Material Symbols it replaced: the icons of a
 * theme that asks for them (`app.icon_set`), drawn solid for what's on and as lines
 * otherwise, as YouTube Music draws its own. The two fonts hold these glyphs only. */
export const M = {
  HOME: '\u{e9b2}',
  SEARCH: '\u{ef7a}',
  BOOKMARK: '\u{e8e7}',
  BOOKMARK_BORDER: '\u{e8e7}',
  BOOKMARK_ADDED: '\u{e599}',
  GROUP: '\u{ea21}',
  CAST: '\u{e307}',
  CAST_CONNECTED: '\u{e308}',
  MORE_VERT: '\u{e5d4}',
  PLAY: '\u{e037}',
  PAUSE: '\u{e034}',
  NEXT: '\u{e044}',
  PREVIOUS: '\u{e045}',
  SHUFFLE: '\u{e043}',
  REPEAT: '\u{e040}',
  REPEAT_ONE: '\u{e041}',
  THUMB_UP: '\u{f577}',
  THUMB_DOWN: '\u{f578}',
  DOWN: '\u{e313}',
  UP: '\u{e316}',
  RIGHT: '\u{e5cc}',
  LEFT: '\u{e5cb}',
  BACK: '\u{e5c4}',
  FORWARD: '\u{e5c8}',
  CLOSE: '\u{e5cd}',
  HEADPHONES: '\u{f01f}',
  VIDEO: '\u{f06a}',
  PLAYLIST_ADD: '\u{e03b}',
  PLAYLIST_ADDED: '\u{e065}',
  PLAYLIST_REMOVE: '\u{eb80}',
  DOWNLOAD: '\u{f090}',
  DOWNLOAD_DONE: '\u{f091}',
  SHARE: '\u{e15e}',
  RADIO: '\u{e51e}',
  COMMENT: '\u{e0c9}',
  LYRICS: '\u{e244}',
  LIBRARY_ADD: '\u{e8e7}',
  LIBRARY_ADDED: '\u{e599}',
  DRAG: '\u{e25d}',
  PERSON: '\u{f0d3}',
  ACCOUNT: '\u{f20b}',
  ACCOUNT_BOX: '\u{e851}',
  HISTORY: '\u{e8b3}',
  NORTH_WEST: '\u{f1e2}',
  MIC: '\u{e31d}',
  SORT: '\u{e164}',
  CHECK: '\u{e668}',
  ADD: '\u{e145}',
  QUEUE_MUSIC: '\u{e03d}',
  PLAYLIST_PLAY: '\u{e05f}',
  PLAY_NEXT: '\u{e066}',
  ADD_TO_QUEUE: '\u{e16d}',
  FULLSCREEN: '\u{e5d0}',
  FULLSCREEN_EXIT: '\u{e5d1}',
  OPEN_FULL: '\u{f1ce}',
  PIP: '\u{e8aa}',
  EDIT: '\u{f097}',
  DELETE: '\u{e92e}',
  ALBUM: '\u{e019}',
  ARTIST: '\u{e01a}',
  CREDITS: '\u{f233}',
  PIN: '\u{f027}',
  PIN_OFF: '\u{e6f9}',
  SETTINGS: '\u{e8b8}',
  HELP: '\u{e8fd}',
  GRID: '\u{e9b0}',
  LIST: '\u{e241}',
  EXPAND: '\u{e5cf}',
  COLLAPSE: '\u{e5ce}',
  NOTIFICATIONS: '\u{e7f5}',
  MUSIC_NOTE: '\u{e405}',
  EQUALIZER: '\u{e1b8}',
  TRENDING: '\u{e8e5}',
  MOOD: '\u{ea22}',
  NEW_RELEASES: '\u{ef76}',
  PODCASTS: '\u{f048}',
  EXPLORE: '\u{e87a}',
  LIBRARY: '\u{e030}',
  CROWN: '\u{ecb3}',
  VOLUME: '\u{e050}',
  FAVORITE: '\u{e87e}',
  LOGOUT: '\u{e9ba}',
  LOGIN: '\u{ea77}',
  LINK: '\u{e250}',
  COPY: '\u{e14d}',
  UPLOAD: '\u{f09b}',
  FOLDER: '\u{e2c8}',
  INFO: '\u{e88e}',
  TUNE: '\u{e429}',
  PALETTE: '\u{e40a}',
  TIMER: '\u{e425}',
  REFRESH: '\u{e5d5}',
  CANCEL: '\u{e888}',
  ERROR: '\u{f8b6}',
  OPEN_IN_NEW: '\u{e89e}',
  SPEED: '\u{e9e4}',
  SLEEP: '\u{f159}',
  DEVICES: '\u{e326}',
  QR: '\u{ef6b}',
  MORE_HORIZ: '\u{e5d3}',
  MENU: '\u{e5d2}',
  FILTER: '\u{e152}',
  SYNC: '\u{e627}',
  LOCK: '\u{e899}',
  STAR: '\u{f09a}',
  VISIBILITY: '\u{e8f4}',
  BLOCK: '\u{f08c}',
  FLAG: '\u{f0c6}',
  PERSON_ADD: '\u{ea4d}',
  REMOVE: '\u{e15b}',
  DROP_DOWN: '\u{e5c5}',
  LANGUAGE: '\u{ea07}',
  IMAGE: '\u{e3f4}',
  SWAP: '\u{e8d5}',
  SPEAKER: '\u{e32d}',
  STOP: '\u{e047}',
} as const;

/** The first set's glyphs in the second, for a theme that draws that one. */
const SYMBOL_OF: Record<string, string> = {
  [I.HOUSE]: M.HOME,
  [I.COMPASS]: M.EXPLORE,
  [I.LIBRARY]: M.LIBRARY,
  [I.USERS]: M.GROUP,
  [I.CROWN]: M.CROWN,
  [I.HEADPHONES]: M.HEADPHONES,
  [I.SETTINGS]: M.SETTINGS,
  [I.VOLUME_2]: M.VOLUME,
  [I.CIRCLE_USER]: M.ACCOUNT,
  [I.USER]: M.PERSON,
  [I.SEARCH]: M.SEARCH,
  [I.HISTORY]: M.HISTORY,
  [I.X]: M.CLOSE,
  [I.CHEVRON_LEFT]: M.BACK,
  [I.CHEVRON_RIGHT]: M.RIGHT,
  [I.CHEVRON_UP]: M.UP,
  [I.CHEVRON_DOWN]: M.DOWN,
  [I.SHUFFLE]: M.SHUFFLE,
  [I.SKIP_BACK]: M.PREVIOUS,
  [I.SKIP_FORWARD]: M.NEXT,
  [I.REPEAT]: M.REPEAT,
  [I.REPEAT_1]: M.REPEAT_ONE,
  [I.PLAY]: M.PLAY,
  [I.PAUSE]: M.PAUSE,
  [I.LIST_MUSIC]: M.QUEUE_MUSIC,
  [I.MIC_VOCAL]: M.LYRICS,
  [I.HEART]: M.FAVORITE,
  [I.MUSIC]: M.MUSIC_NOTE,
  [I.ELLIPSIS_VERTICAL]: M.MORE_VERT,
  [I.THUMBS_DOWN]: M.THUMB_DOWN,
  [I.THUMBS_UP]: M.THUMB_UP,
  [I.TRASH_2]: M.DELETE,
  [I.LIST_PLUS]: M.PLAYLIST_ADD,
  [I.LIST_MINUS]: M.PLAYLIST_REMOVE,
  [I.LIST_CHECKS]: M.PLAYLIST_ADDED,
  [I.RADIO]: M.RADIO,
  [I.DISC_3]: M.ALBUM,
  [I.CHECK]: M.CHECK,
  [I.EXPAND]: M.FULLSCREEN,
  [I.SHRINK]: M.FULLSCREEN_EXIT,
  [I.PICTURE_IN_PICTURE]: M.PIP,
  [I.MAXIMIZE_2]: M.OPEN_FULL,
  [I.UPLOAD]: M.UPLOAD,
  [I.LOG_OUT]: M.LOGOUT,
  [I.LINK]: M.LINK,
  [I.COPY]: M.COPY,
  [I.DOWNLOAD]: M.DOWNLOAD,
  [I.FOLDER_OPEN]: M.FOLDER,
  [I.PIN]: M.PIN,
  [I.PIN_OFF]: M.PIN_OFF,
};
/** And back: the frame's and the player's icons in a theme that draws the first set. */
const LUCIDE_OF: Record<string, string> = Object.fromEntries(Object.entries(SYMBOL_OF).map(([lucide, symbol]) => [symbol, lucide]));
/** Drawn the same either way: asked for solid wherever they stand in for the first set's. */
const SOLID = new Set<string>([M.PLAY, M.PAUSE, M.NEXT, M.PREVIOUS]);

/** A glyph of the first set in the second, if it's there. */
export const symbolFor = (lucide: string | null | undefined): string | null => (lucide ? (SYMBOL_OF[lucide] ?? null) : null);

/** Whether the theme draws the second set. */
const useSymbols = () => useTheme().tokens.preset.app?.icon_set === 'material';

/** The font of `I`'s glyphs (assets/fonts/OniiIcons.ttf). */
export const ICONS = 'OniiIcons';

/** The seal's red, Onii-Sound's. */
const SEAL = '#f0412e';

/** An icon's seal: the font has it at U+F0000 plus the icon's place in the private use
 * area, a glyph that takes no room and is drawn over the one before it. */
function sealOf(glyph: string): string {
  const c = glyph.codePointAt(0) ?? 0;
  return c >= 0xe000 && c <= 0xf8ff ? String.fromCodePoint(0xf0000 + c - 0xe000) : '';
}

/** The seal's colour beside an icon in `color`: its red, fading with the icon; `other`
 * where the icon itself is drawn in a red, so it stays a second colour. */
function sealColor(color: string, other: string): string {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})?$/i.exec(color);
  if (!m) return SEAL;
  const [r, g, b] = [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)];
  const base = r > 180 && g < 110 && b < 110 ? other : SEAL;
  return m[4] && /^#[0-9a-f]{6}$/i.test(base) ? base + m[4] : base;
}

/** One glyph of an icon font in a square `size` across, with its seal. */
export function Glyph({ font, glyph, size, color, style }: { font: string; glyph: string; size: number; color: string; style?: StyleProp<TextStyle> }) {
  const t = useTheme();
  return (
    <Text allowFontScaling={false} style={[{ fontFamily: font, fontSize: size, lineHeight: size, width: size, height: size, includeFontPadding: false, textAlign: 'center', color }, style]}>
      {glyph}
      <Text style={{ color: sealColor(color, t.color.text) }}>{sealOf(glyph)}</Text>
    </Text>
  );
}

/** An icon of the second set `size` points across: `filled`, or its lines. A theme that
 * draws the first set gets that glyph where there is one. */
export function MIcon({ glyph, size, color, filled, style }: { glyph: string; size: number; color?: string; filled?: boolean; style?: StyleProp<TextStyle> }) {
  const t = useTheme();
  const lucide = useSymbols() ? undefined : LUCIDE_OF[glyph];
  const shown = lucide ?? glyph;
  const ink = color ?? t.color.text;
  return (
    <Text
      allowFontScaling={false}
      style={[
        {
          fontFamily: lucide ? t.tokens.font.icons || ICONS : filled ? 'OniiSymbols-Solid' : 'OniiSymbols-Line',
          fontSize: lucide ? size * 0.84 : size,
          lineHeight: size,
          width: size,
          height: size,
          includeFontPadding: false,
          textAlign: 'center',
          color: ink,
        },
        style,
      ]}
    >
      {shown}
      <Text style={{ color: sealColor(ink, t.color.text) }}>{sealOf(shown)}</Text>
    </Text>
  );
}

/** A glyph by the name the core gives it (a menu row's), as `theme::icon` names it. */
export const glyphOf = (name: string | null | undefined): string | null => (name ? ((I as Record<string, string>)[name] ?? null) : null);

/** A glyph `size` points tall, in the text colour unless told. */
export function Icon({ glyph, size, color, style }: { glyph: string; size: number; color?: string; style?: StyleProp<TextStyle> }) {
  const t = useTheme();
  // A theme of the second set draws it for the first's too.
  const symbol = t.tokens.preset.app?.icon_set === 'material' ? SYMBOL_OF[glyph] : undefined;
  if (symbol) return <MIcon glyph={symbol} size={size * 1.15} color={color} filled={SOLID.has(symbol)} style={style} />;
  const ink = color ?? t.color.text;
  return (
    <Text
      allowFontScaling={false}
      style={[
        { fontFamily: t.tokens.font.icons || ICONS, fontSize: size, lineHeight: size, includeFontPadding: false, textAlign: 'center', color: ink },
        style,
      ]}
    >
      {glyph}
      <Text style={{ color: sealColor(ink, t.color.text) }}>{sealOf(glyph)}</Text>
    </Text>
  );
}
