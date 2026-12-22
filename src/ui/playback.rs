//! The player as the window drives it (see `crate::player`, which decides what plays):
//! what it asks of the window, the art and lyrics that follow a song, SponsorBlock, and
//! the settings that change what the player does.

use std::time::Duration;

use crate::audio::AudioCmd;
use crate::backend::{self, Req};
use crate::link::Link;
use crate::lyrics::Lyrics;
use crate::model::Track;
use crate::player::{Effect, Player};

use super::queue::{Entry, QueueFill};
use super::{App, Sleep, lyric_prefs, widgets};

impl App {
    /// Do `f` with the player, then what it asks of the window. Calls into the player go
    /// through here, so what it asks for is done before anything else.
    pub(super) fn with_player<R>(&mut self, f: impl FnOnce(&mut Player) -> R) -> R {
        self.sync_jam_role();
        let r = f(&mut self.player);
        self.player_effects();
        r
    }

    /// The player plays as the room has it: a guest follows the host.
    pub(super) fn sync_jam_role(&mut self) {
        self.player.jam = crate::player::Jam { active: self.jam.active(), guest: self.jam.guest() };
    }

    /// What the player asked of the window.
    pub(super) fn player_effects(&mut self) {
        for e in self.player.take_effects_with(&mut self.jam) {
            match e {
                Effect::Toast(msg) => self.toast(msg),
                Effect::ShowInMedia(shown) => self.show_in_media(&shown),
                Effect::MediaStart(from) => {
                    if let Some(m) = &mut self.media {
                        m.start(from);
                    }
                }
                Effect::RequestArt => self.request_art(),
                Effect::RefreshLyrics(playing) => self.refresh_lyrics(playing),
                // The room's, done by the player with it (`take_effects_with`).
                Effect::QueueReplaced | Effect::QueueCameBack | Effect::OrderAsAdded | Effect::JamRequest(_) => {}
                Effect::RoomQueue => {
                    self.queue_source = None;
                    self.queue_list = None;
                    self.play_pending = None;
                    self.queue_pending.clear();
                }
                Effect::ForgetQueueUndo => {
                    if matches!(self.undo, Some(super::undo::Undo::Queue(_))) {
                        self.undo = None;
                    }
                }
                Effect::DropPendingPlay => self.drop_pending_play(),
                Effect::ForgetQueueSource => {
                    self.queue_source = None;
                    self.queue_list = None;
                }
                // A playlist's Resume goes on from the song the queue started from it got to.
                Effect::ListPlace(id) => {
                    if let Some(crate::model::Target::Playlist(list)) = &self.queue_source {
                        self.left_lists.note(list, &id);
                    }
                }
                Effect::DropSeekDrag => self.seek_drag = None,
                Effect::Seeked(at) => self.seek_wheel_seeked(at.as_secs_f32()),
                Effect::PlayContinues { from, to } => self.scrobble.play_continues(from, to),
            }
        }
    }

    /// The lyrics shown for the current song: the song's pick, then the listener's order.
    fn lyric_choice(&self) -> Option<&Lyrics> {
        let (id, set) = self.lyrics.as_ref()?;
        self.lyric_prefs
            .choose(id, set)
            .and_then(|p| set.get(p))
            .or_else(|| self.lyrics_custom.then(|| set.sources.first()).flatten())
    }

    /// Lyrics have loaded, and no enabled source has any.
    pub(super) fn no_lyrics(&self) -> bool {
        self.lyrics.is_some() && self.lyric_choice().is_none()
    }

    /// Ask for romanization/translation of the shown source once, when they're switched on
    /// and some line needs one the lyrics don't ship.
    pub(super) fn request_lyric_extras(&mut self) {
        let Some((id, set)) = &self.lyrics else { return };
        let Some(l) = self.lyric_prefs.choose(id, set).and_then(|p| set.get(p)) else { return };
        // Looked at every frame, and asked once: before the request, which copies every line.
        if self.extras_asked.as_ref().is_some_and(|(song, source, target)| song == id && source == l.provider.key() && *target == self.lyric_prefs.target) {
            return;
        }
        // Numbered, so an answer about lyrics picked anew (or reset) meanwhile is dropped.
        let Some((want, req)) = lyric_prefs::extras_request(self.show_roman, self.show_trans, &self.lyric_prefs.target, id, l, self.lyrics_extras_gen) else { return };
        self.extras_asked = Some(want);
        if let Some(r) = req {
            self.backend.request(r);
        }
    }

