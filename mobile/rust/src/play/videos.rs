//! Music videos, animated covers and SponsorBlock, as the desktop window keeps them
//! (`ui::nowplaying::video_frame`, `cover_clip` and `paint_glow`, `ui::playback`'s
//! `skip_segments`). Now playing's surfaces (`crate::stage`) draw what's here: the video's
//! picture, the cover's clip, and the glow around them.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use egui::ColorImage;

use super::Play;
use crate::art::Art;
use crate::audio::AudioCmd;
use crate::backend::Req;
use crate::model::Track;
use crate::settings::{flag, get};
use crate::sponsorblock::Segment;

/// A picture, counted: a surface uploads it again only when the count moves.
pub(crate) type Picture = (u64, Arc<ColorImage>);

/// What the desktop window keeps for these (`video`, `video_frame`, `glow`, `cover_clip`,
/// `clip_art`, `segments`).
#[derive(Default)]
pub(crate) struct Videos {
    /// The music video on show and its decoder, none while its stream is on its way.
    video: Option<(String, Option<crate::video::Player>)>,
    /// Its latest picture.
    frame: Option<Picture>,
    /// Settings › Music videos › Ambient light: the latest picture's colours, at
    /// [`crate::video::GLOW_SIZE`], which the glow eases toward.
    glow: Option<Vec<[f32; 3]>>,
    /// A theme's background following the picture (`video_backdrop`), counted; and when
    /// it last did.
    live: Option<(u64, Art)>,
    live_at: f64,
    clip: Option<Clip>,
    /// The colours of the clip's first picture, for its song.
    clip_art: Option<(String, Art)>,
    /// SponsorBlock's segments for what plays, and when one was last skipped.
    segments: Option<(String, Vec<Segment>)>,
    skipped_at: f64,
    /// Counts the pictures.
    count: u64,
}

/// A song's animated cover (`nowplaying::CoverClip`): asked for, then playing once found.
struct Clip {
    id: String,
    /// The cover's size the clip plays at, which picks its rendition.
    px: u32,
    /// The clip's playlist, once found.
    url: Option<String>,
    player: Option<crate::video::Loop>,
    /// Its latest picture, and when the first came (`Play::now`).
    frame: Option<(Picture, f64)>,
    /// Another size the cover has kept since (s), to play at once it has settled.
    resized: Option<(u32, f64)>,
}

/// Settings › Music videos › Video quality: the tallest a video plays at.
pub(crate) fn quality() -> u32 {
    get("video_quality").and_then(|v| v.parse().ok()).filter(|h| crate::video::QUALITIES.contains(h)).unwrap_or(720)
}

/// The video's full screen fills the screen, cutting its edges, or fits it whole
/// (`video_fill`).
pub(crate) fn fill() -> bool {
    flag("video_fill", false)
}

/// Settings › Music videos › Ambient light.
pub(crate) fn ambient_light() -> bool {
    flag("ambient_light", true)
}

/// Settings › Music videos › Animated covers.
pub(crate) fn animated_covers() -> bool {
    flag("animated_covers", false)
}

/// Settings › Music videos › Skip non-music parts (SponsorBlock).
pub(crate) fn sponsorblock() -> bool {
    flag("sponsorblock", false)
}

impl Videos {
    fn count(&mut self) -> u64 {
        self.count += 1;
        self.count
    }
}

impl Play {
    /// The music video's latest picture, for Now playing's video surface. Keeps its
    /// decoder, the glow's colours and a theme's background in step with what's playing.
    pub(crate) fn video_frame(&self, now: f64) -> Option<Picture> {
        let Some(track) = self.player.lock().unwrap().shown_video().cloned() else {
            self.drop_video();
            return None;
        };
        let mut v = self.videos.lock().unwrap();
        if v.video.as_ref().is_none_or(|(id, _)| *id != track.id) {
            v.video = Some((track.id.clone(), None));
            v.frame = None;
            v.glow = None;
            self.backend.request(Req::VideoStream { video_id: track.id.clone(), max_height: quality() });
        }
        // On its way at another quality: the last picture stays up meanwhile.
        let player = v.video.as_ref()?.1.as_ref()?;
        if player.failed() {
            return None;
        }
        if let Some(frame) = player.take_due() {
            // The background following the picture, a few times a second.
            let look = crate::preset::active();
            if look.background.video_backdrop && now - v.live_at > 0.25 {
                v.live_at = now;
                if let Some(mut art) = crate::art::from_frame(&frame.image) {
                    // `from_frame` is about as soft as the art's usual six.
                    crate::art::soften(&mut art, look.background.video.blur_passes.map_or(0, |n| n.saturating_sub(6)));
                    let n = v.count();
                    v.live = Some((n, art));
                }
            }
            if ambient_light() {
                v.glow = Some(crate::video::glow_colors(&frame.image));
            }
            let n = v.count();
            v.frame = Some((n, Arc::new(frame.image)));
        }
        v.frame.clone()
    }

