//! The player, without a window: the queue, what plays next, starting songs and picking
//! them up again, the song version or music video standing in for a track, gapless
//! staging, where long tracks were left, the session kept across launches, and the
//! sleep timer. The desktop interface and the Android app both drive it, so they behave
//! the same; what it needs of the interface around it (a toast, the system's media
//! controls, lyrics for the song now playing) it asks for as [`Effect`]s.

pub mod ab_loop;
pub mod jam;
pub mod media;
mod playback;
pub mod queue;
pub mod resume;
pub mod shuffle;

use std::collections::HashMap;
use std::time::Duration;

use crate::audio::AudioHandle;
use crate::backend::Backend;
use crate::model::Track;

pub use playback::shows_video_switch;
pub use queue::{Queue, Repeat};
pub use shuffle::{shuffle, shuffle_to_play};

/// The settings the player goes by. The interface keeps them (and saves them), and sets
/// them here.
#[derive(Clone, Debug)]
pub struct Settings {
    /// Similar songs follow when the queue runs out.
    pub autoplay: bool,
    /// Songs from a radio mixed in while shuffled.
    pub smart_shuffle: bool,
    /// Play an official music video as its song version when one is found.
    pub play_songs: bool,
    /// Show music videos moving, playing their own audio to stay in time.
    pub show_video: bool,
    /// Leave explicit songs out of the queue.
    pub hide_explicit: bool,
    /// Play consecutive songs without a pause between them.
    pub gapless: bool,
    /// Crossfade between songs, and over how many seconds.
    pub crossfade: bool,
    pub crossfade_secs: u32,
    /// Also crossfade when skipping or picking a song.
    pub crossfade_skips: bool,
    /// A song whose download breaks off may play from the backup stream.
    pub backup_stream: bool,
    /// Take up what another device was playing, when nothing plays here.
    pub pick_up_queue: bool,
}

/// Longest crossfade offered, in seconds.
pub const CROSSFADE_MAX: u32 = 12;

/// Listen together, as far as the player goes: in a room, and whether someone else
/// hosts it (then playback follows the host). The interface keeps the room and sets this.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Jam {
    pub active: bool,
    pub guest: bool,
}

impl Jam {
    pub fn active(&self) -> bool {
        self.active
    }

    pub fn guest(&self) -> bool {
        self.guest
    }
}

/// What the player asks of the interface around it, in the order it happened. The
/// interface takes them (`Player::take_effects`) after each call into the player.
#[derive(Debug)]
pub enum Effect {
    Toast(String),
    /// The system's media controls show this, what plays, with the current track's art.
    ShowInMedia(Track),
    /// The media controls' position starts from here.
    MediaStart(Duration),
    /// The background art and accent follow the current track.
    RequestArt,
    /// Lyrics and SponsorBlock segments for this, what plays now: their timing is its own.
    RefreshLyrics(Track),
    /// Jam host: a new queue replaced all or part of the old one.
    QueueReplaced,
    /// Jam host: the queue came back shuffled or in order.
    QueueCameBack,
    /// Jam host: the queue's order is the host's own (Shuffle), which By listener would undo.
    OrderAsAdded,
    /// Jam guest: the host is asked to do this instead.
    JamRequest(crate::jam::Cmd),
    /// Jam guest: the queue is the host's now. The album or playlist it was started
    /// from, and whatever was about to play or go in the queue here, are forgotten.
    RoomQueue,
    /// Jam: an undo of the queue from before would bring back songs no one added now.
    ForgetQueueUndo,
    /// Whatever was about to play (a playlist's first page, a link being looked up) doesn't:
    /// something else does.
    DropPendingPlay,
    /// The queue no longer plays the album or playlist it was started from.
    ForgetQueueSource,
    /// A seek being dragged was for what played before.
    DropSeekDrag,
    /// A seek to here was asked for.
    Seeked(Duration),
    /// Play `from` goes on as play `to` (a download that broke off, a video swapped for
    /// its song): Last.fm and ListenBrainz have heard of it already.
    PlayContinues { from: u64, to: u64 },
    /// The queue has got to this song (its id) in the order it was started in: not one
    /// that joined after (autoplay's, or one played next), nor shuffled, nor in a jam's
    /// shared queue. A playlist the queue was started from goes on from here with Resume.
    ListPlace(String),
}

