// The desktop's colour arithmetic (src/theme.rs, and egui's Color32 under it), for what
// widgets work out as they draw: a fill's alpha on hover, a row's tint, text on a fill.
// Colours are egui's: premultiplied RGBA, 0-255 each, so the sums come out the same.
// Tokens arrive as CSS hex (unmultiplied) and go back out the same way.

/** egui's `Color32`: premultiplied r, g, b, a, each 0-255. */
export type Color = readonly [number, number, number, number];

const u8 = (v: number) => Math.min(255, Math.max(0, Math.trunc(v)));

/** egui's `mul_frac_round`: `val × frac / 255`, rounded, in its fixed point. */
const mulFracRound = (val: number, frac: number) => {
  const p = val * frac + 128;
  return (p + (p >> 8)) >> 8;
};

/** `#rrggbb` or `#rrggbbaa` (unmultiplied) as a Color (`Color32::from_rgba_unmultiplied`). */
export function parse(hex: string): Color {
  const v = hex.replace('#', '');
  const r = parseInt(v.slice(0, 2), 16);
  const g = parseInt(v.slice(2, 4), 16);
  const b = parseInt(v.slice(4, 6), 16);
  const a = v.length >= 8 ? parseInt(v.slice(6, 8), 16) : 255;
  if (a === 255) return [r, g, b, 255];
  if (a === 0) return [0, 0, 0, 0];
  return [mulFracRound(r, a), mulFracRound(g, a), mulFracRound(b, a), a];
}

const two = (v: number) => v.toString(16).padStart(2, '0');

/** A Color as CSS hex, unmultiplied (`Color32::to_srgba_unmultiplied`). */
export function css(c: Color): string {
  const [r, g, b, a] = c;
  if (a === 255) return `#${two(r)}${two(g)}${two(b)}`;
  if (a === 0) return '#00000000';
  const f = 255 / a;
  const un = (v: number) => u8(f * v + 0.5);
  return `#${two(un(r))}${two(un(g))}${two(un(b))}${two(a)}`;
}

/** `Color32::from_white_alpha`. */
export const whiteAlpha = (a: number): Color => [a, a, a, a];
/** `Color32::from_black_alpha`. */
export const blackAlpha = (a: number): Color => [0, 0, 0, a];

/** `Color32::gamma_multiply`. */
export function gammaMultiply(c: Color, factor: number): Color {
  const m = (v: number) => u8(v * factor + 0.5);
  return [m(c[0]), m(c[1]), m(c[2]), m(c[3])];
}

/** Scale a colour's opacity by `a` (`theme::with_alpha`). */
export const withAlpha = (c: Color, a: number) => gammaMultiply(c, Math.min(1, Math.max(0, a)));

/** Interpolate in premultiplied space (`theme::lerp_color`). */
export function lerpColor(a: Color, b: Color, t: number): Color {
  t = Math.min(1, Math.max(0, t));
  const l = (x: number, y: number) => u8(Math.round(x + (y - x) * t));
  return [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3])];
}

/** `fg` drawn over an opaque `bg` (`theme::over`). */
export function over(fg: Color, bg: Color): Color {
  const k = 1 - fg[3] / 255;
  const c = (f: number, b: number) => u8(Math.min(255, Math.round(f + b * k)));
  return [c(fg[0], bg[0]), c(fg[1], bg[1]), c(fg[2], bg[2]), 255];
}

/** `theme::luma`. */
export const luma = (c: Color) => 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];

/** WCAG relative luminance (`theme::luminance`). */
function luminance(c: Color) {
  const lin = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
}

/** WCAG contrast between two opaque colours (`theme::contrast`). */
function contrast(a: Color, b: Color) {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const DARK: Color = [15, 15, 15, 255];
const WHITE: Color = [255, 255, 255, 255];
const BLACK: Color = [0, 0, 0, 255];

/** Text and icons on a fill of this colour: dark or white, whichever reads better (`theme::on_fill`). */
export const onFill = (fill: Color): Color => (contrast(DARK, fill) > contrast(WHITE, fill) ? DARK : WHITE);

/** `c`, with only as much black mixed in as it takes to reach this contrast on a light `bg` (`theme::deepen`). */
export function deepen(c: Color, bg: Color, ratio: number): Color {
  if (contrast(c, bg) >= ratio) return c;
  let [lo, hi] = [0, 1];
  for (let i = 0; i < 8; i++) {
    const mid = (lo + hi) / 2;
    if (contrast(lerpColor(c, BLACK, mid), bg) >= ratio) hi = mid;
    else lo = mid;
  }
  return lerpColor(c, BLACK, hi);
}

/** White (dark pages) or black (light) at `a` opacity, as `theme::glass_at` truncates it. */
export function inkAt(light: boolean, a: number): Color {
  const v = u8(Math.min(a, 1) * 255);
  return light ? blackAlpha(v) : whiteAlpha(v);
}