    /// Nothing shows the video any more (Now playing closed, the song on show): its
    /// decoder stops, and the background goes back to the cover. It picks up from the
    /// music's place when it shows again.
    pub(crate) fn drop_video(&self) {
        if self.videos.lock().unwrap().video.is_none() {
            return;
        }
        // Back to the cover on screen (`restore_art`), read before the videos are locked:
        // the cover's lock is never taken inside theirs.
        let current = self.player.lock().unwrap().current_id().map(str::to_owned);
        let clip = current.and_then(|id| self.clip_colours(&id));
        let art = clip.unwrap_or_else(|| self.cover.lock().unwrap().art.clone());
        let mut v = self.videos.lock().unwrap();
        if v.video.take().is_none() {
            return;
        }
        v.frame = None;
        v.glow = None;
        if crate::preset::active().background.video_backdrop {
            let n = v.count();
            v.live = Some((n, art));
        }
    }

    /// How tall the video playing is: the quality it plays at, which may be less than asked.
    pub(crate) fn video_height(&self) -> Option<u32> {
        let v = self.videos.lock().unwrap();
        v.video.as_ref().and_then(|(_, p)| p.as_ref()).map(crate::video::Player::height).filter(|&h| h > 0)
    }

    /// The glow's colours, while Ambient light is on and a video shows.
    pub(crate) fn glow(&self) -> Option<Vec<[f32; 3]>> {
        let v = self.videos.lock().unwrap();
        v.glow.clone().filter(|_| ambient_light() && v.video.is_some())
    }

    /// What a theme's background shows in place of the cover (`video_backdrop`): the
    /// video's picture, or the cover again once it's gone.
    pub(crate) fn live_art(&self) -> Option<(u64, Art)> {
        self.videos.lock().unwrap().live.clone()
    }

    /// Whether a theme's background follows the video now (`backdrop`'s `on_video`).
    pub(crate) fn on_video(&self) -> bool {
        let v = self.videos.lock().unwrap();
        crate::preset::active().background.video_backdrop && v.video.as_ref().is_some_and(|(_, p)| p.is_some())
    }

    /// Play videos at most `height` tall, the one on show too: it carries on from where
    /// the song is, at the new quality, once that has loaded (`set_video_quality`).
    pub(crate) fn set_video_quality(&self, height: u32) {
        if quality() == height {
            return;
        }
        crate::settings::put("video_quality", height.to_string());
        let mut v = self.videos.lock().unwrap();
        if let Some((id, player)) = &mut v.video {
            *player = None;
            self.backend.request(Req::VideoStream { video_id: id.clone(), max_height: height });
        }
    }

    /// The video's stream, as asked for: it starts decoding, or the picture goes.
    pub(super) fn on_video_stream(&self, video_id: String, max_height: u32, stream: Option<crate::innertube::VideoStream>) {
        let mut v = self.videos.lock().unwrap();
        // Not one asked for before the quality changed.
        let Some((id, player)) = &mut v.video else { return };
        if *id != video_id || max_height != quality() {
            return;
        }
        let none = stream.is_none();
        *player = stream.map(|s| crate::video::Player::start(s, self.backend.http(), self.audio.status.clone()));
        if none {
            // Not the picture from before a change of quality, frozen.
            v.frame = None;
            drop(v);
            super::toast(crate::tr!("status-video-unavailable").to_owned());
        }
    }

