// The music video in full screen (`nowplaying::video_fullscreen`), and in picture in
// picture (the desktop's mini player with a video, `mini::video_pip`). Full screen is the
// video alone on black, the phone on its side and the system's bars hidden; the song's
// title and the controls come up with a tap and go after a moment while it plays. A
// double tap leaves, as a double-click does on the desktop, and so does Back. Picture in
// picture is Android's: the app shrinks to the video in a corner.
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { AppState, BackHandler, Pressable, Text, View, useWindowDimensions } from 'react-native';
import { LinearGradient } from 'expo-linear-gradient';
import { go, player, shell, tr, useCurrent, useInsets, usePlayer, usePlayerOf, useShell, type PlayerState, type Track } from '../core';
import YtmCore, { Stage } from '../modules/ytm-core';
import { useTheme } from '../theme';
import { useLinePosition } from './Bar';
import { IconButton } from './controls';
import { I, Icon } from './icon';
import { VideoPlaceholder } from './VideoPlaceholder';
import { SeekLine } from './SeekLine';
import { fmtRunning } from './time';

type Shown = { full: boolean; pip: boolean };

let shown: Shown = { full: false, pip: false };
const subs = new Set<() => void>();
const set = (s: Partial<Shown>) => {
  const next = { ...shown, ...s };
  if (next.full === shown.full && next.pip === shown.pip) return;
  const was = shown;
  shown = next;
  // The system's bars and the phone's turn go with full screen. Not while in a corner:
  // the phone turning as it goes there stops it going, and Android puts the window back
  // as it was when it comes out.
  if (!next.pip && (was.pip || next.full !== was.full)) YtmCore.videoFullScreen(next.full, true);
  subs.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => {
    subs.delete(f);
  };
};

/** Full screen, and picture in picture: Now playing's own video surface gives way. */
export const useVideoOut = () => useSyncExternalStore(subscribe, () => shown);
export const setVideoFull = (on: boolean) => set({ full: on });

/** Picture in picture, where the phone has it. */
export function videoPip() {
  // The shape of a music video: 16:9.
  if (YtmCore.pictureInPicture(16, 9)) set({ pip: true });
}

const readPip = () => set({ pip: YtmCore.inPictureInPicture() });

/** How long the controls stay up while it plays and nothing's touched. */
const QUIET_MS = 2500;
/** Two taps this close are a double tap. */
const DOUBLE_MS = 300;

export function VideoFullLayer() {
  const out = useVideoOut();
  const state = usePlayer();
  const track = useCurrent();
  const video = state?.video;
  const win = useWindowDimensions();
  // The layer's own size: in a corner the window's size isn't told again.
  const [box, setBox] = useState<{ width: number; height: number } | null>(null);
  const { width, height } = box ?? win;

  // Android says nothing to the app as it goes into a corner or out: the window's size
  // changes, or the app stops and starts, and it's asked then.
  useEffect(() => {
    const app = AppState.addEventListener('change', readPip);
    return () => app.remove();
  }, []);
  // No video on show any more (the next song has none): full screen goes with it.
  useEffect(() => {
    if (!video?.shown && shown.full) set({ full: false });
  }, [video?.shown]);
  // Back leaves full screen.
  useEffect(() => {
    if (!out.full || out.pip) return;
    const sub = BackHandler.addEventListener('hardwareBackPress', () => {
      set({ full: false });
      return true;
    });
    return () => sub.remove();
  }, [out.full, out.pip]);

  if (!track || !video?.shown || !(out.full || out.pip)) return null;
  // The thumbnail, 16:9 and whole, until the first picture.
  const fit = Math.min(width / 16, height / 9);
  return (
    <View
      style={{ position: 'absolute', inset: 0, backgroundColor: '#000' }}
      onLayout={(e) => {
        setBox({ width: e.nativeEvent.layout.width, height: e.nativeEvent.layout.height });
        readPip();
      }}
    >
      <View pointerEvents="none" style={{ position: 'absolute', left: (width - fit * 16) / 2, top: (height - fit * 9) / 2, width: fit * 16, height: fit * 9, overflow: 'hidden' }}>
        <VideoPlaceholder key={track.id} track={track} w={fit * 16} h={fit * 9} />
      </View>
      <Stage kind="videoFull" pointerEvents="none" style={{ position: 'absolute', inset: 0 }} />
      {out.pip ? null : <Controls />}
    </View>
  );
}

