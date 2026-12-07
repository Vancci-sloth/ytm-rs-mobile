// A cover as the desktop draws one (`widgets::cover_px_shown`): the thumbnail that suits
// the size, asked of Google's image CDN at that size, its centred square shown (a video's
// 16:9 picture, or one letterboxed in 4:3), YouTube's 720p picture laid over it when the
// one listed is smaller than drawn; a glass square with a note until it has loaded.
import { useMemo, useState } from 'react';
import { Image, PixelRatio, View, type StyleProp, type ViewStyle } from 'react-native';
import YtmCore from '../modules/ytm-core';
import type { Thumb } from '../core';
import { useTheme } from '../theme';
import { I, Icon } from './icon';

type Picked = { url: string; uv: [number, number, number, number]; big: string | null };

export function Cover({ thumbs, side, radius, style }: { thumbs: Thumb[]; side: number; radius: number; style?: StyleProp<ViewStyle> }) {
  const t = useTheme();
  const px = Math.round(side * PixelRatio.get());
  const key = JSON.stringify(thumbs);
  const picked = useMemo<Picked | null>(() => {
    const json = YtmCore.coverImage(key, px);
    return json ? JSON.parse(json) : null;
  }, [key, px]);
  const [loaded, setLoaded] = useState<string | null>(null);
  const [bigLoaded, setBigLoaded] = useState<string | null>(null);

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
      {picked ? crop(picked.uv, picked.url, () => setLoaded(picked.url), loaded === picked.url) : null}
      {/* YouTube's 720p picture is always 16:9: its middle square. */}
      {picked?.big ? crop([0.5 - 9 / 32, 0, 0.5 + 9 / 32, 1], picked.big, () => setBigLoaded(picked.big), bigLoaded === picked.big) : null}
    </View>
  );
}