    /// The animated cover's latest picture for the song playing, at `px` (the cover's
    /// size), and how far it has faded in; none while it's off, looked for or missing.
    /// Keeps the clip in step with the song, and the colours with the clip.
    pub(crate) fn cover_clip(&self, px: u32, now: f64) -> Option<(Picture, f32)> {
        if !animated_covers() {
            self.drop_cover_clip();
            return None;
        }
        let (track, playing) = {
            let p = self.player.lock().unwrap();
            (p.current().cloned(), p.playing())
        };
        let track: Track = track?;
        let mut recolour = false;
        let out = {
            let mut v = self.videos.lock().unwrap();
            if v.clip.as_ref().is_none_or(|c| c.id != track.id) {
                v.clip = Some(Clip { id: track.id.clone(), px: px.max(1), url: None, player: None, frame: None, resized: None });
                self.backend.request(Req::Canvas(track.clone()));
            }
            let http = self.backend.http();
            let Videos { clip, clip_art, count, .. } = &mut *v;
            let c = clip.as_mut()?;
            // The cover's size changed: the clip again at the new size once it has stayed
            // there a moment (a resize passes through many), the last picture up meanwhile.
            let off = px.max(1) as f32 / c.px as f32;
            if c.url.is_some() && !(0.8..=1.25).contains(&off) {
                match c.resized {
                    Some((seen, since)) if seen.abs_diff(px) * 10 <= seen => {
                        if now - since > 0.5
                            && let Some(url) = c.url.clone()
                        {
                            c.px = px.max(1);
                            c.player = Some(crate::video::Loop::start(url, http, c.px));
                            c.resized = None;
                        }
                    }
                    _ => c.resized = Some((px, now)),
                }
            } else {
                c.resized = None;
            }
            let player = c.player.as_mut().filter(|p| !p.failed())?;
            // The clip is what's on screen, and a song's single and album covers can
            // differ: its first picture sets the colours (kept for the song).
            if let Some(f) = player.take_due(now, playing) {
                if c.frame.is_none() {
                    if clip_art.as_ref().is_none_or(|(id, _)| *id != c.id)
                        && let Some(mut art) = crate::art::from_cover_frame(&f.image)
                    {
                        crate::art::soften(&mut art, crate::preset::active().background.blur_passes.saturating_sub(6));
                        *clip_art = Some((c.id.clone(), art));
                    }
                    recolour = clip_art.as_ref().is_some_and(|(id, _)| *id == c.id);
                }
                *count += 1;
                let shown_at = c.frame.as_ref().map_or(now, |(_, at)| *at);
                c.frame = Some(((*count, Arc::new(f.image)), shown_at));
            }
            c.frame.as_ref().map(|(pic, at)| (pic.clone(), ((now - at) / crate::theme::secs(0.32)).clamp(0.0, 1.0) as f32))
        };
        if recolour {
            self.show_cover_colours();
        }
        out
    }

    /// The clip's address, as found: it plays once it's here.
    pub(super) fn on_canvas(&self, video_id: String, clip: Option<String>) {
        let mut v = self.videos.lock().unwrap();
        if let Some(c) = v.clip.as_mut().filter(|c| c.id == video_id) {
            c.player = clip.clone().map(|url| crate::video::Loop::start(url, self.backend.http(), c.px));
            c.url = clip;
        }
    }

    /// The animated cover stops (Now playing closed, the cover gone): the colours go back
    /// to the still cover's if they were its.
    pub(crate) fn drop_cover_clip(&self) {
        let was = {
            let mut v = self.videos.lock().unwrap();
            let Videos { clip, clip_art, .. } = &mut *v;
            clip.take().is_some_and(|c| c.frame.is_some() && clip_art.as_ref().is_some_and(|(id, _)| *id == c.id))
        };
        if was {
            self.show_cover_colours();
        }
    }

    /// The colours of the cover on screen (`cover_colours`): the animated cover's while
    /// it's up, else the still cover's. `None` for the still cover's.
    pub(super) fn clip_colours(&self, current: &str) -> Option<Art> {
        let v = self.videos.lock().unwrap();
        v.clip.as_ref().filter(|c| c.id == current && c.frame.is_some()).and(v.clip_art.as_ref()).filter(|(id, _)| id == current).map(|(_, art)| art.clone())
    }