pub struct Player {
    backend: Backend,
    audio: AudioHandle,
    pub settings: Settings,
    pub jam: Jam,
    pub queue: Queue,
    pub generation: u64,
    /// Monotonic counter for assigning play and staged-gapless generation numbers without collisions.
    gen_counter: u64,
    /// Next song staged into the audio engine ahead of the current track's end for gapless playback.
    staged: Option<StagedNext>,
    pub buffering: bool,
    /// Unplayable songs skipped in a row; a run of them stops playback instead of
    /// racing through the queue.
    skip_streak: u32,
    /// Times the current song was reopened after its download failed.
    recoveries: u32,
    /// Last session's song, restored paused: Play starts it from here.
    pub resume_at: Option<Duration>,
    /// That song came from another device's queue, so playing it here is a new play.
    pub resume_counts: bool,
    /// Song or Video picked on the switch while it was paused: Play starts the song
    /// version or the music video, as the switch does while it plays, even from 0:00.
    resume_swap: bool,
    /// When something last played here (unix seconds), to tell whether another
    /// device has played since. When the cross-device queue was last asked for (`now`).
    listened_at: u64,
    queue_checked: Option<f64>,
    /// Where long tracks (podcast episodes, mixes) were left, to pick up from there.
    pub resume: resume::Points,
    /// The track playing, once it has started, for where it's left to be noted when another starts.
    pub left_from: Option<String>,
    /// The track about to start was picked (clicked, a list played, one jumped to in the
    /// queue), rather than come to by Next, the queue running on or radio: only then
    /// does a long one pick up where it was left.
    pub picked: bool,
    /// The song version playing in place of the current music video, or the music video
    /// playing in place of the current song.
    playing_as: Option<PlayingAs>,
    /// The Song/Video switch's choice for the current play, apart from the "Show music
    /// videos" setting. A new play starts from the setting again.
    pub video_choice: Option<VideoChoice>,
    /// Songs' music videos, for the Song/Video switch: looked up once each (`None`: it has
    /// none, or the answer hasn't come yet).
    pub music_videos: HashMap<String, Option<crate::ytm::MusicVideo>>,
    /// The radio asked for and not answered yet, by its ask (`Req::Radio`). An answer for
    /// any other is for a queue since replaced.
    pub radio_pending: Option<u64>,
    /// How many radios have been asked for: the last one's ask.
    radio_asks: u64,
    /// The last radio asked for by Autoplay at the queue's end (`top_up`), rather than by
    /// Start radio: unchecking Autoplay before it comes drops it (#648).
    radio_top_up: Option<u64>,
    /// The queue's last song when Up next's end last asked for more like it (`more`): not
    /// asked again for the same song, whose radio had nothing new.
    radio_more: Option<String>,
    /// The song whose radio is on its way for Smart shuffle.
    smart_seed: Option<String>,
    /// The last song ended with nothing after it: radio carries on from there.
    pub ended: bool,
    /// The next song starts because this one is ending: crossfade into it.
    handoff: bool,
    /// The sleep timer, when it's set (not saved).
    pub sleep: Option<Sleep>,
    /// The song a link is playing and where in it the link starts it, while it's started.
    pub link_start: Option<(String, Duration)>,
    /// The offer to play a broken-off song from the backup stream.
    pub backup_prompt: BackupPrompt,
    /// A-B repeat: the stretch of the song playing that it goes back over (`ab_loop`).
    ab_loop: Option<ab_loop::AbLoop>,
    /// When it last went back to the loop's start: the seek takes a moment to show.
    loop_sought: Option<std::time::Instant>,
    effects: Vec<Effect>,
}