    /// The heart for what's playing. YouTube Music keeps a music video's like and its
    /// song's apart, so a liked music video keeps its heart while its song version plays.
    pub(super) fn heard_liked(&self) -> bool {
        [self.player.playing_as(), self.player.current()].into_iter().flatten().any(|t| self.ratings.is_liked(&t.id, &self.liked))
    }

    /// The ids a song's row or card lights up for, and a click on it pauses rather than
    /// restarts: the track as listed and the one standing in for it.
    pub(super) fn playing_song(&self) -> widgets::PlayingSong {
        let id = |t: Option<&Track>| t.map(|t| t.id.clone());
        widgets::PlayingSong([id(self.player.current()), id(self.player.playing_as())])
    }

    pub(super) fn play_listed_upload(&mut self) {
        self.with_player(Player::play_listed_upload);
    }

    /// Fetch the current song's art for the background and accent.
    pub(super) fn request_art(&mut self) {
        let Some(track) = self.player.current() else { return };
        if self.art_key.as_deref() == Some(track.id.as_str()) && !self.art_uncovered {
            return;
        }
        // Asked for without a cover too: the answer takes the song before's colours away.
        let (key, url) = (track.id.clone(), backend::art_url(track));
        self.backend.request(Req::Art { key, url });
    }

    pub(super) fn play_list(&mut self, tracks: Vec<Track>, start: usize) {
        self.with_player(|p| p.play_list(tracks, start));
    }

    pub(super) fn play_list_filling(&mut self, tracks: Vec<impl Into<Entry>>, start: usize, fill: Option<QueueFill>) {
        self.with_player(|p| p.play_list_filling(tracks, start, fill));
    }

    pub(super) fn play_offline_list(&mut self, tracks: Vec<Track>, start: usize) {
        self.with_player(|p| p.play_offline_list(tracks, start));
    }

    pub(super) fn play_for_radio(&mut self, t: Track) {
        self.with_player(|p| p.play_for_radio(t));
    }

    pub(super) fn start_radio(&mut self, t: Track, mix: Option<String>) {
        self.with_player(|p| p.start_radio(t, mix));
    }

    pub(super) fn play_shuffled(&mut self, tracks: Vec<impl Into<Entry>>, fill: Option<QueueFill>) {
        self.with_player(|p| p.play_shuffled(tracks, fill));
    }

    pub(super) fn smart_mix(&mut self) {
        self.with_player(Player::smart_mix);
    }

    /// Whatever was about to play doesn't: something else does.
    pub(super) fn drop_pending_play(&mut self) {
        self.play_pending = None;
        self.offline_play_pending = None;
        self.link_pending.take_if(|l| matches!(l, Link::Song { .. }));
    }

    pub(super) fn restore_session(&mut self, json: &str) {
        // The list it was started from is the window's, kept with the session.
        if let Some(list) = self.with_player(|p| p.restore_session(json)) {
            self.queue_list = Some(list);
        }
    }

    /// The session kept across launches, with the list the queue was started from.
    pub(super) fn session_json(&self) -> Option<String> {
        self.player.session_json_with(self.queue_list.as_ref())
    }

    /// Settings › Resume playback when the app opens, unless the app was opened with a
    /// link (see `logic`).
    pub(super) fn resume_on_open(&mut self) {
        // As Play does: a kept playlist waiting to start doesn't.
        if self.player.resume_at.is_some() && self.player.queue.index.is_some() && !self.jam.active() {
            self.offline_play_pending = None;
        }
        self.with_player(Player::resume_on_open);
    }

    pub(super) fn sync_server_queue(&mut self, refocused: bool, now: f64) {
        let may_ask = self.logged_in && self.smoke.is_none();
        self.with_player(|p| p.sync_server_queue(refocused, now, may_ask));
    }

