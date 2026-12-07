//! What the system's media controls are told, and when: the song shown, and the
//! position and play state, sent only when the system would have them wrong. The desktop
//! tells Windows, MPRIS and macOS (`crate::media`); the Android app tells its MediaSession.

use std::time::{Duration, Instant};

/// How far a seek from the OS without an amount of its own goes (fast forward and rewind).
pub const SEEK_STEP: Duration = Duration::from_secs(10);

/// How far the position may wander while playing from where the OS has it before it's
/// sent again.
const DRIFT: Duration = Duration::from_secs(1);

/// The same where the OS keeps it still: there it falls behind as the song goes, and
/// each resend tells every media widget about it.
const STILL_DRIFT: Duration = Duration::from_secs(5);

/// The song as the OS was told it.
pub struct Shown {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover: Option<String>,
    /// The song came with a length, which the OS keeps: the player's can still be the
    /// last song's or a music video's when its stream doesn't say.
    listed: bool,
    pub len: Option<Duration>,
}

impl Shown {
    pub fn new(title: &str, artist: &str, album: Option<&str>, cover: Option<&str>, secs: Option<u32>) -> Self {
        Self {
            title: title.into(),
            artist: artist.into(),
            album: album.map(Into::into),
            cover: cover.map(Into::into),
            listed: secs.is_some(),
            len: secs.map(|s| Duration::from_secs(s as u64)),
        }
    }
}

/// The song the OS shows and the position and play state it was last told.
pub struct MediaSync {
    track: Option<Shown>,
    /// What was last sent, so the per-frame sync only reports changes.
    sent: Option<Sent>,
    /// New metadata went out, which the position has to follow.
    resend: bool,
    /// Whether the OS moves the position on by itself while playing.
    moves_on: bool,
}

impl MediaSync {
    pub fn new(moves_on: bool) -> Self {
        Self { track: None, sent: None, resend: false, moves_on }
    }

    /// The song to show.
    pub fn track(&self) -> Option<&Shown> {
        self.track.as_ref()
    }

    /// A song to show: it goes out (`track`), and the position after it.
    pub fn set_track(&mut self, track: Shown) {
        self.track = Some(track);
        self.resend = true;
    }

    /// The song's cover as a local file, once downloaded (where the OS can't fetch it).
    /// Whether the song is to go out again.
    pub fn set_cover(&mut self, file: &str) -> bool {
        let Some(t) = &mut self.track else { return false };
        t.cover = Some(file.into());
        self.resend = true;
        true
    }

    /// The stream's length for the song, for one listed without a length. A length the
    /// player only falls back to (a music video's, standing in) isn't the song's. Whether
    /// the song is to go out again.
    pub fn sync_length(&mut self, len: Option<Duration>) -> bool {
        match &mut self.track {
            Some(t) if takes_length(t.listed, t.len, len) => {
                t.len = len;
                self.resend = true;
                true
            }
            _ => false,
        }
    }

    /// Called every frame with the player's state, so pausing or seeking from anywhere (a
    /// headset, the system's controls, a song ending, a SponsorBlock skip) reaches the OS.
    /// The OS moves the position on by itself while playing, where it does, so it's only
    /// sent again when that goes wrong. `loading`: a song is starting, and the player's
    /// position is still the last one's. `seeks`: the OS counts on from the last position
    /// by itself (MPRIS widgets), so a jump goes out at once, as a seek: one shorter than
    /// STILL_DRIFT wouldn't otherwise count.
    ///
    /// The position to send, if the OS needs telling, and whether it's a seek; then
    /// `sent` once it's gone.
    pub fn due(&self, playing: bool, loading: bool, pos: Duration, now: Instant, seeks: bool) -> Option<(Duration, bool)> {
        let jumped = seeks && jumped(self.sent.as_ref(), loading, pos, now);
        let pos = due(self.sent.as_ref(), self.resend, playing, loading, pos, now, self.moves_on).or(jumped.then_some(pos))?;
        Some((pos, jumped))
    }

