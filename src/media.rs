//! OS media integration (Windows SMTC / MPRIS / macOS Now Playing) via souvlaki,
//! plus the previous / play-pause / next buttons on the Windows taskbar thumbnail.

#[cfg(windows)]
mod thumbbar;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use souvlaki::{LoopStatus, MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};

use crate::player::media::{MediaSync, SEEK_STEP, Shown};
use crate::ui::Repeat;

/// How long the volume has to stay put before it's reported, so a slider drag, here or
/// in the OS's own, sends only where it ends: otherwise the OS's slider would jump back
/// to a value from mid-drag.
const VOLUME_SETTLE: Duration = Duration::from_millis(500);

/// Linux and the BSDs, where souvlaki goes through MPRIS.
const MPRIS: bool = cfg!(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))));

/// Play and pause from the OS's media controls go straight to the player, the way psst,
/// spotify-player and festival handle souvlaki's events, rather than waiting for a frame
/// of the window: one that's covered or in the tray can be held back for up to a second
/// (Xwayland under GNOME, #144). Only while the plain player is what they'd reach anyway.
#[derive(Clone)]
pub struct Direct {
    audio: crate::audio::AudioHandle,
    open: Arc<AtomicBool>,
}

impl Direct {
    pub fn new(audio: crate::audio::AudioHandle) -> Self {
        Self { audio, open: Arc::new(AtomicBool::new(false)) }
    }

    /// Whether play and pause are only the player's now: something is queued and loaded,
    /// and this isn't a guest's end of a jam (whose host plays). Kept up by the UI.
    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    /// Handles `ev` if it's play or pause and those are the player's: whether it did.
    fn handle(&self, ev: &MediaControlEvent) -> bool {
        use crate::audio::AudioCmd;
        if !self.open.load(Ordering::Relaxed) {
            return false;
        }
        let cmd = match ev {
            MediaControlEvent::Pause | MediaControlEvent::Stop => AudioCmd::Pause,
            MediaControlEvent::Play => AudioCmd::Resume,
            MediaControlEvent::Toggle if self.audio.status.playing.load(Ordering::Relaxed) => AudioCmd::Pause,
            MediaControlEvent::Toggle => AudioCmd::Resume,
            _ => return false,
        };
        log::debug!("media controls: {ev:?} straight to the player");
        self.audio.send(cmd);
        true
    }
}

pub struct Media {
    /// None while Settings › Window › Media controls is off, or where the OS has none.
    controls: Option<MediaControls>,
    hwnd: Option<*mut std::ffi::c_void>,
    tx: Sender<MediaControlEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
    direct: Direct,
    /// The song shown, and the position and play state the OS was last told.
    sync: MediaSync,
    /// The play state last shown on the taskbar buttons.
    playing: Option<bool>,
    /// The app's volume, and since when (only MPRIS shows it).
    volume: Option<(f32, Instant)>,
    /// The volume last reported.
    reported: Option<f32>,
    /// Shuffle and repeat as the OS was last told them (only MPRIS shows them).
    shuffle: Option<bool>,
    repeat: Option<LoopStatus>,
    #[cfg(windows)]
    thumbbar: Option<Box<std::cell::RefCell<Option<thumbbar::ThumbBar>>>>,
}

impl Media {
    /// The taskbar buttons go in at once; the OS's media controls wait for `set_enabled`.
    pub fn new(
        hwnd: Option<*mut std::ffi::c_void>,
        tx: Sender<MediaControlEvent>,
        direct: Direct,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        #[cfg(windows)]
        let thumbbar = hwnd.and_then(|h| thumbbar::ThumbBar::install(h, tx.clone(), wake.clone()));
        Self {
            controls: None,
            hwnd,
            tx,
            wake,
            direct,
            sync: MediaSync::new(),
            playing: None,
            volume: None,
            reported: None,
            shuffle: None,
            repeat: None,
            #[cfg(windows)]
            thumbbar,
        }
    }

    /// Settings › Window › Media controls. Off takes the app out of the OS's media controls
    /// (on Windows the overlay beside the volume, which media keys bring up), and the
    /// keyboard's play and pause keys stop reaching it. On puts it back with what's playing.
    pub fn set_enabled(&mut self, on: bool) {
        if on == self.controls.is_some() {
            return;
        }
        if let Some(mut controls) = self.controls.take() {
            // Dropped, they'd stay in the OS's controls (Windows) with the last song showing.
            let _ = controls.set_playback(MediaPlayback::Stopped);
            if let Err(e) = controls.detach() {
                log::warn!("media controls detach failed: {e:?}");
            }
            return;
        }
        self.controls = self.attach();
        // Everything goes out again on the next sync.
        self.sync.forget_sent();
        self.reported = None;
        self.shuffle = None;
        self.repeat = None;
        self.show();
    }

