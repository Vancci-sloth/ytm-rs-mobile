// A cover as the desktop draws one (`widgets::cover_px_shown`): the thumbnail that suits
// the size, asked of Google's image CDN at that size, its centred square shown (a video's
// 16:9 picture, or one letterboxed in 4:3), YouTube's 720p picture laid over it when the
// one listed is smaller than drawn; a glass square with a note until it has loaded.
// A picture is kept at the size it's drawn, and isn't drawn far from showing (`useFar`).
import { useEffect, useState } from 'react';
import { Image, PixelRatio, View, type StyleProp, type ViewStyle } from 'react-native';
import YtmCore from '../modules/ytm-core';
import type { Thumb } from '../core';
import { useTheme } from '../theme';
import { useFar } from './arrive';
import { I, Icon } from './icon';

type Picked = { url: string; uv: [number, number, number, number]; big: string | null };

/** A list of thumbnails as text, worked out once for each list. */
const keys = new WeakMap<Thumb[], string>();
function keyOf(thumbs: Thumb[]): string {
  let k = keys.get(thumbs);
  if (k === undefined) {
    k = JSON.stringify(thumbs);
    keys.set(thumbs, k);
  }
  return k;
}
/** What the core picked for each list at each size: asked once, however often and in
 * however many places the cover is drawn (asking takes the time of drawing the cover). */
const picks = new Map<string, Picked | null>();
function pick(key: string, px: number): Picked | null {
  const at = `${px}|${key}`;
  let p = picks.get(at);
  if (p === undefined) {
    const json = YtmCore.coverImage(key, px);
    p = json ? (JSON.parse(json) as Picked) : null;
    if (picks.size >= 4000) picks.clear();
    picks.set(at, p);
  }
  return p;
}

export function Cover({ thumbs, side, radius, style }: { thumbs: Thumb[]; side: number; radius: number; style?: StyleProp<ViewStyle> }) {
  const t = useTheme();
  const px = Math.round(side * PixelRatio.get());
  const picked = pick(keyOf(thumbs), px);
  const [loaded, setLoaded] = useState<string | null>(null);
  const [bigLoaded, setBigLoaded] = useState<string | null>(null);
  const far = useFar();
  // Fetched as soon as it's wanted: a card past a shelf's edge isn't drawn till it's
  // nearly there (`HScroll`), and has its picture by then.
  const url = picked?.url;
  useEffect(() => {
    if (url) Image.prefetch(url).catch(() => {});
  }, [url]);
  // Under the 720p picture once that's in, the one listed isn't seen.
  const covered = picked?.big != null && bigLoaded === picked.big;

  const crop = (uv: Picked['uv'], url: string, onLoad: () => void, shown: boolean) => {
    // The square of the picture shown: the image scaled so that square fills the side.
    const [x0, y0, x1, y1] = uv;
    const w = side / (x1 - x0);
    const h = side / (y1 - y0);
    return (
      <Image
        source={{ uri: url }}
        onLoad={onLoad}
        fadeDuration={0}
        resizeMethod="resize"
        style={{ position: 'absolute', width: w, height: h, left: -x0 * w, top: -y0 * h, opacity: shown ? 1 : 0 }}
      />
    );
  };

  return (
    <View style={[{ width: side, height: side, borderRadius: radius, overflow: 'hidden', backgroundColor: t.glassPanel(0.07) }, style]}>
      {!picked || loaded !== picked.url ? (
        <View style={{ position: 'absolute', inset: 0, alignItems: 'center', justifyContent: 'center' }}>
          {!picked ? <Icon glyph={I.MUSIC} size={side * 0.3} color={t.color.textFaint} /> : null}
        </View>
      ) : null}
      {picked && !far && !covered ? crop(picked.uv, picked.url, () => setLoaded(picked.url), loaded === picked.url) : null}
      {/* YouTube's 720p picture is always 16:9: its middle square. */}
      {picked?.big && !far ? crop([0.5 - 9 / 32, 0, 0.5 + 9 / 32, 1], picked.big, () => setBigLoaded(picked.big), bigLoaded === picked.big) : null}
    </View>
  );
}