impl Player {
    pub fn new(backend: Backend, audio: AudioHandle, settings: Settings, repeat: Repeat, resume: resume::Points) -> Self {
        let mut queue = Queue::new(repeat);
        queue.hide_explicit = settings.hide_explicit;
        Self {
            backend,
            audio,
            settings,
            jam: Jam::default(),
            queue,
            generation: 0,
            gen_counter: 0,
            staged: None,
            buffering: false,
            skip_streak: 0,
            recoveries: 0,
            resume_at: None,
            resume_counts: false,
            resume_swap: false,
            listened_at: 0,
            queue_checked: None,
            resume,
            left_from: None,
            picked: false,
            playing_as: None,
            video_choice: None,
            music_videos: HashMap::new(),
            radio_pending: None,
            radio_asks: 0,
            radio_top_up: None,
            radio_more: None,
            smart_seed: None,
            ended: false,
            handoff: false,
            sleep: None,
            link_start: None,
            backup_prompt: BackupPrompt::default(),
            ab_loop: None,
            loop_sought: None,
            effects: Vec::new(),
        }
    }

    /// What the player has asked of the interface since it was last asked.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.effects.push(Effect::Toast(msg.into()));
    }
}

/// What's saved between launches so the player picks up where it left off.
#[derive(serde::Serialize, serde::Deserialize)]
struct Session {
    queue: Vec<Track>,
    index: usize,
    position_ms: u64,
    duration_ms: u64,
    #[serde(default)]
    listened_at: u64,
    /// The song version that was playing for the current music video (or the music video
    /// for the current song): the position is its.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    playing_as: Option<Track>,
    /// Shuffled: the order to go back to, so shuffle is still on after a restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unshuffled: Option<Vec<String>>,
    /// Shuffled: the songs Smart shuffle mixed in, which shuffle going off takes out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    mixed: Vec<String>,
    /// The list the queue was started from (see `QueueList`): the interface keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    list: Option<queue::QueueList>,
}

/// When the sleep timer pauses: at a moment (the audio thread pauses then, see
/// `AudioCmd::SleepAt`), or once the song playing ends, holding the next one at its start.
#[derive(Clone, Copy, PartialEq)]
pub enum Sleep {
    At(std::time::Instant),
    SongEnd,
}

/// The song version playing in place of the music video `listed`, in play `generation`;
/// or the music video playing in place of the song `listed`, picked on its switch.
struct PlayingAs {
    generation: u64,
    listed: String,
    song: Track,
}

/// The Song/Video switch's choice for the play of `listed`: the music video, or its song
/// version. Kept apart from the "Show music videos" setting, which is the default for a
/// new play.
pub struct VideoChoice {
    listed: String,
    video: bool,
}

/// The next track staged into the audio engine for gapless handoff behind `after`.
struct StagedNext {
    after: u64,
    generation: u64,
    repeat_one: bool,
    want_song: bool,
    track: Track,
    song: Option<Track>,
}

#[derive(Default, PartialEq, Eq)]
pub enum BackupPrompt {
    #[default]
    Hidden,
    Open,
    Dismissed,
}

pub fn fmt_time(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod session_tests {
    use super::*;

    #[test]
    fn sessions_saved_before_song_versions_still_load() {
        let old = r#"{"queue":[{"id":"a","title":"A","artists":[],"album":null,"duration":null,"thumbs":[],"track_nr":null,"plays":null}],"index":0,"position_ms":5000,"duration_ms":0}"#;
        let s: Session = serde_json::from_str(old).unwrap();
        assert!(!s.queue[0].music_video && !s.queue[0].explicit && s.playing_as.is_none());
        // A song (or a session without a song version) saves as before, so an older
        // version, or a jam guest on one, reads it too.
        let saved = serde_json::to_string(&s).unwrap();
        assert!(!saved.contains("music_video") && !saved.contains("explicit") && !saved.contains("playing_as"), "{saved}");
        let video = Track { music_video: true, explicit: true, ..s.queue[0].clone() };
        let back: Track = serde_json::from_str(&serde_json::to_string(&video).unwrap()).unwrap();
        assert!(back.music_video && back.explicit);
        // A song standing in for a liked video keeps that video across launches.
        assert!(!saved.contains("stands_for"), "{saved}");
        let stand_in = Track { stands_for: Some("u6Pr452s_2s".into()), ..s.queue[0].clone() };
        let back: Track = serde_json::from_str(&serde_json::to_string(&stand_in).unwrap()).unwrap();
        assert_eq!(back.stands_for.as_deref(), Some("u6Pr452s_2s"));
    }
}