    pub(super) fn set_sleep(&mut self, sleep: Option<Sleep>) {
        self.with_player(|p| p.set_sleep(sleep));
    }

    pub(super) fn sync_sleep(&mut self) {
        self.with_player(|p| p.sync_sleep(std::time::Instant::now()));
    }

    pub(super) fn play_current(&mut self) {
        self.with_player(Player::play_current);
    }

    pub(super) fn play_current_at(&mut self, at: Duration, report: bool) {
        self.with_player(|p| p.play_current_at(at, report));
    }

    pub(super) fn play_song_version(&mut self) {
        self.with_player(Player::play_song_version);
    }

    pub(super) fn play_music_video(&mut self) {
        self.with_player(Player::play_music_video);
    }

    pub(super) fn note_where_left(&mut self) {
        self.with_player(Player::note_where_left);
    }

    /// The playing track's title, artist and length for the system's media controls,
    /// with the listed track's art (what the app shows too).
    pub(super) fn show_in_media(&mut self, shown: &Track) {
        let Some(track) = self.player.current().cloned() else { return };
        let Some(m) = &mut self.media else { return };
        // Windows fetches a cover URL on its own, through its own proxy setting only.
        let by_url = matches!(crate::proxy::active(), crate::proxy::Setting::System);
        let art = backend::art_url(&track);
        m.set_track(&shown.title, &shown.artist_line(), shown.album.as_ref().map(|a| a.name.as_str()), art.as_deref().filter(|_| by_url), shown.duration);
        if !by_url && let Some(url) = art {
            self.fetch_media_cover(track.id.clone(), url);
        }
    }

    /// Lyrics and SponsorBlock segments for `playing`, which timing is its own.
    pub(super) fn refresh_lyrics(&mut self, playing: Track) {
        self.want_lyrics(playing);
        self.segments = None;
        self.request_segments();
    }

    /// `playing`'s lyrics are the ones to show, asked for when `ask_lyrics` says. The same
    /// song again keeps what it has, loaded or on its way; an empty answer (no lyrics, or
    /// a lookup that failed offline) is asked for again.
    fn want_lyrics(&mut self, playing: Track) {
        use super::lyrics_ask::Held;
        self.lyric_view.reset();
        let held = match &self.lyrics {
            Some((id, set)) if *id == playing.id => {
                if set.sources.is_empty() { Held::Empty } else { Held::Lyrics }
            }
            _ => Held::Nothing,
        };
        if self.lyrics_ask.want(playing, held, std::time::Instant::now()) {
            self.lyrics = None;
            self.lyrics_custom = false;
            self.lyrics_extras = None;
            self.extras_asked = None;
        }
    }

    /// Lyrics are on screen: now playing on them (or on a video, with its line), or the
    /// mini player in its lyrics mode. The mini player is the window itself, so neither
    /// shows while it's minimized or in the tray.
    pub(super) fn lyrics_on_screen(&self) -> bool {
        if self.window_hidden || self.player.current().is_none() {
            return false;
        }
        if self.mini.busy() {
            self.mini.lyrics_on()
        } else {
            self.np_open && (self.np_tab == super::NpTab::Lyrics || self.player.shown_video().is_some())
        }
    }

    /// Every frame: ask for the playing song's lyrics once they're due (see `lyrics_ask`).
    pub(super) fn ask_lyrics(&mut self, ctx: &egui::Context) {
        let now = std::time::Instant::now();
        let playing = self.player.playing() && !self.player.buffering;
        // Stalled midway (the download fell behind): not heard, and looked at again soon.
        let heard = self.lyrics_ask.moving(playing, self.audio.status.position(), now);
        if playing && !heard && self.lyrics_ask.waiting() {
            ctx.request_repaint_after(super::lyrics_ask::STALLED);
        }
        let seen = super::lyrics_ask::Seen { on_screen: self.lyrics_on_screen(), hidden: self.window_hidden, playing: heard };
        match self.lyrics_ask.poll(now, seen) {
            super::lyrics_ask::Due::Now(track) => {
                log::debug!("lyrics: asking for {} (on screen: {}, playing: {})", track.id, seen.on_screen, seen.playing);
                let edit = self.lyric_edits.of(&track.id);
                self.backend.request(Req::Lyrics { track, edit });
            }
            super::lyrics_ask::Due::After(wait) => ctx.request_repaint_after(wait),
            super::lyrics_ask::Due::Wait => {}
        }
    }