    /// The accent and background crossfade to [`Self::clip_colours`], or the still cover's.
    fn show_cover_colours(&self) {
        let now = self.now();
        {
            let mut c = self.cover.lock().unwrap();
            c.revision += 1;
            c.changed = now;
        }
        self.with(|_| ());
    }

    /// Ask SponsorBlock about what plays, when that's switched on (`request_segments`).
    pub(crate) fn request_segments(&self) {
        if !sponsorblock() || self.videos.lock().unwrap().segments.is_some() {
            return;
        }
        // What plays: a song version's segments are its own.
        let Some(video_id) = self.player.lock().unwrap().playing_id().map(str::to_owned) else { return };
        self.backend.request(Req::Segments { video_id });
    }

    /// A song starts: the last one's segments go, and its own are asked for.
    pub(super) fn refresh_segments(&self) {
        self.videos.lock().unwrap().segments = None;
        self.request_segments();
    }

    pub(super) fn on_segments(&self, video_id: String, segments: Vec<Segment>) {
        if self.player.lock().unwrap().playing_id() == Some(video_id.as_str()) {
            log::info!("sponsorblock: {} segment(s) for {video_id}", segments.len());
            self.videos.lock().unwrap().segments = Some((video_id, segments));
        }
    }

    /// Jump over a SponsorBlock segment once playback is inside it; one that runs to the
    /// end finishes the song. A guest in a jam follows the host, who does the skipping.
    /// No A-B repeat on the phone: no loop to keep in.
    pub(super) fn skip_segments(&self) {
        if !sponsorblock() {
            return;
        }
        let now = self.now();
        let seg = {
            let p = self.player.lock().unwrap();
            if p.jam.guest() || p.resume_at.is_some() || p.buffering || !p.playing() {
                return;
            }
            let mut v = self.videos.lock().unwrap();
            let Some((id, segs)) = &v.segments else { return };
            // A seek takes a moment to show in the position: don't send it twice.
            if p.playing_id() != Some(id.as_str()) || now - v.skipped_at < 1.5 {
                return;
            }
            // The stream's own length: the song row's can be another cut's.
            let Some(duration) = self.audio.status.duration().map(|d| d.as_secs_f64()) else { return };
            let pos = self.audio.status.position().as_secs_f64();
            // Not one an A-B loop starts in: picked to be heard, and skipped it'd only go back there.
            let stretch = p.ab_stretch();
            let from = stretch.map(|(start, _)| start);
            let Some(seg) = segs.iter().find(|s| s.fits(duration) && !from.is_some_and(|a| a >= s.start && a < s.end) && pos >= s.start && pos < s.end - 0.3).copied() else { return };
            v.skipped_at = now;
            (seg, duration, stretch, pos)
        };
        let (seg, duration, stretch, pos) = seg;
        log::info!("sponsorblock: skipping {:.1}–{:.1} s", seg.start, seg.end);
        match stretch {
            // With A-B repeat, a skip to its end or past goes back to its start, as reaching
            // the end would; any other stays in the song, which doesn't finish while it loops.
            Some((start, end)) if pos >= end || seg.end >= end => self.with(|p| p.loop_back(start)),
            None if seg.end >= duration - 1.0 => self.with(|p| if p.repeats_one() { p.play_current() } else { p.next() }),
            _ => self.audio.send(AudioCmd::Seek(Duration::from_secs_f64(seg.end))),
        }
    }

    /// How long until the next stretch to skip comes, while what plays has one ahead: a tick
    /// at least, for one that stays (an A-B loop inside it).
    pub(super) fn next_segment(&self) -> Option<Duration> {
        let status = &self.audio.status;
        if !sponsorblock() || !status.playing.load(Ordering::Relaxed) {
            return None;
        }
        let (pos, duration) = (status.position_smooth().as_secs_f64(), status.duration()?.as_secs_f64());
        let v = self.videos.lock().unwrap();
        let (_, segs) = v.segments.as_ref()?;
        let next = segs.iter().filter(|s| s.fits(duration) && pos < s.end - 0.3).map(|s| s.start - pos).min_by(f64::total_cmp)?;
        Some(Duration::from_secs_f64((next / (status.speed() as f64).max(0.1)).max(super::TICK.as_secs_f64())))
    }
}