    fn attach(&self) -> Option<MediaControls> {
        let config = PlatformConfig { display_name: "Onii-Sound", dbus_name: "ytm_rs", desktop_entry: Some("ytm-rs"), hwnd: self.hwnd };
        let mut controls = MediaControls::new(config).map_err(|e| log::warn!("media controls unavailable: {e:?}")).ok()?;
        let (tx, wake, direct) = (self.tx.clone(), self.wake.clone(), self.direct.clone());
        controls
            .attach(move |ev| {
                // Either way the window catches up, to show the new state.
                if !direct.handle(&ev) {
                    let _ = tx.send(ev);
                }
                wake();
            })
            .map_err(|e| log::warn!("media controls attach failed: {e:?}"))
            .ok()?;
        Some(controls)
    }

    /// See `Direct::set_open`.
    pub fn set_direct(&self, open: bool) {
        self.direct.set_open(open);
    }

    pub fn set_track(&mut self, title: &str, artist: &str, album: Option<&str>, cover: Option<&str>, secs: Option<u32>) {
        self.sync.set_track(Shown::new(title, artist, album, cover, secs));
        self.show();
    }

    /// See `MediaSync::set_cover`.
    pub fn set_cover(&mut self, file: &str) {
        if self.sync.set_cover(file) {
            self.show();
        }
    }

    /// See `MediaSync::sync_length`.
    pub fn sync_length(&mut self, len: Option<Duration>) {
        if self.sync.sync_length(len) {
            self.show();
        }
    }

    /// The song goes out. Windows puts back the position it had before and macOS drops
    /// it, so the position goes again too (`MediaSync` sees to that).
    fn show(&mut self) {
        if let Some(t) = self.sync.track()
            && let Some(controls) = &mut self.controls
        {
            let _ = controls.set_metadata(MediaMetadata {
                title: Some(&t.title),
                artist: Some(&t.artist),
                album: t.album.as_deref(),
                cover_url: t.cover.as_deref(),
                duration: t.len,
            });
        }
    }

    /// A song starts playing at `at`.
    pub fn start(&mut self, at: Duration) {
        self.send(true, at, Instant::now());
    }

    /// Called every frame with the player's state (see `MediaSync::due`), so it reaches
    /// the OS and the taskbar too.
    pub fn sync(&mut self, playing: bool, loading: bool, pos: Duration) {
        let now = Instant::now();
        if let Some((pos, jumped)) = self.sync.due(playing, loading, pos, now, MPRIS) {
            self.send(playing, pos, now);
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if jumped && let Some(controls) = &mut self.controls {
                let _ = controls.seeked(pos);
            }
            #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android")))))]
            let _ = jumped;
        }
    }

    fn send(&mut self, playing: bool, pos: Duration, now: Instant) {
        self.sync.sent(playing, pos, now);
        let progress = Some(MediaPosition(pos));
        if let Some(controls) = &mut self.controls {
            let _ = controls.set_playback(if playing { MediaPlayback::Playing { progress } } else { MediaPlayback::Paused { progress } });
        }
        if self.playing == Some(playing) {
            return;
        }
        self.playing = Some(playing);
        #[cfg(windows)]
        if let Some(bar) = self.thumbbar.as_ref().and_then(|c| c.try_borrow_mut().ok()).as_mut().and_then(|b| b.as_mut()) {
            bar.set_playing(playing);
        }
    }

    /// The app's volume (the slider's 0–1), where the OS shows it: only MPRIS does. Gives
    /// how soon to call again while a change settles.
    pub fn sync_volume(&mut self, volume: f32) -> Option<Duration> {
        if !MPRIS {
            return None;
        }
        let now = Instant::now();
        let since = match self.volume {
            Some((v, at)) if v == volume => at,
            _ => self.volume.insert((volume, now)).1,
        };
        let wait = volume_wait(self.reported, volume, since, now)?;
        if !wait.is_zero() {
            return Some(wait);
        }
        self.reported = Some(volume);
        #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
        if let Some(controls) = &mut self.controls {
            let _ = controls.set_volume(volume as f64);
        }
        None
    }

    /// The app's shuffle and repeat, where the OS shows them: only MPRIS does. Each goes
    /// out when it changes.
    pub fn sync_modes(&mut self, shuffle: bool, repeat: Repeat) {
        if !MPRIS {
            return;
        }
        let repeat = loop_status(repeat);
        if self.shuffle.replace(shuffle) != Some(shuffle) {
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_shuffle(shuffle);
            }
        }
        if self.repeat.replace(repeat) != Some(repeat) {
            #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
            if let Some(controls) = &mut self.controls {
                let _ = controls.set_loop_status(repeat);
            }
        }
    }

    /// The OS asked for shuffle: it goes out again on the next sync, changed or not, so a
    /// widget that showed it before the app said no (a jam guest) goes back to what the
    /// app has.
    pub fn resend_shuffle(&mut self) {
        self.shuffle = None;
    }

    /// As `resend_shuffle`, for repeat.
    pub fn resend_repeat(&mut self) {
        self.repeat = None;
    }
}

