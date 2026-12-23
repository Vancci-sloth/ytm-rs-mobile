// The app's look: the core resolves the theme and Settings › Appearance with the
// desktop's own theme.rs (mobile/rust/src/look.rs), and this hands it to the screens.
// What the desktop computes as it draws (glass at an alpha, a corner scaled to the
// theme, a transition's length) is computed here the same way, from those tokens.
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { AppState, useColorScheme, type TextStyle } from 'react-native';
import YtmCore from '../modules/ytm-core';
import { onPlayerEvent, share } from '../core';
import { blackAlpha, css, inkAt, parse, whiteAlpha, type Color } from './color';

export * from './color';

/** One mode's colours, as CSS hex (`theme.rs` with `set_light`). */
export type ModeColors = {
  bg: string;
  /** The theme's flat page colour (`Preset::solid`). */
  page: string;
  /** What the pages are where they're one colour with nothing drawn on it. */
  plain?: string | null;
  text: string;
  textDim: string;
  textFaint: string;
  onText: string;
  surface: string;
  menu: string;
  menuSolid: string;
  /** The accent, deepened to read on light pages. */
  accent: string;
  onAccent: string;
  ink: string;
  selection: string;
  popupShadow: number;
};

type Face = { key: string; faces: [string, string, string, string, string, string]; lineHeight: number };

/** What the core sends (`look::tokens`). */
export type LookTokens = {
  id: string;
  mode: '' | 'system' | 'light' | 'dark';
  choices: { mode: string; theme: string; accent: string; font: string; animSpeed: number | null; accentControls?: boolean; seekKnob?: boolean };
  dark: ModeColors;
  light: ModeColors;
  glass: number;
  radius: {
    widget: number;
    card: number;
    thumb: number;
    panel: number;
    menu: number;
    menuInset: number;
    menuItem: number;
    menuRow: number;
    input: number | null;
  };
  hover: number;
  font: { ui: Face; lyrics: Face; allBold: boolean; icons: string };
  motion: { speed: number; fade: number; animSpeed: number; off: boolean };
  /** The theme, every field filled in (src/preset.rs), for what draws from it directly. */
  preset: any;
};

/** `preset::Weight`, by its weight slot (`theme::family`). */
export type Weight = 'regular' | 'semibold' | 'bold' | 'medium' | 'light' | 'extrabold';
const SLOT: Record<Weight, number> = { regular: 0, semibold: 1, bold: 2, medium: 3, light: 4, extrabold: 5 };

export type Theme = {
  tokens: LookTokens;
  light: boolean;
  color: ModeColors;
  /** White (black on light pages) at `a` for controls; a theme makes these stronger, never weaker (`theme::glass`). */
  glass(a: number): string;
  /** The same for what only decorates, following the theme all the way down (`theme::glass_panel`). */
  glassPanel(a: number): string;
  /** A panel over the background: black at `a`, white on light pages (`theme::panel`). */
  panel(a: number): string;
  /** Black at `a` (`theme::shade`). */
  shade(a: number): string;
  /** A corner that is `px` in the default theme, scaled to this theme's menus (`theme::corner`). */
  corner(px: number): number;
  /** The interface face at a weight: `fontFamily` and `lineHeight` for `size` (`theme::weighted`). */
  font(weight: Weight, size: number): TextStyle;
  /** The same in the lyrics' face (`theme::lyric_font`). */
  lyricFont(weight: Weight, size: number): TextStyle;
  /** A UI transition's length in ms, written as `secs` (`theme::anim`: speed and the theme's fades). */
  dur(secs: number): number;
  /** One whose length the theme sets (`theme::anim_bool_timed`). */
  durTimed(secs: number): number;
  /** One timed by hand (`theme::secs`: a toast, a menu's items). */
  durHand(secs: number): number;
  /** Change Settings › Appearance; the look follows. */
  choose(changes: Partial<LookTokens['choices']>): void;
};

const toCss = (c: Color) => css(c);
const SYSTEM_WEIGHT: Record<Weight, TextStyle['fontWeight']> = { light: '300', regular: '400', medium: '500', semibold: '600', bold: '700', extrabold: '800' };