    /// What the OS has by `now`: playing or paused, and where. `None` before it's told.
    /// The Android app hands it to its media session; the desktop sends as it goes.
    #[cfg_attr(not(ytm_mobile), allow(dead_code))]
    pub fn shown_at(&self, now: Instant) -> Option<(bool, Duration)> {
        self.sent.as_ref().map(|s| (s.playing, s.shown(now, self.moves_on)))
    }

    /// The OS was told this: playing or paused, at `pos`, at `now`. A song starting at
    /// `at` is `sent(true, at, now)`.
    pub fn sent(&mut self, playing: bool, pos: Duration, now: Instant) {
        self.resend = false;
        self.sent = Some(Sent { playing, pos, at: now });
    }
}

/// Whether the OS is to take the stream's `len` for a song: only one not `listed` with a
/// length, and when it differs (to the second) from what the OS has.
fn takes_length(listed: bool, shown: Option<Duration>, len: Option<Duration>) -> bool {
    !listed && len.is_some_and(|l| shown.is_none_or(|s| s.as_secs() != l.as_secs()))
}

/// What the OS was told: playing or paused, at `pos`, at `at`.
struct Sent {
    playing: bool,
    pos: Duration,
    at: Instant,
}

impl Sent {
    /// Where the OS has the position by `now`. `moves_on`: it counts on while playing.
    fn shown(&self, now: Instant, moves_on: bool) -> Duration {
        if self.playing && moves_on { self.pos + now.saturating_duration_since(self.at) } else { self.pos }
    }
}

/// The position to send, if the OS needs telling. `resend`: new metadata went out.
fn due(sent: Option<&Sent>, resend: bool, playing: bool, loading: bool, pos: Duration, now: Instant, moves_on: bool) -> Option<Duration> {
    // Until the song plays, the OS keeps the position `start` gave it.
    let pos = match sent {
        Some(s) if loading => s.shown(now, moves_on),
        _ => pos,
    };
    (resend || stale(sent, playing, pos, now, moves_on)).then_some(pos)
}

/// Whether the OS needs telling: nothing sent yet, play or pause, or a position away
/// from where the OS has it by now (a seek, a stall). Paused, any move is a seek.
fn stale(sent: Option<&Sent>, playing: bool, pos: Duration, now: Instant, moves_on: bool) -> bool {
    sent.is_none_or(|s| {
        let slack = match (s.playing, moves_on) {
            (false, _) => Duration::ZERO,
            (true, true) => DRIFT,
            (true, false) => STILL_DRIFT,
        };
        s.playing != playing || pos.abs_diff(s.shown(now, moves_on)) > slack
    })
}

