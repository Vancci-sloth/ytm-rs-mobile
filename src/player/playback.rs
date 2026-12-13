//! Playing the queue: starting songs, Next and Back, pausing and seeking, what plays when
//! a song ends, picking up after a dropped download, and the session kept across launches
//! and devices.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::audio::{AudioCmd, AudioEvent};
use crate::backend::Req;
use crate::model::Track;

use super::queue::{Entry, QueueFill, QueueList};
use super::{BackupPrompt, Effect, Player, PlayingAs, Repeat, Session, Sleep, StagedNext, VideoChoice};

enum Start {
    Usual,
    Swap,
    Kept,
}

/// Unplayable songs skipped in a row before playback stops.
const MAX_SKIPS: u32 = 3;

/// Whether a play shows video: the Song/Video switch's choice for it, or the "Show music
/// videos" setting.
fn video_on(setting: bool, choice: Option<bool>) -> bool {
    choice.unwrap_or(setting)
}

/// Whether playing the listed upload has something to put back: the other version was
/// `playing_as`, or a music video's song version is on show before `playing_as` caught up.
fn has_stand_in(playing_as: bool, song_on_show: bool) -> bool {
    playing_as || song_on_show
}

/// Whether a track has a song version to play in its place: "Songs not videos" allows one,
/// it's a music video, and not in a jam, which plays the host's exact upload.
fn has_song_version(play_songs: bool, music_video: bool, jam: bool) -> bool {
    play_songs && !jam && music_video
}

/// Whether a track plays as its song version: the switch chose Song, or the setting asks
/// for songs, and it has one.
fn as_song_version(play_songs: bool, setting: bool, choice: Option<bool>, music_video: bool, jam: bool) -> bool {
    has_song_version(play_songs, music_video, jam) && !video_on(setting, choice)
}

/// Whether Now playing shows the Song/Video switch: a music video keeps its own; a song
/// gets one while its music video plays or is known, or when this play chose a side;
/// songs-only leaves a song without one unless that happened.
pub fn shows_video_switch(songs_only: bool, choice: Option<bool>, has_video: bool, playing_as: bool, song_video_found: bool, jam: bool) -> bool {
    if jam {
        return false;
    }
    has_video || choice.is_some() || playing_as || (!songs_only && song_video_found)
}

impl Player {
    pub fn current(&self) -> Option<&Track> {
        self.queue.current()
    }

    pub fn current_id(&self) -> Option<&str> {
        self.current().map(|t| t.id.as_str())
    }

    /// The song version standing in for the current music video, or the music video
    /// standing in for the current song. Only for the play it came with: a new play, or a
    /// queue that changed under it, leaves it behind.
    pub fn playing_as(&self) -> Option<&Track> {
        self.playing_as.as_ref().filter(|p| p.generation == self.generation && self.current_id() == Some(p.listed.as_str())).map(|p| &p.song)
    }

    /// What actually plays: the current track, or the song version standing in for it.
    /// Lyrics, SponsorBlock, Last.fm, Discord, media controls and Now playing's actions go
    /// by this (timing, length and title are the upload's own); lists and the queue keep
    /// the track as listed.
    pub fn playing_track(&self) -> Option<&Track> {
        self.playing_as().or(self.current())
    }

    pub fn playing_id(&self) -> Option<&str> {
        self.playing_track().map(|t| t.id.as_str())
    }

    /// The song of what's playing, for scrobbles: the song version standing in for a
    /// music video, or the song a music video stands in for.
    pub fn heard_song(&self) -> Option<&Track> {
        self.playing_as().filter(|t| !t.has_video()).or(self.current())
    }

    /// Play the current track as itself again, from where its stand-in is now: a music
    /// video rather than its song (a jam plays everyone the host's exact upload), or a
    /// song rather than its music video.
    pub fn play_listed_upload(&mut self) {
        let video = self.current().is_some_and(Track::has_video);
        // A video track whose song version is on show has a stand-in even if `playing_as`
        // hasn't caught up with the selection yet (it is set when the play starts).
        let song_on_show = !self.jam.active() && video && self.shown_video().is_none();
        if !has_stand_in(self.playing_as().is_some(), song_on_show) {
            return;
        }
        // The switch did something: its choice is for this play, the setting for the next.
        self.choose_video(video);
        let at = shifted(self.current_at(), -self.video_offset());
        self.playing_as = None;
        self.resume_swap = false;
        if self.playing() || self.buffering {
            self.play_current_at(at, false);
        } else {
            self.resume_at = Some(at);
        }
    }

    /// The setting as the default for a new play: songs rather than their music videos.
    pub fn allows_song_versions(&self) -> bool {
        self.settings.play_songs && !self.settings.show_video && !self.jam.active()
    }

    fn wants_song_version(&self, t: &Track) -> bool {
        self.allows_song_versions() && t.music_video
    }

    /// `t`, when it's a music video to play as its song version. Not in a jam: everyone
    /// there plays the host's exact upload at the host's position.
    pub fn song_of(&self, t: &Track) -> Option<Track> {
        self.wants_song_version(t).then(|| t.clone())
    }

    /// The current track as its song version, following the switch's choice for this play
    /// before the setting.
    fn song_of_current(&self, t: &Track) -> Option<Track> {
        as_song_version(self.settings.play_songs, self.settings.show_video, self.video_choice(), t.music_video, self.jam.active()).then(|| t.clone())
    }

    /// The Song/Video switch's choice for the current track, if one was picked this play.
    pub fn video_choice(&self) -> Option<bool> {
        self.video_choice.as_ref().filter(|c| self.current_id() == Some(c.listed.as_str())).map(|c| c.video)
    }

    fn choose_video(&mut self, video: bool) {
        self.video_choice = self.current_id().map(|id| VideoChoice { listed: id.to_owned(), video });
    }

    /// Whether the current play shows video rather than its song: the switch's choice for
    /// it, or the setting.
    fn video_on(&self) -> bool {
        video_on(self.settings.show_video, self.video_choice())
    }

    pub fn playing(&self) -> bool {
        self.audio.status.playing.load(Ordering::Relaxed)
    }

    pub(super) fn request_art(&mut self) {
        self.effects.push(Effect::RequestArt);
    }

    pub(super) fn show_in_media(&mut self, shown: &Track) {
        self.effects.push(Effect::ShowInMedia(shown.clone()));
    }

    fn refresh_lyrics(&mut self, playing: Track) {
        self.effects.push(Effect::RefreshLyrics(playing));
    }

    pub fn play_list(&mut self, tracks: Vec<Track>, start: usize) {
        self.play_list_filling(tracks, start, None);
    }