/** `face` at `weight`, as egui lays it out: the slot's file, its line height. */
function faceStyle(face: Face, weight: Weight, size: number, allBold: boolean, ui: boolean): TextStyle {
  // A theme drawing all its text bold (`app.all_bold`) does so for the interface only.
  const w = ui && allBold && weight !== 'extrabold' ? 'bold' : weight;
  // The phone's own font (a theme that asks for "system"): Android's, at the weight.
  if (face.key === 'system') return { fontSize: size, lineHeight: Math.round(size * face.lineHeight), fontWeight: SYSTEM_WEIGHT[w], includeFontPadding: false };
  return {
    fontFamily: face.faces[SLOT[w]],
    fontSize: size,
    lineHeight: Math.round(size * face.lineHeight),
    // Each face is its own family: a weight on top would have Android fake one.
    fontWeight: 'normal',
    includeFontPadding: false,
  };
}

function makeTheme(tokens: LookTokens, light: boolean, choose: Theme['choose']): Theme {
  const mode = light ? tokens.light : tokens.dark;
  // A theme with flat pages: what's drawn over them (a bar filling in, a picture's wash) is
  // the pages' own colour, not the app's.
  const color = tokens.preset.app?.page_bg === 'solid' && mode.page ? { ...mode, bg: mode.page } : mode;
  const glass = tokens.glass;
  const menuRadius = tokens.radius.menu;
  const { speed, fade, animSpeed } = tokens.motion;
  const { allBold } = tokens.font;
  return {
    tokens,
    light,
    color,
    glass: (a) => toCss(inkAt(light, a * Math.max(glass, 1))),
    glassPanel: (a) => toCss(inkAt(light, a * glass)),
    panel: (a) => toCss(light ? whiteAlpha(Math.trunc(Math.min(1, Math.max(0, a)) * 255)) : blackAlpha(Math.min(255, Math.max(0, Math.trunc(a * 255))))),
    shade: (a) => toCss(blackAlpha(Math.min(255, Math.max(0, Math.trunc(a * 255))))),
    corner: (px) => Math.min(32, Math.max(0, Math.round((px * menuRadius) / 14))),
    font: (weight, size) => faceStyle(tokens.font.ui, weight, size, allBold, true),
    lyricFont: (weight, size) => faceStyle(tokens.font.lyrics, weight, size, allBold, false),
    dur: (secs) => secs * speed * fade * 1000,
    durTimed: (secs) => secs * speed * 1000,
    durHand: (secs) => (secs / animSpeed) * 1000,
    choose,
  };
}

const ThemeContext = createContext<Theme | null>(null);

/** The look for what's inside. */
export function useTheme(): Theme {
  const t = useContext(ThemeContext);
  if (!t) throw new Error('useTheme outside ThemeProvider');
  return t;
}

/** A colour of the theme's, as a Color, for the arithmetic in ./color. */
export const colorOf = parse;

const readLook = (): LookTokens => JSON.parse(YtmCore.look());

/**
 * The look, for the whole app. The core must be started. It's worked out again when the
 * playing song's cover colour changes (a theme whose accent is the cover's), when the
 * phone's accent may have (back from the background), and when the listener changes it.
 */
export function ThemeProvider({ children }: { children: ReactNode }) {
  const [tokens, setTokens] = useState(readLook);
  const scheme = useColorScheme();
  // The same look again changes nothing: no one draws anew for it.
  const refresh = useCallback(() => setTokens((was) => share(was, readLook())), []);

  useEffect(() => {
    let cover: string | undefined;
    const off = onPlayerEvent((p) => {
      // Settings changed the look.
      if (p.type === 'Look') refresh();
      if (p.type === 'State' && p.cover?.accent !== cover) {
        cover = p.cover?.accent;
        refresh();
      }
    });
    const app = AppState.addEventListener('change', (s) => {
      if (s === 'active') {
        YtmCore.readSystemAccent();
        refresh();
      }
    });
    return () => {
      off();
      app.remove();
    };
  }, [refresh]);

  const choose = useCallback(
    (changes: Partial<LookTokens['choices']>) => {
      YtmCore.setLook(JSON.stringify(changes));
      refresh();
    },
    [refresh],
  );

  // Mode: System follows the phone's.
  const light = tokens.mode === 'light' || ((tokens.mode === 'system' || tokens.mode === '') && scheme === 'light');
  const theme = useMemo(() => makeTheme(tokens, light, choose), [tokens, light, choose]);
  return <ThemeContext.Provider value={theme}>{children}</ThemeContext.Provider>;
}

/** What's inside draws dark whatever the pages are: Now playing, over the album art.
 * `on` false leaves it as it is, without drawing what's inside anew. */
export function ForceDark({ children, on = true }: { children: ReactNode; on?: boolean }) {
  const t = useTheme();
  const dark = useMemo(() => (on && t.light ? makeTheme(t.tokens, false, t.choose) : t), [t, on]);
  return <ThemeContext.Provider value={dark}>{children}</ThemeContext.Provider>;
}