/// Whether `pos` is away from where the song would be by now (a seek, a skip, a stall, a
/// song slow to start), not the song going on: what MPRIS's `Seeked` is for. Not while
/// a song is loading, when the player's position is still the last one's.
fn jumped(sent: Option<&Sent>, loading: bool, pos: Duration, now: Instant) -> bool {
    !loading && sent.is_some_and(|s| pos.abs_diff(s.shown(now, true)) > DRIFT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn the_streams_length_fills_in_for_a_song_listed_without_one() {
        let ms = Duration::from_millis;
        assert!(takes_length(false, None, Some(ms(160_400))));
        assert!(takes_length(false, Some(s(158)), Some(ms(160_400))));
        assert!(!takes_length(false, Some(s(160)), Some(ms(160_400))));
        assert!(!takes_length(false, None, None));
        // A listed length stays, whatever the stream says.
        assert!(!takes_length(true, Some(s(181)), Some(s(300))));
    }

    #[test]
    fn a_loading_song_keeps_its_start_and_new_metadata_resends() {
        let t = Instant::now();
        let started = Sent { playing: true, pos: s(0), at: t };
        // Loading, the player still has the last song's 3:00: the OS keeps the start.
        assert_eq!(due(Some(&started), false, true, true, s(180), t + s(2), true), None);
        assert_eq!(due(Some(&started), false, true, true, s(180), t + s(2), false), None);
        // New metadata mid-load: the start point again, not the last song's position.
        assert_eq!(due(Some(&started), true, true, true, s(180), t + s(2), true), Some(s(2)));
        assert_eq!(due(Some(&started), true, true, true, s(180), t + s(2), false), Some(s(0)));
        // Playing, it goes by the player.
        assert_eq!(due(Some(&started), true, true, false, s(1), t + s(2), true), Some(s(1)));
        assert_eq!(due(None, false, false, false, s(30), t, true), Some(s(30)));
    }

    #[test]
    fn position_is_sent_only_when_the_os_has_it_wrong() {
        let t = Instant::now();
        let playing = Sent { playing: true, pos: s(10), at: t };
        let paused = Sent { playing: false, pos: s(10), at: t };
        assert!(stale(None, true, s(0), t, true));
        // Playing on as the OS expects, or near enough.
        assert!(!stale(Some(&playing), true, s(15), t + s(5), true));
        assert!(!stale(Some(&playing), true, Duration::from_millis(14_500), t + s(5), true));
        // A seek, or a stall the OS kept counting through.
        assert!(stale(Some(&playing), true, s(60), t + s(5), true));
        assert!(stale(Some(&playing), true, s(10), t + s(5), true));
        // Paused stays put until it's moved, however little.
        assert!(!stale(Some(&paused), false, s(10), t + s(60), true));
        assert!(stale(Some(&paused), false, s(30), t + s(60), true));
        assert!(stale(Some(&paused), false, s(11), t, true));
        assert!(stale(Some(&paused), false, Duration::from_millis(9_500), t, true));
        assert!(stale(Some(&paused), false, s(11), t, false));
        // Play and pause always go.
        assert!(stale(Some(&paused), true, s(10), t, true));
        assert!(stale(Some(&playing), false, s(10), t, true));
    }

    #[test]
    fn only_a_jump_in_the_position_is_seeked() {
        let t = Instant::now();
        let playing = Sent { playing: true, pos: s(10), at: t };
        let paused = Sent { playing: false, pos: s(10), at: t };
        // The song going on, or near enough, and play or pause where it was.
        assert!(!jumped(Some(&playing), false, s(15), t + s(5)));
        assert!(!jumped(Some(&playing), false, Duration::from_millis(15_500), t + s(5)));
        assert!(!jumped(Some(&paused), false, s(10), t + s(60)));
        assert!(!jumped(Some(&playing), false, s(12), t + s(2)));
        // A seek either way, short ones too, a stall, a seek while paused.
        assert!(jumped(Some(&playing), false, s(13), t + s(1)));
        assert!(jumped(Some(&playing), false, s(5), t + s(1)));
        assert!(jumped(Some(&playing), false, s(10), t + s(5)));
        assert!(jumped(Some(&paused), false, s(30), t + s(60)));
        // Not while a song loads, nor before anything was sent.
        assert!(!jumped(Some(&playing), true, s(0), t + s(1)));
        assert!(!jumped(None, false, s(30), t));
    }

    #[test]
    fn position_is_sent_as_it_goes_where_the_os_keeps_it_still() {
        let t = Instant::now();
        let playing = Sent { playing: true, pos: s(10), at: t };
        assert!(!stale(Some(&playing), true, s(15), t + s(5), false));
        assert!(stale(Some(&playing), true, Duration::from_millis(15_100), t + s(5), false));
        // A seek further than that still goes.
        assert!(stale(Some(&playing), true, s(60), t + s(1), false));
        assert_eq!(playing.shown(t + s(5), false), s(10));
        assert_eq!(playing.shown(t + s(5), true), s(15));
    }
}