    /// `fill`: the queue is a playlist still coming in, and its other songs follow.
    pub fn play_list_filling(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>) {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        // A song opened from a link, say: the next one that isn't explicit plays, if any.
        let hidden = tracks.get(start).is_some_and(|e| self.settings.hide_explicit && e.track.explicit);
        let queued = self.jam_to_come();
        // Shuffle stays on for the next list (#376), but not in someone else's jam, whose
        // shuffle is the host's.
        let played = if self.jam.guest() { self.queue.replace(tracks, start, fill) } else { self.queue.replace_keeping_shuffle(tracks, start, fill) };
        if played {
            self.jam_requeue(queued);
        }
        if hidden {
            self.toast(if played { crate::tr!("status-explicit-skipped") } else { crate::tr!("status-no-clean-tracks") });
        }
        self.start_queue(played, Start::Usual);
        if played {
            self.smart_mix();
        }
    }

    /// A kept playlist starts in its saved order even if shuffle was on.
    pub fn play_offline_list(&mut self, tracks: Vec<Track>, start: usize) {
        let queued = self.jam_to_come();
        let played = self.queue.replace(tracks, start, None);
        if played {
            self.jam_requeue(queued);
        }
        self.start_queue(played, Start::Kept);
    }

    /// Just `t`, for its radio to follow: the radio's order is its own, so shuffle goes off.
    pub fn play_for_radio(&mut self, t: Track) {
        // Known by its name alone (Speed dial's squares say no more): who it's by is asked for.
        if t.artists.is_empty() {
            self.backend.request(Req::SongDetails(t.id.clone()));
        }
        let played = self.queue.replace(vec![t], 0, None);
        self.start_queue(played, Start::Usual);
    }

    /// A radio after `t`, which plays first; `mix`: a list's own mix (`Action::Mix`) rather
    /// than `t`'s radio.
    pub fn start_radio(&mut self, t: Track, mix: Option<String>) {
        if self.explicit_hidden(&t) {
            return;
        }
        // Radio from the song playing: it goes on playing, and the radio replaces what
        // was to come, as YouTube Music's Start radio does. Clicking its card (which
        // starts a song's radio) does the same rather than starting it over.
        let seed = if [self.current(), self.playing_as()].into_iter().flatten().any(|p| p.id == t.id) {
            let Some(cur) = self.queue.keep_current() else { return };
            self.effects.push(Effect::QueueReplaced);
            self.effects.push(Effect::ForgetQueueSource);
            cur
        } else {
            self.effects.push(Effect::ForgetQueueSource);
            // Marked before the song starts, so its autoplay top-up doesn't ask for the
            // song's own radio in place of a list's mix.
            self.radio_pending = Some(self.radio_asks + 1);
            self.play_for_radio(t.clone());
            t
        };
        // Asked for even with a top-up still on its way, whose answer is then dropped: it
        // was for the queue this one replaces, and may be the song's radio, not the mix.
        self.ask_radio(seed, mix);
    }

    /// Ask for `seed`'s radio (or `mix`'s) for the queue, as the one now awaited.
    fn ask_radio(&mut self, seed: Track, mix: Option<String>) {
        self.radio_asks += 1;
        self.radio_pending = Some(self.radio_asks);
        self.backend.request(Req::Radio { song_of: self.song_of(&seed), seed: seed.id, smart: false, mix, ask: self.radio_asks });
    }

    /// Play `tracks` shuffled, with shuffle on; `fill` as for `play_list_filling`.
    pub fn play_shuffled(&mut self, tracks: Vec<impl Into<Entry>>, fill: Option<QueueFill>) {
        let tracks: Vec<Entry> = tracks.into_iter().map(Into::into).collect();
        let hidden = self.settings.hide_explicit && !tracks.is_empty() && tracks.iter().all(|e| e.track.explicit);
        let queued = self.jam_to_come();
        let played = self.queue.replace_shuffled(tracks, fill);
        if played {
            self.jam_requeue(queued);
            self.effects.push(Effect::QueueCameBack);
        }
        if hidden {
            self.toast(crate::tr!("status-no-clean-tracks"));
        }
        self.start_queue(played, Start::Usual);
        self.smart_mix();
    }

    /// Smart shuffle: with shuffle on, a radio from the song playing, to mix into the
    /// queue (see `Queue::mix_in`) when it comes.
    pub fn smart_mix(&mut self) {
        if !self.settings.smart_shuffle || !self.queue.shuffled() || self.jam.guest() {
            return;
        }
        let Some(t) = self.current().cloned() else { return };
        self.smart_seed = Some(t.id.clone());
        self.backend.request(Req::Radio { song_of: self.song_of(&t), seed: t.id, smart: true, mix: None, ask: 0 });
    }

    /// The queue was replaced (`played`): its song starts.
    fn start_queue(&mut self, played: bool, start: Start) {
        if !played {
            return;
        }
        self.effects.push(Effect::QueueReplaced);
        self.effects.push(Effect::DropPendingPlay);
        self.picked = true;
        self.recoveries = 0;
        // Its first song starts from the setting, not the switch's choice of before.
        self.video_choice = None;
        self.start_current(Duration::ZERO, true, start);
    }

    /// Put last session's queue back, paused at the saved position, without loading audio.
    /// The list the queue was started from, when it was put back and had one (see
    /// `session_json_with`): the interface keeps it.
    pub fn restore_session(&mut self, json: &str) -> Option<QueueList> {
        let Ok(s) = serde_json::from_str::<Session>(json) else { return None };
        let track = s.queue.get(s.index).cloned()?;
        // It stopped on a song that's hidden now: nothing to pick up.
        if self.settings.hide_explicit && track.explicit {
            return None;
        }
        self.queue.adopt(s.queue, s.index, s.unshuffled);
        self.queue.restore_mixed(s.mixed);
        let shown = s.playing_as.clone().unwrap_or_else(|| track.clone());
        self.playing_as = s.playing_as.map(|song| PlayingAs { generation: self.generation, listed: track.id.clone(), song });
        let dur = shown.duration.map_or(s.duration_ms, |d| d as u64 * 1000);
        self.audio.status.duration_ms.store(dur, Ordering::Relaxed);
        self.audio.status.position_ms.store(s.position_ms, Ordering::Relaxed);
        self.resume_at = Some(Duration::from_millis(s.position_ms));
        self.listened_at = s.listened_at;
        self.request_art();
        self.show_in_media(&shown);
        self.refresh_lyrics(shown);
        s.list
    }

    /// Settings › Resume playback when the app opens: last session's song plays on, once,
    /// unless the app was opened with a link or is in a Jam. A song that can't play takes
    /// the usual error path.
    pub fn resume_on_open(&mut self) {
        if self.resume_at.is_none() || self.queue.index.is_none() || self.jam.active() {
            return;
        }
        log::info!("resuming last session's song on open");
        self.toggle();
    }

    /// Ask for the queue YouTube Music keeps across devices when the app starts and
    /// whenever its window comes back into focus with nothing playing, so a song
    /// started on the phone is here to carry on with. `may_ask`: signed in (and no dev
    /// run that plays a song of its own).
    pub fn sync_server_queue(&mut self, refocused: bool, now: f64, may_ask: bool) {
        if self.playing() {
            self.listened_at = crate::unix_secs();
        }
        let idle = !self.playing() && !self.buffering && !self.jam.active();
        let due = self.queue_checked.is_none_or(|t| refocused && now - t > 60.0);
        if self.settings.pick_up_queue && may_ask && idle && due && std::env::var_os("YTM_SMOKE").is_none() {
            self.queue_checked = Some(now);
            self.backend.request(Req::ServerQueue);
        }
    }