/// The app's repeat as MPRIS has it: Repeat all repeats the queue, MPRIS's "playlist".
pub fn loop_status(repeat: Repeat) -> LoopStatus {
    match repeat {
        Repeat::Off => LoopStatus::None,
        Repeat::One => LoopStatus::Track,
        Repeat::All => LoopStatus::Playlist,
    }
}

/// The app's repeat for one the OS asked for.
pub fn repeat_from_os(status: LoopStatus) -> Repeat {
    match status {
        LoopStatus::None => Repeat::Off,
        LoopStatus::Track => Repeat::One,
        LoopStatus::Playlist => Repeat::All,
    }
}

/// How long until `volume`, unchanged `since`, is to be reported (zero: now). `None` if
/// the OS has it already.
fn volume_wait(reported: Option<f32>, volume: f32, since: Instant, now: Instant) -> Option<Duration> {
    (reported != Some(volume)).then(|| VOLUME_SETTLE.saturating_sub(now.saturating_duration_since(since)))
}

/// Where a seek from the OS lands: at a position, or by an amount from `pos`, kept
/// within the song's `len`. `None` for other events.
pub fn seek_target(ev: &MediaControlEvent, pos: Duration, len: Duration) -> Option<Duration> {
    let by = |dir, step| match dir {
        SeekDirection::Forward => pos.saturating_add(step),
        SeekDirection::Backward => pos.saturating_sub(step),
    };
    let to = match *ev {
        MediaControlEvent::SetPosition(MediaPosition(at)) => at,
        MediaControlEvent::Seek(dir) => by(dir, SEEK_STEP),
        MediaControlEvent::SeekBy(dir, step) => by(dir, step),
        _ => return None,
    };
    Some(to.min(len))
}

/// The slider's volume for one the OS asked for, which can be anything.
pub fn volume_from_os(v: f64) -> Option<f32> {
    v.is_finite().then(|| v.clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn seeks_land_within_the_song() {
        let to = |ev, pos| seek_target(&ev, s(pos), s(200));
        assert_eq!(to(MediaControlEvent::SetPosition(MediaPosition(s(42))), 100), Some(s(42)));
        assert_eq!(to(MediaControlEvent::SetPosition(MediaPosition(s(500))), 100), Some(s(200)));
        assert_eq!(to(MediaControlEvent::Seek(SeekDirection::Forward), 100), Some(s(110)));
        assert_eq!(to(MediaControlEvent::Seek(SeekDirection::Backward), 5), Some(s(0)));
        assert_eq!(to(MediaControlEvent::SeekBy(SeekDirection::Forward, s(30)), 195), Some(s(200)));
        assert_eq!(to(MediaControlEvent::SeekBy(SeekDirection::Backward, s(30)), 100), Some(s(70)));
        assert_eq!(to(MediaControlEvent::Next, 100), None);
    }

    #[test]
    fn repeat_maps_both_ways_onto_mpris_loop_status() {
        for (repeat, status) in [(Repeat::Off, LoopStatus::None), (Repeat::One, LoopStatus::Track), (Repeat::All, LoopStatus::Playlist)] {
            assert!(loop_status(repeat) == status);
            assert!(repeat_from_os(status) == repeat);
        }
        // The names on the bus, and nothing else.
        for status in [LoopStatus::None, LoopStatus::Track, LoopStatus::Playlist] {
            assert_eq!(LoopStatus::from_name(status.as_str()), Some(status));
        }
        assert_eq!(LoopStatus::from_name("track"), None);
        assert_eq!(LoopStatus::from_name(""), None);
    }

    #[test]
    fn volume_is_reported_once_it_settles() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert_eq!(volume_wait(None, 0.5, t, t), Some(ms(500)));
        assert_eq!(volume_wait(Some(0.4), 0.5, t, t + ms(200)), Some(ms(300)));
        assert_eq!(volume_wait(Some(0.4), 0.5, t, t + s(1)), Some(Duration::ZERO));
        assert_eq!(volume_wait(Some(0.5), 0.5, t, t), None);
    }

    #[test]
    fn os_volume_is_kept_to_the_slider() {
        assert_eq!(volume_from_os(0.5), Some(0.5));
        assert_eq!(volume_from_os(1.7), Some(1.0));
        assert_eq!(volume_from_os(-0.2), Some(0.0));
        assert_eq!(volume_from_os(f64::NAN), None);
    }
}