function Controls() {
  const state = usePlayer();
  const track = useCurrent();
  const video = state?.video;
  const playing = !!state?.playing || !!state?.buffering;
  const [up, setUp] = useState(true);
  const [touched, setTouched] = useState(() => Date.now());
  const [quality, setQuality] = useState(false);
  const lastTap = useRef(0);
  const wake = () => {
    setUp(true);
    setTouched(Date.now());
  };

  // Up while paused, a menu's open, or for a moment after a touch.
  const busy = !playing || quality;
  useEffect(() => {
    if (!up || busy) return;
    const id = setTimeout(() => setUp(false), Math.max(0, touched + QUIET_MS - Date.now()));
    return () => clearTimeout(id);
  }, [up, busy, touched]);

  if (!track || !video) return null;
  const tapStage = () => {
    const now = Date.now();
    if (now - lastTap.current < DOUBLE_MS) {
      lastTap.current = 0;
      set({ full: false });
      return;
    }
    lastTap.current = now;
    setQuality(false);
    if (up) setUp(false);
    else wake();
  };
  return (
    <>
      <Pressable accessibilityLabel={tr(playing ? 'ui-pause' : 'ui-play')} onPress={tapStage} style={{ position: 'absolute', inset: 0 }} />
      {up ? <Overlay track={track} video={video} playing={playing} quality={quality} setQuality={setQuality} wake={wake} /> : null}
    </>
  );
}

/** What comes up over the video: the title, the seek line and the buttons. Where the song
 * is is asked for by this alone, so not while it's away. */
function Overlay({
  track,
  video,
  playing,
  quality,
  setQuality,
  wake,
}: {
  track: Track;
  video: NonNullable<PlayerState['video']>;
  playing: boolean;
  quality: boolean;
  setQuality(on: boolean): void;
  /** Something was touched: it stays up a while longer. */
  wake(): void;
}) {
  const t = useTheme();
  const { timeLeft } = useShell();
  const insets = useInsets();
  // Still while paused, but for a jam's guest: the host can move the song then, untold.
  const guest = usePlayerOf((p) => !!p?.jam?.guest);
  const { pos, total, follows, held, hold } = useLinePosition(playing || guest, true);
  const seek = (secs: number) => {
    hold(secs);
    player({ type: 'Seek', ms: Math.round(secs * 1000) });
    wake();
  };
  const side = { left: Math.max(insets.left, 12), right: Math.max(insets.right, 12) };
  const white = '#ffffff';
  // What it plays at (a video may not come as sharp as asked), else what's asked.
  const at = video.height || video.quality;
  return (
    <>
      <LinearGradient pointerEvents="none" colors={['rgba(0,0,0,0.6)', 'transparent']} style={{ position: 'absolute', left: 0, right: 0, top: 0, height: 120 }} />
      <LinearGradient pointerEvents="none" colors={['transparent', 'rgba(0,0,0,0.75)']} style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: 160 }} />
      <View pointerEvents="box-none" style={{ position: 'absolute', left: side.left + 16, right: side.right + 16, top: 22 }}>
        <Text numberOfLines={1} style={[t.font('bold', 20), { color: white }]}>
          {track.title}
        </Text>
        <Text numberOfLines={1} style={[t.font('regular', 15), { color: 'rgba(255,255,255,0.7)', marginTop: 6 }]}>
          {track.artists.map((a, i) => (
            <Text
              key={i}
              onPress={
                a.id
                  ? () => {
                      set({ full: false });
                      shell({ type: 'OpenNowPlaying', open: false });
                      go({ kind: 'Artist', id: a.id! });
                    }
                  : undefined
              }
            >
              {a.name}
              {i < track.artists.length - 1 ? ', ' : ''}
            </Text>
          ))}
        </Text>
      </View>
      {/* The seek line, 66 points over the bottom. */}
      <View style={{ position: 'absolute', left: side.left + 8, right: side.right + 8, bottom: 66, height: 0 }}>
        <SeekLine pos={pos} total={total} follows={follows} held={held != null} seekable onSeek={seek} onTake={wake} />
      </View>
      <View pointerEvents="box-none" style={{ position: 'absolute', left: side.left, right: side.right, bottom: 6, height: 50, flexDirection: 'row', alignItems: 'center', columnGap: 2 }}>
        <IconButton glyph={I.SKIP_BACK} size={20} color={white} label={tr('ui-previous')} onPress={() => (player({ type: 'Prev' }), wake())} />
        <IconButton
          glyph={playing ? I.PAUSE : I.PLAY}
          size={24}
          color={white}
          label={tr(playing ? 'ui-pause' : 'ui-play')}
          onPress={() => (player({ type: 'Toggle' }), wake())}
        />
        <IconButton glyph={I.SKIP_FORWARD} size={20} color={white} label={tr('ui-next')} onPress={() => (player({ type: 'Next' }), wake())} />
        {total > 0 ? (
          <Text onPress={() => (shell({ type: 'ToggleTimeLeft' }), wake())} style={[t.font('regular', 13.5), { color: white, marginLeft: 12, fontVariant: ['tabular-nums'] }]}>
            {fmtRunning(pos, total, timeLeft)}
          </Text>
        ) : null}
        <View style={{ flex: 1 }} />
        <QualityButton
          label={`${at}p`}
          open={quality}
          onPress={() => {
            setQuality(!quality);
            wake();
          }}
        />
        <View style={{ width: 6 }} />
        <IconButton
          glyph={I.MAXIMIZE_2}
          size={18}
          color={video.fill ? t.color.accent : white}
          label={tr(video.fill ? 'player-fit-video' : 'player-fill-video')}
          onPress={() => (player({ type: 'VideoFill', on: !video.fill }), wake())}
        />
        <IconButton glyph={I.PICTURE_IN_PICTURE} size={19} color={white} label={tr('player-pip')} onPress={videoPip} />
        <IconButton glyph={I.SHRINK} size={20} color={white} label={tr('player-exit-full-screen')} onPress={() => set({ full: false })} />
      </View>
      {quality ? <QualityMenu right={side.right + 112} picked={video.quality} onPick={() => setQuality(false)} /> : null}
    </>
  );
}