    /// Take up what another device was playing, paused at its start like a restored
    /// session, when it played there after anything played here.
    pub fn adopt_server_queue(&mut self, q: crate::ytm::ServerQueue) {
        let Some(track) = q.tracks.get(q.index).cloned() else { return };
        let idle = !self.playing() && !self.buffering && !self.jam.active();
        // A minute's slack: this app's own plays reach that queue too.
        let hidden = self.settings.hide_explicit && track.explicit;
        if !self.settings.pick_up_queue || !idle || hidden ||q.watched_at <= self.listened_at + 60 || self.current_id() == Some(track.id.as_str()) {
            return;
        }
        log::info!("picking up {} from another device ({} in its queue)", track.id, q.tracks.len());
        self.note_where_left();
        self.left_from = None;
        self.queue.adopt(q.tracks, q.index, None);
        self.ended = false;
        // Not a new play: an old song version mustn't come back with its video.
        self.playing_as = None;
        self.video_choice = None;
        self.effects.push(Effect::ForgetQueueSource);
        self.listened_at = q.watched_at;
        self.audio.send(AudioCmd::Stop);
        self.hold_at_start(&track);
        self.toast(crate::tr!("status-track-from-device", title = track.title.as_str()));
    }

    /// `track` (the current one) waits at its start, paused, without loading audio: Play
    /// starts it as a new play.
    fn hold_at_start(&mut self, track: &Track) {
        self.audio.status.duration_ms.store(track.duration.map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
        self.audio.status.position_ms.store(0, Ordering::Relaxed);
        self.resume_at = Some(Duration::ZERO);
        self.resume_counts = true;
        self.request_art();
        self.show_in_media(track);
        self.refresh_lyrics(track.clone());
    }

    /// Set the sleep timer, or call it off with `None`.
    pub fn set_sleep(&mut self, sleep: Option<Sleep>) {
        self.sleep = sleep;
        self.audio.status.stop_at_end.store(sleep == Some(Sleep::SongEnd), Ordering::Relaxed);
        self.audio.send(AudioCmd::SleepAt(match sleep {
            Some(Sleep::At(at)) => Some(at),
            _ => None,
        }));
    }

    /// Every frame: a timer that has gone off by `now` is over (the audio thread paused),
    /// and a jam calls it off, since pausing would pause everyone in it.
    pub fn sync_sleep(&mut self, now: Instant) {
        match self.sleep {
            Some(_) if self.jam.active() => self.set_sleep(None),
            Some(Sleep::At(at)) if at <= now => {
                self.sleep = None;
                // The audio thread's pause doesn't hold back a song still loading: it would
                // start once it came. Call it off, to wait where it was for Play.
                if self.buffering {
                    let at = self.audio.status.position();
                    self.generation += 1;
                    self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
                    self.audio.send(AudioCmd::Stop);
                    self.effects.push(Effect::DropSeekDrag);
                    self.resume_counts = at.is_zero();
                    self.hold_interrupted_track(at);
                }
            }
            _ => {}
        }
    }

    /// The song ran out with the sleep timer set to its end: the next song waits at its
    /// start, paused (on Repeat one, or at the end of the queue, this one does).
    fn sleep_at_song_end(&mut self) {
        self.set_sleep(None);
        // At the end of what has come of a playlist still loading, `advance` marks the queue
        // to play on when the rest arrives: not while asleep, so this song waits instead.
        if !self.repeats_one() && !self.queue.advance() {
            self.queue.started();
        }
        self.playing_as = None;
        let Some(track) = self.current().cloned() else { return };
        self.hold_at_start(&track);
    }

    /// The session to keep across launches, without the list the queue was started from
    /// (see `session_json_with`). The Android app's; the desktop keeps its list with it.
    #[cfg_attr(not(ytm_mobile), allow(dead_code))]
    pub fn session_json(&self) -> Option<String> {
        self.session_json_with(None)
    }

    /// The session to keep across launches, with `list`, the list the queue was started
    /// from, which the interface keeps (`restore_session` gives it back).
    pub fn session_json_with(&self, list: Option<&QueueList>) -> Option<String> {
        let (queue, index) = self.queue.saved()?;
        serde_json::to_string(&Session {
            queue,
            index,
            unshuffled: self.queue.saved_order(),
            mixed: self.queue.saved_mixed(),
            position_ms: self.audio.status.position().as_millis() as u64,
            duration_ms: self.audio.status.duration_ms.load(Ordering::Relaxed),
            listened_at: if self.playing() { crate::unix_secs() } else { self.listened_at },
            playing_as: self.playing_as().cloned(),
            list: list.cloned(),
        })
        .ok()
    }

    /// What the audio engine says, for the play it's about.
    pub fn on_audio(&mut self, ev: AudioEvent) {
        // Where the A-B loop of the song playing starts, for a song ending inside it.
        let looping = self.ab_stretch().map(|(start, _)| start);
        match ev {
            // Heard: Shuffle's "only tracks not yet played" counts it (see `Queue::confirm_playback`).
            AudioEvent::Started { generation } => self.queue.confirm_playback(generation),
            AudioEvent::Finished { generation } if generation == self.generation && self.jam.guest() => {}
            AudioEvent::Finished { generation } if generation == self.generation && self.sleep == Some(Sleep::SongEnd) => {
                self.left_at_end();
                self.sleep_at_song_end();
            }
            // A-B repeat comes before the next song: a song that ran out (or began
            // fading out) inside its loop goes back to the loop's start.
            AudioEvent::Finished { generation } if generation == self.generation && looping.is_some() => {
                if let Some(start) = looping {
                    self.loop_sought = Some(std::time::Instant::now());
                    self.play_current_at(Duration::from_secs_f64(start), false);
                }
            }
            AudioEvent::Finished { generation } if generation == self.generation => {
                self.left_at_end();
                if self.repeats_one() {
                    self.play_current();
                } else {
                    self.next();
                    // The last song ran out: radio's next songs carry on when they come.
                    self.ended = self.queue.at_end() && !self.buffering;
                    if self.ended {
                        self.top_up();
                    }
                }
            }
            AudioEvent::Finished { .. } => {}
            // Crossfade into the next song, or into the song again on Repeat one; the
            // end of the queue waits for the end.
            // With the sleep timer set to the song's end, it plays out instead (`Finished`).
            // Looping a stretch, `keep_looping` goes back at its end: a song whose music
            // ends before its length asks for the next one before that end (and asks
            // again after the seek back). Missed, `Finished` goes back.
            AudioEvent::Ending { generation } if generation == self.generation && !self.jam.guest() && self.sleep != Some(Sleep::SongEnd) && looping.is_some() => {}
            AudioEvent::Ending { generation } if generation == self.generation && !self.jam.guest() && self.sleep != Some(Sleep::SongEnd) => {
                self.handoff = true;
                if self.repeats_one() {
                    self.play_current();
                } else {
                    self.next();
                }
                self.handoff = false;
            }
            AudioEvent::Ending { .. } => {}
            AudioEvent::PrepareNext { generation } => self.stage_next(generation, looping.is_some()),
            AudioEvent::GaplessAdvanced { generation } => self.on_gapless_advanced(generation),
            AudioEvent::Interrupted { generation, at, failure } if generation == self.generation => self.recover(at, failure),
            AudioEvent::Interrupted { .. } => {}
            AudioEvent::Error(e) => self.toast(e),
        }
    }

    /// Every frame: once the play has really started, where it's left is noted, and it's
    /// no longer loading. True when it has just started.
    pub fn sync_started(&mut self) -> bool {
        // Playing here (not at a jam host's position): where it's left is noted.
        if self.left_from.is_none() && !self.jam.guest() && self.audio.status.started(self.generation) {
            self.left_from = self.current().map(|t| t.id.clone());
        }
        if self.buffering && self.audio.status.started(self.generation) {
            self.buffering = false;
            self.skip_streak = 0;
            self.prefetch_next();
            return true;
        }
        false
    }

    /// The song's download failed partway: pick it up where it stopped from a fresh
    /// stream, rather than letting it end early and skip to the next one. If that keeps
    /// failing, stay on the song, ready to resume from there.
    fn recover(&mut self, at: Duration, failure: crate::stream::DownloadFailure) {
        const MAX_RECOVERIES: u32 = 3;
        let reason = failure.reason;
        if failure.offer_backup && self.offer_backup_stream(at) {
            log::warn!("playback interrupted at {at:?} ({reason}); offering the backup stream");
            return;
        }
        if self.recoveries < MAX_RECOVERIES {
            self.recoveries += 1;
            log::warn!("playback interrupted at {at:?} ({reason}); reopening (try {})", self.recoveries);
            self.play_current_at(at, false);
            return;
        }
        log::warn!("playback interrupted at {at:?} ({reason}); giving up");
        self.hold_interrupted_track(at);
        let title = self.current().map(|t| t.title.clone()).unwrap_or_default();
        self.toast(crate::tr!("status-track-disconnected", title = title.as_str()));
    }

    fn offer_backup_stream(&mut self, at: Duration) -> bool {
        // The backup stream is yt-dlp's, which a phone can't run: nothing to offer there.
        if cfg!(ytm_mobile) || self.settings.backup_stream || self.backup_prompt == BackupPrompt::Dismissed || self.jam.guest() || self.current().is_none() {
            return false;
        }
        self.backup_prompt = BackupPrompt::Open;
        self.skip_streak = 0;
        self.recoveries = 0;
        self.audio.send(AudioCmd::Pause);
        self.hold_interrupted_track(at);
        true
    }

    fn hold_interrupted_track(&mut self, at: Duration) {
        // Stop would also reset the position to 0:00.
        self.audio.status.position_ms.store(at.as_millis() as u64, Ordering::Relaxed);
        self.resume_at = Some(at);
        self.buffering = false;
    }

    /// A song couldn't play: skip it, or stop when skipping can't help. `logged_in`: an
    /// account is signed in.
    pub fn on_play_error(&mut self, generation: u64, msg: String, offer_backup_at: Option<Duration>, logged_in: bool) {
        if generation == self.generation {
            if offer_backup_at.is_some_and(|at| self.offer_backup_stream(at)) {
                return;
            }
            self.buffering = false;
            let title = self.current().map(|t| t.title.clone()).unwrap_or_default();
            let has_next = !self.queue.at_end() && self.queue.index.is_some();
            let age_restricted = msg.contains("age-restricted") || msg.contains("confirm your age");
            // Skipping can't help when the account is the problem: the rest of
            // an album like this needs it too. Stop on the song instead.
            if let Some(block) = account_block(&msg, logged_in) {
                self.skip_streak = 0;
                self.toast(match block {
                    AccountBlock::Premium => crate::tr!("status-play-premium", title = title.as_str()),
                    AccountBlock::SignIn => crate::tr!("status-play-sign-in", title = title.as_str()),
                });
                return;
            }
            let reason = if age_restricted { crate::tr!("status-age-restricted") } else { msg.as_str() };
            if has_next && !self.jam.guest() && self.skip_streak < MAX_SKIPS {
                // Don't stall the queue on one unplayable song.
                self.skip_streak += 1;
                self.toast(crate::tr!("status-skipped-track", title = title.as_str(), reason = reason));
                self.next();
            } else {
                self.skip_streak = 0;
                // The last song: radio's next songs, when they come, go on from it.
                self.ended = !has_next;
                self.toast(crate::tr!("status-track-failed", title = title.as_str(), reason = reason));
            }
        }
    }

    pub fn play_current(&mut self) {
        self.recoveries = 0;
        // A new play starts from the setting, not the switch's choice of before.
        self.video_choice = None;
        self.play_current_at(Duration::ZERO, true);
    }

    /// Start the current track, opened directly at `at` so nothing plays from 0:00 first.
    /// `report`: a new play for the account's history (not picking up last session's song).
    pub fn play_current_at(&mut self, at: Duration, report: bool) {
        self.start_current(at, report, Start::Usual);
    }

    /// The video on show, when one is: the music video playing, or the one picked on a
    /// song's switch. Lyrics are timed to the song, so they don't go with it.
    pub fn shown_video(&self) -> Option<&Track> {
        let t = self.playing_track().filter(|t| t.has_video() && !self.jam.active())?;
        (self.video_on() || self.playing_as().is_some()).then_some(t)
    }

    /// What the Song/Video switch shows picked: on a song, whether its music video plays
    /// in its place; on a video, this play's Video choice (or the setting).
    pub fn video_picked(&self) -> bool {
        match self.current() {
            Some(t) if !t.has_video() => self.playing_as().is_some(),
            Some(_) => self.video_choice().unwrap_or(self.settings.show_video && self.playing_as().is_none()),
            None => self.settings.show_video,
        }
    }

    /// The current song's music video, for its Song/Video switch. Asked for the first
    /// time it's wanted, once per song.
    pub fn song_video(&mut self) -> Option<&crate::ytm::MusicVideo> {
        let t = self.current().filter(|t| !t.has_video() && !self.jam.active())?;
        if !self.music_videos.contains_key(&t.id) {
            let t = t.clone();
            if self.music_videos.len() >= 1000 {
                self.music_videos.clear();
            }
            if let Some(id) = &t.stands_for {
                // A video liked on YouTube, listed as its matched song: that video is its own.
                let video = Track { id: id.clone(), video: true, stands_for: None, ..t.clone() };
                self.music_videos.insert(t.id, Some(crate::ytm::MusicVideo { video, offset_ms: 0 }));
            } else {
                self.music_videos.insert(t.id.clone(), None);
                self.backend.request(Req::MusicVideo(t));
                return None;
            }
        }
        let found = self.current().and_then(|t| self.music_videos.get(&t.id))?.as_ref()?;
        (!(self.settings.hide_explicit && found.video.explicit)).then_some(found)
    }

    /// Where the current track is: where it's to start from when it's waiting to (a
    /// switch made while paused), or the player's position.
    fn current_at(&self) -> Duration {
        self.resume_at.unwrap_or_else(|| self.audio.status.position())
    }

    /// How far the music video playing for the current song runs ahead of the song.
    fn video_offset(&self) -> i64 {
        let (Some(song), Some(video)) = (self.current(), self.playing_as()) else { return 0 };
        self.music_videos.get(&song.id).and_then(Option::as_ref).filter(|m| m.video.id == video.id).map_or(0, |m| m.offset_ms)
    }

    /// From its video to its song version, at about the same place.
    pub fn play_song_version(&mut self) {
        self.choose_video(false);
        // No song version to play (a liked video, "Songs not videos" off, a jam): Song just
        // hides the video, and the audio goes on.
        if !has_song_version(self.settings.play_songs, self.current().is_some_and(|t| t.music_video), self.jam.active()) {
            return;
        }
        let at = self.audio.status.position();
        if self.playing() || self.buffering {
            self.start_current(at, false, Start::Swap);
        } else {
            self.resume_at = Some(at);
            self.resume_swap = true;
        }
    }

    /// From a song to its music video, at the same place in the song: the video stands
    /// in for it as a song version does for a video, so it's the same play.
    pub fn play_music_video(&mut self) {
        if self.playing_as().is_some() {
            return;
        }
        let Some(found) = self.song_video().cloned() else { return };
        let Some(listed) = self.current_id().map(str::to_owned) else { return };
        self.choose_video(true);
        let at = shifted(self.current_at(), found.offset_ms);
        self.playing_as = Some(PlayingAs { generation: self.generation, listed, song: found.video });
        if self.playing() || self.buffering {
            self.start_current(at, false, Start::Swap);
        } else {
            self.resume_at = Some(at);
            // From 0:00 too: Play goes on with the video, not the song again.
            self.resume_swap = true;
        }
    }

    /// Where song `id` starts, if a link playing it says and that's within its `length`:
    /// past its end, or with no length known, it plays from the start.
    pub fn link_start(&mut self, id: &str, length: Option<u32>) -> Option<Duration> {
        let (_, at) = self.link_start.take_if(|(linked, _)| linked == id)?;
        length.is_some_and(|d| at < Duration::from_secs(d.into())).then_some(at)
    }

    /// How far the list playing has got, for a playlist's Resume (`Effect::ListPlace`): not
    /// with a song that joined the queue after it (autoplay's, or one played next), nor
    /// shuffled, nor in a jam's shared queue.
    fn note_list_place(&mut self, id: &str) {
        if !self.queue.plays_elsewhere() && !self.queue.shuffled() && !self.jam.active() {
            self.effects.push(Effect::ListPlace(id.to_owned()));
        }
    }

    /// `Swap`: the same play going on as its song version or its music video, from `at`.
    fn start_current(&mut self, at: Duration, report: bool, start: Start) {
        let kept = matches!(start, Start::Kept);
        let swap = (std::mem::take(&mut self.resume_swap) && !kept) || matches!(start, Start::Swap);
        let picked = std::mem::take(&mut self.picked) && std::env::var_os("YTM_SMOKE").is_none();
        self.note_where_left();
        // Noted again once it's playing: one that fails to start has got nowhere.
        self.left_from = None;
        let Some(track) = self.current().cloned() else { return };
        self.note_list_place(&track.id);
        // A link's time goes before where it was left (#597).
        let linked = if at.is_zero() && !swap && !kept { self.link_start(&track.id, track.duration) } else { None };
        // A long track picked again picks up where it was left (not in a jam, which plays
        // at the host's position). Come to by Next, the queue or radio, it starts over.
        let resumed = (linked.is_none() && picked && at.is_zero() && report && !swap && !self.jam.active()).then(|| self.resume.at(&track.id)).flatten();
        let at = resumed.unwrap_or(at);
        // Picking up mid-song (a resume, a download that broke off): the position is the
        // song version's when one was playing, so that goes on; a music video stays one.
        // Likewise a song's music video.
        let carried = if kept || (at.is_zero() && !swap) || self.jam.active() { None } else { self.playing_as().cloned() };
        // A link's time is a new play starting partway in: no picking up, as from 0:00.
        let from = linked.unwrap_or(at);
        self.queue.started();
        self.clear_staged();
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        let before = self.generation;
        self.generation = self.alloc_generation();
        self.queue.expect_playback(self.generation);
        // The same play going on (a download that broke off, a video swapped for its song):
        // Last.fm and ListenBrainz have heard of it, and it may have been scrobbled.
        if !report {
            self.effects.push(Effect::PlayContinues { from: before, to: self.generation });
        }
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        let shown = carried.clone().unwrap_or_else(|| track.clone());
        self.audio.status.duration_ms.store(shown.duration.map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
        // A song running into the next crossfades (so does Next, when that's switched
        // on); going back or picking a song cuts over.
        self.audio.send(if self.handoff && from.is_zero() { AudioCmd::Handoff } else { AudioCmd::Stop });
        self.audio.send(AudioCmd::Warm);
        self.buffering = true;
        self.effects.push(Effect::DropSeekDrag);
        // A carried song version goes with its music video, which plays if the song won't.
        // A kept row uses the current preference even when its play starts partway in.
        let song_of = if carried.is_none() && (at.is_zero() || swap || kept) { self.song_of_current(&track) } else { None };
        self.playing_as = carried.clone().map(|song| PlayingAs { generation: self.generation, listed: track.id.clone(), song });
        self.backend.request(Req::Play { video_id: track.id.clone(), generation: self.generation, at: from, report, song_of, song: carried.map(Box::new) });
        self.show_in_media(&shown);
        self.effects.push(Effect::MediaStart(from));
        // Background art follows the track; lyrics and segments, what plays.
        self.request_art();
        self.refresh_lyrics(shown);
        self.top_up();
        if let Some(at) = resumed {
            self.toast(crate::tr!("status-resumed-at", time = super::fmt_time(at.as_secs() as u32)));
        }
    }

    /// Where the track playing was left, for a long one to pick up from there next time.
    /// Not while it's still loading, which hasn't got anywhere yet, nor in a jam's guest,
    /// which plays at the host's position.
    pub fn note_where_left(&mut self) {
        let Some(id) = self.left_from.clone() else { return };
        let at = self.current_at().as_secs() as u32;
        let duration = (self.audio.status.duration_ms.load(Ordering::Relaxed) / 1000) as u32;
        if self.buffering || duration == 0 || self.jam.guest() {
            return;
        }
        self.resume.note(&id, at, duration);
    }

    /// The track playing played to its end: it starts from the top next time.
    fn left_at_end(&mut self) {
        if let Some(id) = self.left_from.take() {
            self.resume.forget(&id);
        }
    }

    /// Keep the queue topped up so autoplay never stalls at the end; a playlist still
    /// coming in goes first.
    pub fn top_up(&mut self) {
        if self.settings.autoplay && self.radio_pending.is_none() && !self.jam.guest() && self.queue.fill.is_none() && self.queue.at_end() && self.queue.repeat != Repeat::All
            && let Some(t) = self.current().cloned()
        {
            self.ask_radio(t, None);
            self.radio_top_up = Some(self.radio_asks);
        }
    }

    /// Up next was scrolled to its end: songs like its last one join it, as autoplay's do
    /// once the song playing is the last. Once for each last song: a radio with nothing
    /// new isn't asked for over and over.
    #[cfg_attr(not(ytm_mobile), allow(dead_code))]
    pub fn more(&mut self) {
        if !self.settings.autoplay || self.radio_pending.is_some() || self.jam.guest() || self.queue.fill.is_some() || self.queue.repeat == Repeat::All {
            return;
        }
        let Some(last) = self.queue.entries.last().map(|e| e.track.clone()) else { return };
        if self.radio_more.as_deref() == Some(last.id.as_str()) {
            return;
        }
        self.radio_more = Some(last.id.clone());
        self.ask_radio(last, None);
        self.radio_top_up = Some(self.radio_asks);
    }

    /// A radio came (`Resp::Radio`): Smart shuffle's, to mix in, or one for the queue.
    pub fn on_radio(&mut self, seed: String, tracks: Vec<Track>, smart: bool, ask: u64) {
        // Smart shuffle's: only the latest one asked for, while the queue is still
        // shuffled with that song playing. Never autoplay's, which adds to the end.
        if smart {
            if self.smart_seed.as_ref() == Some(&seed) {
                self.smart_seed = None;
                if self.settings.smart_shuffle && self.current_id() == Some(seed.as_str()) {
                    self.queue.mix_in(tracks);
                }
            }
            return;
        }
        // A radio asked for since (`start_radio`) replaced this one.
        if self.radio_pending != Some(ask) {
            return;
        }
        self.radio_pending = None;
        // Autoplay's, and it was turned off meanwhile (#648).
        if !self.settings.autoplay && self.radio_top_up == Some(ask) {
            return;
        }
        // For a queue since replaced: the one playing now gets its own.
        if !self.queue.entries.iter().any(|e| e.track.id == seed) {
            self.top_up();
            return;
        }
        let had = self.queue.entries.len();
        self.queue.add_radio(&seed, tracks);
        let grew = self.queue.entries.len() > had;
        if std::mem::take(&mut self.ended) && grew {
            // The track ended while radio was loading: continue now.
            self.next();
        } else if !self.buffering {
            self.prefetch_next();
        }
    }

    /// A song as the queue lists it came (`Req::SongDetails`): the one queued by its name
    /// alone learns who it's by.
    pub fn on_song_details(&mut self, t: Track) {
        self.queue.learn(&t);
    }

    /// A radio couldn't come (its error is shown already).
    pub fn radio_failed(&mut self, ask: u64) {
        // Up next's end may ask for it again.
        if self.radio_pending.take_if(|p| *p == ask).is_some() {
            self.radio_more = None;
        }
    }

    /// What play `generation` of `listed` turned out to play: its song version, or (`None`)
    /// the upload itself.
    pub fn on_playing_as(&mut self, generation: u64, listed: String, song: Option<Track>) {
        // For the track it was looked up for: joining a jam swaps the queue without a new play.
        if generation == self.generation
            && self.current_id() == Some(listed.as_str())
            && let Some(track) = self.current().cloned()
        {
            let shown = match song {
                // The song keeps the listed track's album and art when it has none.
                Some(song) => {
                    let song = Track { album: song.album.or(track.album.clone()), thumbs: if song.thumbs.is_empty() { track.thumbs.clone() } else { song.thumbs }, ..song };
                    self.playing_as = Some(PlayingAs { generation, listed: track.id.clone(), song: song.clone() });
                    song
                }
                None => {
                    self.playing_as = None;
                    track
                }
            };
            self.show_in_media(&shown);
            self.refresh_lyrics(shown);
            // A jam began while it was being looked up: everyone plays the host's upload.
            if self.jam.active() {
                self.play_listed_upload();
            }
        }
    }

    /// The song version the staged gapless track `generation` of `listed` plays as.
    pub fn on_staged_song(&mut self, generation: u64, listed: String, song: Track) {
        if let Some(staged) = &mut self.staged
            && staged.generation == generation
            && staged.track.id == listed
        {
            staged.song = Some(song);
        }
    }

    pub fn set_crossfade(&mut self) {
        if self.settings.crossfade {
            self.clear_staged();
        }
        self.audio.set_crossfade(if self.settings.crossfade { self.settings.crossfade_secs } else { 0 });
    }

    pub fn set_gapless(&mut self) {
        if !self.settings.gapless {
            self.clear_staged();
        }
        self.audio.set_gapless(self.settings.gapless);
    }

    fn alloc_generation(&mut self) -> u64 {
        self.gen_counter += 1;
        self.gen_counter
    }

    /// What track gapless handoff should stage after the current song. Returns `None` at
    /// the end of a playlist still loading (`queue.fill.is_some()`), where `Queue::advance`
    /// waits for more tracks instead of wrapping on Repeat All.
    fn gapless_next(&self, repeat_one: bool) -> Option<&Track> {
        let track = if repeat_one {
            self.current()
        } else if self.queue.fill.is_some() && self.queue.at_end() {
            None
        } else {
            self.queue.upcoming()
        }?;
        (!(self.settings.hide_explicit && track.explicit)).then_some(track)
    }

    /// Stage the next track's decoder ahead of the current song's end for gapless handoff.
    /// `looping`: the song is in an A-B loop.
    fn stage_next(&mut self, after: u64, looping: bool) {
        if after != self.generation || !self.settings.gapless || self.settings.crossfade || self.jam.guest() || !self.audio.status.started(after) {
            return;
        }
        // A-B repeat goes back before the end: no next song to fetch on every pass.
        if looping {
            return;
        }
        let repeat_one = self.repeats_one();
        let Some(track) = self.gapless_next(repeat_one).cloned() else { return };
        let song_of = self.song_of(&track);
        let generation = self.alloc_generation();
        let fallback_duration_ms = track.duration.map_or(0, |d| d as u64 * 1000);
        self.audio.status.staged_gen.store(generation, Ordering::Release);
        self.staged = Some(StagedNext { after, generation, repeat_one, want_song: song_of.is_some(), track: track.clone(), song: None });
        self.backend.request(Req::StageNext { video_id: track.id, after, generation, song_of, fallback_duration_ms });
    }

    /// Drop any staged gapless next track (when the queue, repeat/shuffle, or settings change).
    pub fn clear_staged(&mut self) {
        if self.staged.take().is_some() {
            self.audio.status.staged_gen.store(0, Ordering::Release);
            self.audio.send(AudioCmd::ClearNext);
        }
    }

    /// Every frame: if what plays next no longer matches the staged gapless track, drop it so
    /// the audio engine won't play the wrong one.
    pub fn sync_staged(&mut self) {
        let Some(staged) = &self.staged else { return };
        let repeat_one = self.repeats_one();
        let expected = self.gapless_next(repeat_one);
        let matches = self.settings.gapless
            && !self.settings.crossfade
            && !self.jam.guest()
            && staged.after == self.generation
            && staged.repeat_one == repeat_one
            && expected.is_some_and(|t| t.id == staged.track.id && self.wants_song_version(t) == staged.want_song);
        if !matches {
            self.clear_staged();
        }
    }

    /// Stop an already-started gapless track that has no queue slot to advance into.
    fn stop_untracked_gapless(&mut self) {
        self.generation = self.alloc_generation();
        self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
        self.audio.send(AudioCmd::Stop);
        if !self.jam.guest() {
            self.ended = self.queue.at_end();
            if self.ended {
                self.top_up();
            }
        }
    }

    /// The staged gapless track `generation` began playing seamlessly after the previous song:
    /// advance the queue and refresh UI/media/lyrics without touching the audio player.
    fn on_gapless_advanced(&mut self, generation: u64) {
        self.sync_staged();
        let Some(staged) = self.staged.take().filter(|s| s.generation == generation) else {
            // `clear_staged` raced with the audio thread's gate: the engine already switched
            // to `generation` by itself (`wanted_gen == generation`). Catch up as if the
            // previous song had finished so UI and engine stay on the same generation.
            if self.audio.status.wanted_gen.load(Ordering::Relaxed) == generation {
                self.left_at_end();
                let before = self.generation;
                if !self.jam.guest() {
                    if self.repeats_one() {
                        self.play_current();
                    } else {
                        self.next();
                    }
                }
                if self.generation == before {
                    self.stop_untracked_gapless();
                }
            }
            return;
        };
        if !staged.repeat_one && !self.queue.advance() {
            self.stop_untracked_gapless();
            return;
        }
        self.queue.started();
        self.queue.expect_playback(generation);
        self.queue.confirm_playback(generation);
        self.left_at_end();
        self.left_from = self.current().map(|t| t.id.clone());
        self.generation = generation;
        // The next song starts from the setting, not the switch's choice of the one before.
        self.video_choice = None;
        self.recoveries = 0;
        self.skip_streak = 0;
        self.resume_at = None;
        self.resume_counts = false;
        self.ended = false;
        self.buffering = false;
        self.effects.push(Effect::DropSeekDrag);
        let track = self.current().cloned().unwrap_or(staged.track);
        // Gapless is on by default: most songs of a playlist played through start here.
        self.note_list_place(&track.id);
        let shown = match staged.song {
            Some(song) => {
                let song = Track { album: song.album.or(track.album.clone()), thumbs: if song.thumbs.is_empty() { track.thumbs.clone() } else { song.thumbs }, ..song };
                self.playing_as = Some(PlayingAs { generation, listed: track.id.clone(), song: song.clone() });
                song
            }
            None => {
                self.playing_as = None;
                track
            }
        };
        self.backend.request(Req::GaplessStarted { video_id: shown.id.clone(), generation });
        self.show_in_media(&shown);
        self.effects.push(Effect::MediaStart(Duration::ZERO));
        self.request_art();
        self.refresh_lyrics(shown);
        self.top_up();
        self.prefetch_next();
    }

    /// `t` is explicit while those are hidden: it won't play, and the toast says why.
    pub fn explicit_hidden(&mut self, t: &Track) -> bool {
        let hidden = self.settings.hide_explicit && t.explicit;
        if hidden {
            self.toast(crate::tr!("status-explicit-skipped"));
        }
        hidden
    }

    /// Repeat One replays the song, unless it's an explicit one left to finish when those
    /// were hidden.
    pub fn repeats_one(&self) -> bool {
        self.queue.repeat == Repeat::One && !self.current().is_some_and(|t| self.settings.hide_explicit && t.explicit)
    }

    /// Explicit songs hidden or shown again: queued ones go (all but the one playing; a
    /// jam guest's queue is the host's).
    pub fn set_hide_explicit(&mut self) {
        self.queue.hide_explicit = self.settings.hide_explicit;
        if !self.jam.guest() {
            self.queue.drop_explicit();
            // What was fetched ahead may have gone.
            self.prefetch_next();
        }
    }

    /// Fetch whatever plays after the current track so skipping is instant.
    pub fn prefetch_next(&self) {
        if let Some(t) = self.queue.upcoming()
            && self.staged.as_ref().is_none_or(|s| s.track.id != t.id)
        {
            self.backend.request(Req::Prefetch { video_id: t.id.clone(), song_of: self.song_of(t) });
        }
    }

    pub fn next(&mut self) {
        if self.jam.guest() {
            return self.effects.push(Effect::JamRequest(crate::jam::Cmd::Skip));
        }
        if !self.queue.advance() {
            return;
        }
        let ending = self.handoff;
        self.handoff = ending || self.settings.crossfade_skips;
        self.play_current();
        self.handoff = ending;
    }

    pub fn skip_disliked(&mut self) {
        if self.jam.guest() {
            return;
        }
        let generation = self.generation;
        // With just this track in the queue, Repeat all would play it again.
        if self.queue.repeat != Repeat::All || self.queue.entries.len() > 1 || self.queue.fill.is_some() {
            self.next();
        }
        if self.generation == generation {
            // Nothing to advance to yet. Cancel a buffered play too, and carry on
            // if more of the playlist or an autoplay queue arrives.
            self.note_where_left();
            self.left_from = None;
            self.clear_staged();
            self.generation = self.alloc_generation();
            self.audio.status.wanted_gen.store(self.generation, Ordering::Relaxed);
            self.audio.send(AudioCmd::Stop);
            self.buffering = false;
            self.effects.push(Effect::DropSeekDrag);
            self.resume_at = Some(Duration::ZERO);
            self.resume_counts = true;
            self.ended = true;
            self.top_up();
        }
    }

    pub fn prev(&mut self) {
        if self.jam.guest() {
            return self.effects.push(Effect::JamRequest(crate::jam::Cmd::Prev));
        }
        if self.audio.status.position() > Duration::from_secs(3) {
            self.seek_to(Duration::ZERO);
            return;
        }
        if self.queue.back() {
            self.play_current();
        }
    }

    pub fn seek_to(&mut self, at: Duration) {
        self.effects.push(Effect::Seeked(at));
        if self.resume_at.is_some() {
            // Restored but not loaded yet (nothing for the player to seek): move the start point instead.
            self.resume_at = Some(at);
            self.audio.status.position_ms.store(at.as_millis() as u64, Ordering::Relaxed);
        } else {
            self.audio.send(AudioCmd::Seek(at));
        }
    }

    pub fn toggle(&mut self) {
        if self.queue.index.is_none() {
            return;
        }
        if self.jam.guest() {
            return self.effects.push(Effect::JamRequest(crate::jam::Cmd::Toggle));
        }
        if let Some(at) = self.resume_at {
            // Last session's song, already counted when it started then (unless it was
            // another device's).
            let report = std::mem::take(&mut self.resume_counts);
            self.play_current_at(at, report);
            return;
        }
        let playing = self.playing();
        // The media controls catch up once the player has switched.
        self.audio.send(if playing { AudioCmd::Pause } else { AudioCmd::Resume });
    }

    /// The Shuffle button: on, or off putting the queue back in order (see `Queue::toggle_shuffle`).
    /// The desktop asks with its album setting (`toggle_shuffle_with_history`).
    #[cfg_attr(not(ytm_mobile), allow(dead_code))]
    pub fn toggle_shuffle(&mut self) {
        self.toggle_shuffle_with_history(false);
    }

    /// The Shuffle button, `unplayed_only`: on, the songs already heard stay behind the one
    /// playing and only the others are shuffled (Settings › Playback, for an album; see
    /// `Queue::toggle_shuffle_with_history`).
    pub fn toggle_shuffle_with_history(&mut self, unplayed_only: bool) {
        if self.jam.guest() {
            return self.toast(crate::tr!("jam-host-only-shuffle"));
        }
        // An order of the host's own, which By listener would undo.
        self.effects.push(Effect::OrderAsAdded);
        self.queue.toggle_shuffle_with_history(unplayed_only);
        self.smart_mix();
        // Waiting at the end for a playlist's next page, with songs after this one now.
        if !self.queue.at_end() && self.queue.fill.as_mut().is_some_and(|f| std::mem::take(&mut f.ran_out)) {
            return self.next();
        }
        // Off can leave the song playing last, so autoplay's songs are wanted now.
        self.top_up();
        self.prefetch_next();
    }
}

/// `at` moved by `ms`, not before the start.
fn shifted(at: Duration, ms: i64) -> Duration {
    Duration::from_millis((at.as_millis() as i64).saturating_add(ms).max(0) as u64)
}

/// When a song failed because of the account (Premium-only, or needs signing in),
/// the message to show instead of skipping: the rest of an album like that fails the
/// same way.
enum AccountBlock {
    Premium,
    SignIn,
}

fn account_block(msg: &str, logged_in: bool) -> Option<AccountBlock> {
    let m = msg.to_ascii_lowercase();
    if m.contains("premium") {
        Some(AccountBlock::Premium)
    } else if !logged_in && (m.contains("sign in") || m.contains("age-restricted") || m.contains("confirm your age")) {
        Some(AccountBlock::SignIn)
    } else {
        None
    }
}

#[cfg(test)]
mod account_block_tests {
    use super::account_block;

    #[test]
    fn account_errors_stop_instead_of_skipping() {
        assert!(account_block("sign in to play this song", false).is_some());
        assert!(account_block("sign in to play this song", true).is_none());
        assert!(account_block("This video is only available to Music Premium members", true).is_some());
        assert!(account_block("decode: end of stream", false).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::{as_song_version, has_song_version, has_stand_in, shows_video_switch, video_on};

    /// "Songs only", as Now playing works it out: songs, not videos, with no liked video
    /// behind.
    fn songs_only(play_songs: bool, setting: bool, stands_for: bool) -> bool {
        play_songs && !setting && !stands_for
    }

    #[test]
    fn the_switch_choice_is_apart_from_the_setting() {
        // Show music videos on, Song picked on a music video: the video still plays as its
        // song, but the setting stays on and the switch stays to pick Video again (#675).
        assert!(!video_on(true, Some(false)));
        assert!(as_song_version(true, true, Some(false), true, false));
        // A plain upload has no song version to switch to.
        assert!(!as_song_version(true, true, Some(false), false, false));
        assert!(shows_video_switch(false, Some(false), true, true, false, false));
        // A song whose music video was playing, then Song: the switch stays too.
        assert!(shows_video_switch(false, Some(false), false, false, true, false));

        // Show music videos off, Video picked for this play: it plays its video, and a new
        // play goes back to its song.
        assert!(video_on(false, Some(true)));
        assert!(!as_song_version(true, false, Some(true), true, false));
        assert!(shows_video_switch(songs_only(true, false, false), Some(true), true, false, false, false));
    }

    #[test]
    fn song_on_a_video_with_no_song_version_hides_the_video() {
        // A plain video upload, a music video with "Songs not videos" off, and one in a jam
        // have nothing to swap to: Song only records the choice (the setting stays on), the
        // video is hidden and the switch shows Song.
        for (play_songs, music_video, jam) in [(true, false, false), (false, true, false), (true, true, true)] {
            assert!(!has_song_version(play_songs, music_video, jam));
            assert!(!video_on(true, Some(false)));
            assert!(!as_song_version(play_songs, true, Some(false), music_video, jam));
        }
        // A music video with a song version does swap.
        assert!(has_song_version(true, true, false));
        // Video again shows it.
        assert!(video_on(true, Some(true)));
    }

    #[test]
    fn without_a_choice_a_new_play_follows_the_setting() {
        assert!(video_on(true, None));
        assert!(!as_song_version(true, true, None, true, false));
        assert!(!video_on(false, None));
        assert!(as_song_version(true, false, None, true, false));
        // Off: an ordinary song keeps no switch, but a music video keeps its own, and a
        // song standing in for a liked video is that video's too.
        assert!(!shows_video_switch(songs_only(true, false, false), None, false, false, true, false));
        assert!(shows_video_switch(songs_only(true, false, false), None, true, false, false, false));
        assert!(shows_video_switch(songs_only(true, false, true), None, false, false, true, false));
        // A video playing as a stand-in keeps the switch, and so does a side chosen this
        // play after Song.
        assert!(shows_video_switch(songs_only(true, false, false), None, false, true, false, false));
        assert!(shows_video_switch(songs_only(true, false, false), Some(false), false, false, false, false));
        // "Songs not videos" off: no song version, though the switch can still show.
        assert!(!as_song_version(false, false, Some(false), true, false));
        // A jam has neither side.
        assert!(!shows_video_switch(songs_only(true, true, false), Some(false), true, true, true, true));
    }

    #[test]
    fn a_video_whose_song_is_on_show_has_a_listed_upload_to_return_to() {
        // Choosing Video again right after Song must restart the video, not early-return
        // because `playing_as` hasn't been set by the response yet (#675).
        assert!(has_stand_in(false, true));
        assert!(has_stand_in(true, false));
        // Already playing the listed upload: nothing to restart.
        assert!(!has_stand_in(false, false));
    }
}
