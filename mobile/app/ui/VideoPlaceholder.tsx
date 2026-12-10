// A music video's own thumbnail while it's on its way (`nowplaying::video_placeholder`),
// for Now playing's video and its full screen.
import { useState } from 'react';
import { Image } from 'react-native';
import type { Track } from '../core';

/** While a video is on its way, or can't be shown: its own thumbnail in its place, the
 * whole 16:9 of it, sharp once YouTube's biggest one has loaded (`video_placeholder`). */
export function VideoPlaceholder({ track, w, h }: { track: Track; w: number; h: number }) {
  const [big, setBig] = useState(false);
  const best = track.thumbs.reduce<Track['thumbs'][number] | null>((a, b) => (!a || b.width > a.width ? b : a), null);
  if (!best) return null;
  const ratio = best.width / Math.max(best.height, 1);
  // 16:9 inside a 4:3 frame, as the smaller ones are: the middle three quarters.
  const boxed = ratio >= 1.2 && ratio < 1.6;
  const id = best.url.split('i.ytimg.com/vi/')[1]?.split('/')[0];
  const max = id ? `https://i.ytimg.com/vi/${id}/maxresdefault.jpg` : null;
  return (
    <>
      <Image source={{ uri: best.url }} fadeDuration={0} style={{ position: 'absolute', left: 0, width: w, top: boxed ? -h / 6 : 0, height: boxed ? (h * 4) / 3 : h }} />
      {max ? <Image source={{ uri: max }} fadeDuration={0} onLoad={() => setBig(true)} style={{ position: 'absolute', inset: 0, opacity: big ? 1 : 0 }} /> : null}
    </>
  );
}