/** The video's quality (`quality_button`): what it plays at, a menu of the others above it. */
function QualityButton({ label, open, onPress }: { label: string; open: boolean; onPress(): void }) {
  const t = useTheme();
  return (
    <Pressable accessibilityRole="button" accessibilityLabel={tr('settings-video-quality')} accessibilityValue={{ text: label }} onPress={onPress} hitSlop={6}>
      {({ pressed }) => (
        <View style={{ height: 32, borderRadius: t.corner(16), paddingLeft: 10, paddingRight: 14, flexDirection: 'row', alignItems: 'center', columnGap: 6, backgroundColor: `rgba(255,255,255,${0.1 + (pressed || open ? 0.08 : 0)})` }}>
          <Icon glyph={I.SETTINGS} size={15} color="#ffffff" />
          <Text style={[t.font('semibold', 13), { color: '#ffffff' }]}>{label}</Text>
        </View>
      )}
    </Pressable>
  );
}

/** The video qualities to pick from (`quality_rows`). Settings › Music videos has the same. */
function QualityMenu({ right, picked, onPick }: { right: number; picked: number; onPick(): void }) {
  const t = useTheme();
  return (
    <View
      style={{
        position: 'absolute',
        right,
        bottom: 62,
        width: 170,
        padding: t.tokens.radius.menuInset ?? 6,
        borderRadius: t.tokens.radius.menu,
        backgroundColor: t.color.menuSolid,
        elevation: 12,
      }}
    >
      <View style={{ height: 26, justifyContent: 'center' }}>
        <Text style={[t.font('semibold', 11), { color: t.color.textFaint, marginLeft: 12, marginTop: 4 }]}>{tr('settings-video-quality').toUpperCase()}</Text>
      </View>
      {QUALITIES.map((q) => (
        <Pressable
          key={q}
          accessibilityRole="menuitem"
          accessibilityState={{ selected: q === picked }}
          onPress={() => {
            if (q !== picked) player({ type: 'VideoQuality', height: q });
            onPick();
          }}
          style={({ pressed }) => ({ height: 36, marginVertical: 1, borderRadius: t.tokens.radius.menuRow, backgroundColor: pressed ? t.glass(0.12) : 'transparent', flexDirection: 'row', alignItems: 'center' })}
        >
          <Text style={[t.font(q === picked ? 'semibold' : 'regular', 14), { color: t.color.text, marginLeft: 12, flex: 1 }]}>{`${q}p`}</Text>
          {q === picked ? <Icon glyph={I.CHECK} size={15} color={t.color.text} style={{ width: 32 }} /> : null}
        </Pressable>
      ))}
    </View>
  );
}

/** `video::QUALITIES`. */
const QUALITIES = [1080, 720, 480, 360];