    /// Ask for `track`'s lyrics now, outside the usual wait (Settings, as a source is
    /// switched on): it isn't asked for a second time when it's due or wanted again.
    pub(super) fn ask_lyrics_now(&mut self, track: Track) {
        self.lyrics_ask.asked_elsewhere(&track.id, std::time::Instant::now());
        let edit = self.lyric_edits.of(&track.id);
        self.backend.request(Req::Lyrics { track, edit });
    }

    /// Keep the queue topped up so autoplay never stalls at the end; a playlist still
    /// coming in goes first.
    pub(super) fn top_up(&mut self) {
        self.with_player(Player::top_up);
    }

    pub(crate) fn set_eq(&self) {
        self.audio.set_eq(self.eq_on, &self.eq_gains, self.eq_no_clip);
    }

    /// Every frame: a jam starting or ending changes it too. Normal in a jam, where
    /// everyone hears the same song at the same moment (and no reverb, which is only
    /// for here: downloads don't get it either). Fast with the pitch kept, the
    /// transpose can only go so low; it's held there, so what's shown is what's heard.
    pub(super) fn sync_tempo(&mut self) {
        let normal = self.jam.active() || !self.tempo_on;
        if !normal {
            self.transpose = self.transpose.max(crate::audio::tempo::lowest_semitones(self.speed, self.keep_pitch));
        }
        self.audio.set_speed(if normal { 1.0 } else { self.speed });
        self.audio.set_keep_pitch(self.keep_pitch);
        self.audio.set_pitch(if normal { 0 } else { self.transpose });
        self.audio.set_reverb(if normal { 0 } else { self.reverb }, self.reverb_room);
    }

    /// Speed, transpose or reverb moved off normal.
    pub(super) fn tempo_changed(&self) -> bool {
        (self.speed - 1.0).abs() > 0.001 || self.transpose != 0 || self.reverb > 0
    }

    pub(crate) fn set_crossfade(&mut self) {
        self.with_player(Player::set_crossfade);
    }

    pub(crate) fn set_gapless(&mut self) {
        self.with_player(Player::set_gapless);
    }

    pub(super) fn sync_staged(&mut self) {
        self.with_player(Player::sync_staged);
    }

    pub(super) fn explicit_hidden(&mut self, t: &Track) -> bool {
        self.with_player(|p| p.explicit_hidden(t))
    }

    /// Applies Settings › Playback › Find speakers on your network: on, speakers are looked
    /// for; off, they're forgotten, and ones playing hand the music back to Windows' default
    /// device.
    pub(super) fn set_local_network(&mut self) {
        use crate::destination::{self, Destination};
        destination::set_allowed(self.local_network);
        if self.local_network {
            destination::discover();
        } else if self.destination.is_remote() {
            self.destination = Destination::default();
            self.destination_name.clear();
            self.audio.send(crate::audio::AudioCmd::SetDestination(Destination::default()));
        }
    }

    /// Settings › Playback › Show podcasts: Home and the library are asked for again, with
    /// or without them.
    pub(super) fn set_show_podcasts(&mut self) {
        crate::ytm::set_podcasts(self.show_podcasts);
        if !self.show_podcasts && self.page == super::Page::Library(super::LibTab::Podcasts) {
            self.page = super::Page::Library(super::LibTab::Playlists);
        }
        self.search = None;
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
    }

    /// Settings › Song info: what's on screen is asked for again in the new language.
    pub(super) fn set_locale(&mut self) {
        self.backend.set_locale(self.locale);
        self.search = None;
        self.scoped.clear();
        self.mood = None;
        self.lists.outdate();
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
    }

    /// Explicit songs hidden or shown again: queued ones go (all but the one playing; a
    /// jam guest's queue is the host's), and YouTube's Restricted Mode applies to what
    /// loads from now on.
    pub(super) fn set_hide_explicit(&mut self) {
        self.find.hide_explicit = self.player.settings.hide_explicit;
        self.with_player(Player::set_hide_explicit);
        self.backend.set_hide_explicit(self.player.settings.hide_explicit, self.restricted_mode);
    }

    /// Ask SponsorBlock about the playing song, when that's switched on.
    pub(super) fn request_segments(&mut self) {
        if !self.sponsorblock || self.segments.is_some() {
            return;
        }
        // What plays: a song version's segments are its own.
        let Some(video_id) = self.player.playing_id().map(str::to_owned) else { return };
        self.backend.request(Req::Segments { video_id });
    }

    /// Jump over a SponsorBlock segment once playback is inside it; one that runs to the
    /// end finishes the song. A guest in a jam follows the host, who does the skipping.
    pub(super) fn skip_segments(&mut self, ctx: &egui::Context, now: f64) {
        if !self.sponsorblock || self.jam.guest() || self.player.resume_at.is_some() || self.player.buffering || !self.player.playing() {
            return;
        }
        let Some((id, segs)) = &self.segments else { return };
        // A seek takes a moment to show in the position: don't send it twice.
        if self.player.playing_id() != Some(id.as_str()) || now - self.segment_skipped < 1.5 {
            return;
        }
        // The stream's own length: the song row's can be another cut's (the song's,
        // where the video plays), and a segment marked on another cut skips wrong.
        let Some(duration) = self.audio.status.duration().map(|d| d.as_secs_f64()) else { return };
        let pos = self.audio.status.position().as_secs_f64();
        // Not one an A-B loop starts in: picked to be heard, and skipped it'd only go back there.
        let from = self.ab_stretch().map(|(start, _)| start);
        let mut segs = segs.iter().filter(|s| s.fits(duration) && !from.is_some_and(|a| a >= s.start && a < s.end));
        let Some(seg) = segs.clone().find(|s| pos >= s.start && pos < s.end - 0.3).copied() else {
            // Wake up for the next one even when nothing else repaints.
            if let Some(next) = segs.find(|s| s.start > pos) {
                ctx.request_repaint_after(Duration::from_secs_f64(next.start - pos + 0.05));
            }
            return;
        };
        self.segment_skipped = now;
        log::info!("sponsorblock: skipping {:.1}–{:.1} s", seg.start, seg.end);
        match self.ab_stretch() {
            // With A-B repeat, a skip to its end or past goes back to its start, as reaching
            // the end would; any other stays in the song, which doesn't finish while it loops.
            Some((start, end)) if pos >= end || seg.end >= end => self.loop_back(start),
            None if seg.end >= duration - 1.0 => {
                if self.player.repeats_one() {
                    self.play_current();
                } else {
                    self.next();
                }
            }
            _ => self.audio.send(AudioCmd::Seek(Duration::from_secs_f64(seg.end))),
        }
    }

    pub(super) fn prefetch_next(&self) {
        self.player.prefetch_next();
    }

    pub(super) fn next(&mut self) {
        self.with_player(Player::next);
    }

    pub(super) fn skip_disliked(&mut self) {
        self.with_player(Player::skip_disliked);
    }

    pub(super) fn prev(&mut self) {
        self.with_player(Player::prev);
    }

    pub(super) fn seek_to(&mut self, at: Duration) {
        self.with_player(|p| p.seek_to(at));
    }

    pub(super) fn toggle(&mut self) {
        self.offline_play_pending = None;
        self.with_player(Player::toggle);
    }

    pub(super) fn toggle_shuffle(&mut self) {
        // Settings › Playback: an album shuffled leaves the songs already heard behind.
        let unplayed_only = self.shuffle_unplayed_albums && matches!(&self.queue_source, Some(crate::model::Target::Album(_)));
        self.with_player(|p| p.toggle_shuffle_with_history(unplayed_only));
    }
}
