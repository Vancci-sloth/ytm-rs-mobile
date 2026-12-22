//! The desktop's player (`crate::player`) as the app drives it: commands in, what it
//! asks for and how it stands out (`Event::Player`), and what the desktop window does
//! around it every frame (`tick`), the answers it waits for (`on_resp`, `on_audio`) and
//! its session, kept across launches in a file of the app's. What the system's media
//! controls show goes out as `Event::Media`, and what they ask for comes back through
//! `media_command`, as the desktop's `media.rs` and `ui::responses::pump` have it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::api::{Event, emit};
use crate::audio::{AudioCmd, AudioEvent, AudioHandle};
use crate::backend::{Backend, Req, Resp};
use crate::model::{Target, Track};
use crate::player::media::{MediaSync, Shown};
use crate::jam::Cmd;
use crate::player::jam::{Order, Session};
use crate::player::{CROSSFADE_MAX, Effect, Player, Repeat, Settings, Sleep};
use crate::player::queue::QueueList;

mod lyrics;
mod media_cover;
mod videos;
pub(crate) use videos::{ambient_light, animated_covers, fill as video_fill, quality as video_quality};

pub(crate) struct Play {
    player: Mutex<Player>,
    /// Listen together's room (the desktop's `App::jam`), locked after the player.
    jam: Mutex<Session>,
    media: Mutex<MediaSide>,
    backend: Backend,
    audio: AudioHandle,
    file: PathBuf,
    started: Instant,
    /// The last state the app was told, so it's told again only when it changed.
    told: Mutex<Told>,
    /// The session as last written, so it's written again only when it changed.
    kept: Mutex<u64>,
    saved_at: Mutex<Instant>,
    cover: Mutex<Cover>,
    /// What the queue was started from (the desktop's `queue_source`): the album, playlist
    /// or artist whose page shows Pause while it plays.
    source: Mutex<Option<Target>>,
    /// The song list the queue was started from (the desktop's `queue_list`), kept with the
    /// session: a tap on the song playing in another list plays it again from there.
    list: Mutex<Option<QueueList>>,
    /// The song each playlist was played up to, for its Resume (`App::left_lists`).
    left_lists: Mutex<crate::player::resume::Lists>,
    /// Counts the player's `DropPendingPlay`s: a play waiting for its list since an
    /// earlier count doesn't start any more.
    drops: AtomicU64,
    /// The playing song's lyrics, and the listener's lyrics settings.
    sung: Mutex<Sung>,
    lyric_prefs: Mutex<crate::ui::lyric_prefs::Prefs>,
    /// When the lyrics are asked for, their edits, and Search lyrics (`lyrics.rs`).
    asking: Mutex<lyrics::Asking>,
    /// What Last.fm and ListenBrainz were last told (`App::scrobble`).
    scrobbling: Mutex<crate::scrobbling::Scrobbling>,
    /// Your Recap's own count of what's been played.
    listening: Mutex<crate::listening::Listening>,
    /// The music video, the animated cover and SponsorBlock's segments (`videos.rs`).
    videos: Mutex<videos::Videos>,
    /// Now playing is open: the Song/Video switch is looked into only then, as the
    /// desktop does while drawing it.
    np_open: std::sync::atomic::AtomicBool,
    /// When the A-B loop's end comes (`Player::keep_looping`): the events loop wakes for it.
    loop_due: Mutex<Option<Instant>>,
    /// The audio engine works out the visualizer's bands (`sync_spectrum`).
    spectrum: std::sync::atomic::AtomicBool,
}

/// What the app was last told of the player: the state without its queue, and the queue by
/// its key (`queue_key`). The queue is most of a state's size and seldom what changed.
#[derive(Default)]
struct Told {
    state: String,
    queue: Option<u64>,
}

/// The playing song's lyrics as the desktop window keeps them (`lyrics`, `lyrics_extras`,
/// `extras_asked`): asked for as a song starts (`Effect::RefreshLyrics`).
#[derive(Default, Clone)]
pub(crate) struct Sung {
    /// Counts the songs they're asked for: the lyrics view starts over for each.
    pub revision: u64,
    pub lyrics: Option<Arc<(String, crate::lyrics::LyricsSet)>>,
    pub extras: Option<Arc<(String, String, String, crate::translate::Extras)>>,
    asked: Option<(String, String, String)>,
    /// The lyrics are the ones picked or imported for the song (`lyrics_custom`).
    pub custom: bool,
    /// Counts the lyrics romanization and translation are asked for (`lyrics_extras_gen`):
    /// an answer about lyrics picked anew or reset meanwhile is left out.
    extras_gen: u64,
    /// Counts what changed of all this (`Sung::drawn`).
    changes: u64,
}

/// Settings › Lyrics › Romanization.
pub(crate) fn show_roman() -> bool {
    crate::settings::flag("show_roman", true)
}

/// Settings › Lyrics › Translation.
pub(crate) fn show_trans() -> bool {
    crate::settings::flag("show_trans", true)
}

/// The playing song's cover colours, as the desktop keeps them (`track_art`, `art_key`,
/// `accent`): asked for as a song starts (`Effect::RequestArt`), sampled by `art.rs`.
struct Cover {
    /// The song they're for.
    key: Option<String>,
    /// `key`'s song got no cover: asked again next time, in case it was the network.
    uncovered: bool,
    /// The cover colours showing: the last song's until the next one's come.
    art: crate::art::Art,
    /// Counts the colours shown, and when (`Play::now`) they last changed: the background
    /// crossfades to them from then (the desktop's `art_changed`).
    revision: u64,
    changed: f64,
}

impl Cover {
    /// `clip`: an animated cover's colours, which stand in for the still cover's.
    fn json(&self, clip: Option<&crate::art::Art>) -> Value {
        let art = clip.unwrap_or(&self.art);
        json!({
            "id": self.key,
            "accent": crate::look::hex(art.accent),
            "brightness": art.brightness,
        })
    }
}

/// See [`Play::scene`].
pub(crate) struct SceneState {
    pub revision: u64,
    pub art: crate::art::Art,
    pub changed: f64,
    pub playing: bool,
    pub level: f32,
}

/// What's kept across launches: the desktop keeps the same in app.ron.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Kept {
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    resume_points: Option<String>,
    #[serde(default)]
    repeat: Option<String>,
    #[serde(default)]
    settings: Option<Value>,
    /// Where each playlist was left, as the desktop keeps it.
    #[serde(default)]
    playlist_left_at: Option<String>,
}

/// The desktop's defaults, for settings never changed (ui/mod.rs reads app.ron the same way).
fn default_settings() -> Settings {
    Settings {
        autoplay: true,
        smart_shuffle: false,
        play_songs: true,
        show_video: false,
        hide_explicit: false,
        gapless: true,
        crossfade: false,
        crossfade_secs: 5,
        crossfade_skips: false,
        backup_stream: false,
        pick_up_queue: true,
    }
}

fn apply_settings(s: &mut Settings, v: &Value) {
    let flag = |key: &str, to: &mut bool| {
        if let Some(b) = v.get(key).and_then(Value::as_bool) {
            *to = b;
        }
    };
    flag("autoplay", &mut s.autoplay);
    flag("smartShuffle", &mut s.smart_shuffle);
    flag("playSongs", &mut s.play_songs);
    flag("showVideo", &mut s.show_video);
    flag("hideExplicit", &mut s.hide_explicit);
    flag("gapless", &mut s.gapless);
    flag("crossfade", &mut s.crossfade);
    flag("crossfadeSkips", &mut s.crossfade_skips);
    flag("backupStream", &mut s.backup_stream);
    flag("pickUpQueue", &mut s.pick_up_queue);
    if let Some(n) = v.get("crossfadeSecs").and_then(Value::as_u64) {
        s.crossfade_secs = (n as u32).clamp(1, CROSSFADE_MAX);
    }
}

fn settings_json(s: &Settings) -> Value {
    json!({
        "autoplay": s.autoplay,
        "smartShuffle": s.smart_shuffle,
        "playSongs": s.play_songs,
        "showVideo": s.show_video,
        "hideExplicit": s.hide_explicit,
        "gapless": s.gapless,
        "crossfade": s.crossfade,
        "crossfadeSecs": s.crossfade_secs,
        "crossfadeSkips": s.crossfade_skips,
        "backupStream": s.backup_stream,
        "pickUpQueue": s.pick_up_queue,
    })
}

fn repeat_name(r: Repeat) -> &'static str {
    match r {
        Repeat::Off => "off",
        Repeat::All => "all",
        Repeat::One => "one",
    }
}

fn repeat_of(name: &str) -> Repeat {
    match name {
        "all" => Repeat::All,
        "one" => Repeat::One,
        _ => Repeat::Off,
    }
}

/// How often the player is looked after, where the desktop does it every frame.
pub(crate) const TICK: Duration = Duration::from_millis(200);
/// How often the session is saved while the app runs (eframe's autosave interval).
const SAVE_EVERY: Duration = Duration::from_secs(30);

impl Play {
    pub(crate) fn new(backend: Backend, audio: crate::audio::AudioHandle, data_dir: &Path) -> Self {
        let file = data_dir.join("player.json");
        let kept: Kept = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut settings = default_settings();
        if let Some(v) = &kept.settings {
            apply_settings(&mut settings, v);
        }
        backend.set_backup_stream(settings.backup_stream);
        backend.set_hide_explicit(settings.hide_explicit, crate::settings::restricted_mode());
        let repeat = kept.repeat.as_deref().map_or(Repeat::Off, repeat_of);
        let resume = kept.resume_points.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
        let mut player = Player::new(backend.clone(), audio.clone(), settings, repeat, resume);
        player.set_gapless();
        player.set_crossfade();
        // The list it was started from is kept with the session (`playback::restore_session`).
        let list = kept.session.as_deref().and_then(|s| player.restore_session(s));
        Self {
            player: Mutex::new(player),
            jam: Mutex::new(Session::named(crate::settings::get("jam_name").unwrap_or_default())),
            // MediaSession's controllers count the position on while playing, as Windows does.
            media: Mutex::new(MediaSide { sync: MediaSync::new(), told_queue: None, told: None, backend: backend.clone(), cover: Default::default() }),
            backend,
            audio,
            file,
            started: Instant::now(),
            told: Mutex::default(),
            kept: Mutex::new(0),
            saved_at: Mutex::new(Instant::now()),
            // The desktop's colours before any cover: red, over the idle backdrop.
            cover: Mutex::new(Cover { key: None, uncovered: false, art: crate::art::idle(), revision: 0, changed: -10.0 }),
            source: Mutex::new(None),
            list: Mutex::new(list),
            left_lists: Mutex::new(kept.playlist_left_at.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default()),
            drops: AtomicU64::new(0),
            sung: Mutex::new(Sung::default()),
            scrobbling: Mutex::default(),
            listening: Mutex::new(crate::listening::Listening::load(data_dir.join("listening.json"))),
            lyric_prefs: Mutex::new({
                let p = crate::ui::lyric_prefs::Prefs::load(&crate::settings::get);
                p.share();
                // Settings › Lyrics › Lyrics font (the desktop keeps it as `lyric_font` too).
                crate::theme::set_lyric_font_choice(&crate::settings::get("lyric_font").unwrap_or_default());
                p
            }),
            asking: Mutex::default(),
            videos: Mutex::default(),
            np_open: std::sync::atomic::AtomicBool::new(false),
            loop_due: Mutex::new(None),
            spectrum: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Look at the player, changing nothing: unlike `with`, no state is worked out after.
    pub(crate) fn read<R>(&self, f: impl FnOnce(&Player) -> R) -> R {
        f(&self.player.lock().unwrap())
    }

    /// Do `f` with the player, then tell the app what it asked for and how it stands now.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut Player) -> R) -> R {
        self.with_room(|p, _| f(p))
    }

    /// `with`, the Listen together room too: the player plays as the room has it.
    pub(crate) fn with_room<R>(&self, f: impl FnOnce(&mut Player, &mut Session) -> R) -> R {
        self.with_queue(true, f)
    }

    /// `with_room`; `touched` is false for what leaves the queue's songs as they are (the
    /// tick), which spares going through all of them to see whether one changed.
    fn with_queue<R>(&self, touched: bool, f: impl FnOnce(&mut Player, &mut Session) -> R) -> R {
        let np = NpState { no_lyrics: self.no_lyrics(), fullbleed: self.fullbleed() };
        let (r, effects, state, key, queue, media) = {
            let mut p = self.player.lock().unwrap();
            let mut room = self.jam.lock().unwrap();
            p.jam = room.role();
            let r = f(&mut p, &mut room);
            let effects = p.take_effects_with(&mut room);
            p.jam = room.role();
            let jam = jam_json(&room);
            drop(room);
            if effects.iter().any(|e| matches!(e, Effect::RequestArt)) {
                self.request_art(&p);
            }
            for e in &effects {
                match e {
                    Effect::ForgetQueueSource => {
                        *self.source.lock().unwrap() = None;
                        *self.list.lock().unwrap() = None;
                    }
                    // A playlist's Resume goes on from the song the queue started from it got to.
                    Effect::ListPlace(id) => {
                        if let Some(Target::Playlist(list)) = &*self.source.lock().unwrap() {
                            self.left_lists.lock().unwrap().note(list, id);
                        }
                    }
                    Effect::DropPendingPlay => {
                        self.drops.fetch_add(1, Ordering::Relaxed);
                    }
                    // A guest's queue is the host's: what was about to play here doesn't.
                    Effect::RoomQueue => {
                        *self.source.lock().unwrap() = None;
                        *self.list.lock().unwrap() = None;
                        self.drops.fetch_add(1, Ordering::Relaxed);
                    }
                    Effect::RefreshLyrics(playing) => self.refresh_lyrics(playing),
                    Effect::PlayContinues { from, to } => self.scrobbling.lock().unwrap().play_continues(*from, *to),
                    _ => {}
                }
            }
            let source = self.source.lock().unwrap().clone().filter(|_| !p.queue.plays_elsewhere());
            let last = self.told.lock().unwrap().queue;
            let key = last.filter(|_| !touched).unwrap_or_else(|| queue_key(&p));
            let media = self.media.lock().unwrap().follow(&p, &self.audio, &effects, key);
            let clip = p.current_id().and_then(|id| self.clip_colours(id));
            let cover = self.cover.lock().unwrap().json(clip.as_ref());
            let video = video_json(&mut p, self.np_open.load(Ordering::Relaxed), self.video_height());
            let state = state_json(&p, cover, source, video, crate::play_on::button(&self.audio), jam, np);
            let queue = (last != Some(key)).then(|| queue_json(&p));
            (r, effects, state, key, queue, media)
        };
        if let Some(state) = media {
            emit(Event::Media { state });
        }
        for e in effects {
            if let Some(json) = effect_json(e) {
                emit(Event::Player { json });
            }
        }
        let mut told = self.told.lock().unwrap();
        match queue {
            Some(queue) => {
                // The state's object, with the queue's fields in it.
                let body = state.strip_suffix('}').unwrap_or(&state);
                emit(Event::Player { json: format!("{body},{queue}}}") });
                *told = Told { state, queue: Some(key) };
            }
            // Another thread told another queue meanwhile: the next look tells this one.
            None if told.queue != Some(key) => {}
            None if told.state != state => {
                emit(Event::Player { json: state.clone() });
                told.state = state;
            }
            None => {}
        }
        r
    }

    /// A command from the app, as JSON (`{"type": "Next"}`…).
    pub(crate) fn command(&self, json: &str) -> anyhow::Result<()> {
        let v: Value = serde_json::from_str(json)?;
        let kind = v.get("type").and_then(Value::as_str).ok_or_else(|| anyhow::anyhow!("`type` missing"))?.to_owned();
        let tracks = |key: &str| -> anyhow::Result<Vec<Track>> { Ok(serde_json::from_value(v.get(key).cloned().unwrap_or(Value::Array(vec![])))?) };
        let track = |key: &str| -> anyhow::Result<Track> { Ok(serde_json::from_value(v.get(key).cloned().ok_or_else(|| anyhow::anyhow!("`{key}` missing"))?)?) };
        let index = |key: &str| v.get(key).and_then(Value::as_u64).unwrap_or(0) as usize;
        match kind.as_str() {
            // A list played from one of its songs (a row tapped).
            // In someone else's room, what would change its playback goes to the host
            // (`jam::guest_action`).
            "PlayList" if self.jam_guest() => {
                let (list, start) = (tracks("tracks")?, index("start"));
                self.with_room(|p, s| p.jam_guest_play(s, list, start));
            }
            "PlayShuffled" if self.jam_guest() => toast(crate::tr!("jam-add-one").into()),
            "StartRadio" if self.jam_guest() => {
                let track = track("track")?;
                self.with_room(|p, s| p.jam_request(s, Cmd::Add { track }));
            }
            "QueueJump" if self.jam_guest() => {
                let index = index("index");
                self.with_room(|p, s| p.jam_request(s, Cmd::Jump { index }));
            }
            "Seek" if self.jam_guest() => {
                let pos = v.get("ms").and_then(Value::as_u64).unwrap_or(0);
                self.with_room(|p, s| p.jam_request(s, Cmd::Seek { pos }));
            }
            "PlayList" => {
                let (list, start) = (tracks("tracks")?, index("start"));
                if list.get(start).is_some_and(|t| self.with(|p| p.explicit_hidden(t))) {
                    return Ok(());
                }
                self.with(|p| p.play_list(list, start));
            }
            "PlayShuffled" => {
                let list = tracks("tracks")?;
                self.with(|p| p.play_shuffled(list, None));
            }
            // A song played on its own: its radio follows (Action::Open(Song) on the desktop).
            "StartRadio" => {
                let t = track("track")?;
                if self.with(|p| p.explicit_hidden(&t)) {
                    return Ok(());
                }
                let mix = v.get("mix").and_then(Value::as_str).map(str::to_owned);
                self.with(|p| p.start_radio(t, mix));
            }
            // A queue row: as Action::QueueJump does.
            "QueueJump" => {
                let i = index("index");
                self.with(|p| {
                    if i < p.queue.entries.len() {
                        p.queue.index = Some(i);
                        p.queue.drop_explicit();
                        p.picked = true;
                        p.play_current();
                    }
                });
            }
            "Toggle" => self.with(Player::toggle),
            "Next" => self.with(Player::next),
            "Prev" => self.with(Player::prev),
            "Seek" => {
                let at = Duration::from_millis(v.get("ms").and_then(Value::as_u64).unwrap_or(0));
                self.with(|p| p.seek_to(at));
            }
            "ToggleShuffle" => {
                let unplayed_only = self.shuffles_unplayed();
                self.with(|p| p.toggle_shuffle_with_history(unplayed_only));
            }
            // The Repeat button: off, all, one (or the one asked for).
            "Repeat" => self.with(|p| {
                p.queue.repeat = v.get("mode").and_then(Value::as_str).map_or(p.queue.repeat.next(), repeat_of);
            }),
            "PlaySongVersion" => self.with(Player::play_song_version),
            // Settings › Music videos › Show music videos: the default for new plays, not
            // the switch's choice for this one (`Action::ToggleVideo`).
            "ToggleVideo" => self.with(|p| {
                p.settings.show_video = !p.settings.show_video;
                // Its song is playing: a video only stays in time with its own audio. A
                // song's music video goes with Video off; Video on leaves a song be.
                if p.settings.show_video == p.current().is_some_and(Track::has_video) {
                    p.play_listed_upload();
                } else if !p.settings.show_video && p.current().is_some_and(|t| t.music_video) && p.settings.play_songs && !p.jam.active() {
                    p.play_song_version();
                }
                // Set here, it speaks for this play too; an earlier switch choice gives way.
                p.video_choice = None;
            }),
            // The Song/Video switch, on a song's music video or a music video itself. The
            // choice is for this play only: the setting stays as it was (`Action::SongVideo`).
            "SongVideo" => {
                let video = v.get("video").and_then(Value::as_bool).unwrap_or(false);
                self.with(|p| {
                    if video == p.current().is_some_and(Track::has_video) {
                        p.play_listed_upload();
                    } else if video {
                        p.play_music_video();
                    } else {
                        p.play_song_version();
                    }
                });
            }
            // Settings › Music videos › Video quality, and the video's own menu.
            "VideoQuality" => {
                let h = v.get("height").and_then(Value::as_u64).unwrap_or(720) as u32;
                if crate::video::QUALITIES.contains(&h) {
                    self.set_video_quality(h);
                    self.with(|_| ());
                }
            }
            // The video's full screen: Fill the screen, or Fit to screen.
            "VideoFill" => {
                crate::settings::put_flag("video_fill", v.get("on").and_then(Value::as_bool).unwrap_or(false));
                self.with(|_| ());
            }
            // A-B repeat, from a long press on Now playing's seek line (`ab_loop::loop_menu`):
            // a loop from or to `secs`, or none. Not for a jam's guests (the player says no).
            "LoopStart" | "LoopEnd" => {
                let secs = v.get("secs").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as f32;
                if kind == "LoopStart" {
                    self.with(|p| p.loop_start_at(secs));
                } else {
                    self.with(|p| p.loop_end_at(secs));
                }
            }
            "LoopClear" => self.with(Player::loop_clear),
            "PlayMusicVideo" => self.with(Player::play_music_video),
            "PlayListedUpload" => self.with(Player::play_listed_upload),
            // `minutes`, or `songEnd`, or neither to call it off.
            "Sleep" => {
                let sleep = match (v.get("minutes").and_then(Value::as_u64), v.get("songEnd").and_then(Value::as_bool)) {
                    (Some(m), _) => Some(Sleep::At(Instant::now() + Duration::from_secs(m * 60))),
                    (None, Some(true)) => Some(Sleep::SongEnd),
                    _ => None,
                };
                self.with(|p| p.set_sleep(sleep));
            }
            "Settings" => {
                let backend = &self.backend;
                self.with(|p| {
                    let before = p.settings.clone();
                    apply_settings(&mut p.settings, &v);
                    let s = p.settings.clone();
                    // Smart shuffle on mixes a radio's songs in now; off takes them out.
                    if s.smart_shuffle != before.smart_shuffle {
                        if s.smart_shuffle {
                            p.smart_mix();
                        } else {
                            p.queue.drop_mixed();
                        }
                    }
                    if s.gapless != before.gapless {
                        p.set_gapless();
                    }
                    if s.crossfade != before.crossfade || s.crossfade_secs != before.crossfade_secs {
                        p.set_crossfade();
                    }
                    if s.hide_explicit != before.hide_explicit {
                        backend.set_hide_explicit(s.hide_explicit, crate::settings::restricted_mode());
                        p.set_hide_explicit();
                    }
                    if s.backup_stream != before.backup_stream {
                        backend.set_backup_stream(s.backup_stream);
                    }
                });
                self.save();
            }
            // Settings › Resume playback when the app opens.
            "ResumeOnOpen" => self.with(Player::resume_on_open),
            // The app's JavaScript started again (a reload, the activity back while the
            // music played on): it's told how the player stands, changed or not.
            "State" => {
                *self.told.lock().unwrap() = Told::default();
                self.with(|_| ());
            }
            // Listen together's page (`jam::page`): start a room, join one, leave it.
            "JamStart" => {
                let name = str_arg(&v, "name");
                self.with_room(|p, s| p.jam_start(s, None, name));
            }
            "JamJoin" => {
                let (code, name) = (str_arg(&v, "code"), str_arg(&v, "name"));
                self.with_room(|p, s| p.jam_join(s, &code, name));
            }
            "JamLeave" => self.with_room(Player::jam_leave),
            // The code typed on the page: a mistake shown under it goes as it changes.
            "JamCode" => {
                let code = str_arg(&v, "code");
                self.with_room(|_, s| {
                    s.code_input = code;
                    s.error = None;
                });
            }
            // The name others see, kept for next time.
            "JamName" => {
                let name: String = str_arg(&v, "name").chars().take(32).collect();
                crate::settings::put("jam_name", name.clone());
                self.with_room(|_, s| s.name = name);
            }
            // The host's switches: guests may add songs, control playback.
            "JamControl" => {
                let (on, queue) = (v.get("control").and_then(Value::as_bool), v.get("queue").and_then(Value::as_bool));
                self.with_room(|_, s| s.set_control(on.unwrap_or(s.control), queue.unwrap_or(s.queue)));
            }
            "JamOrder" => {
                let order = if v.get("order").and_then(Value::as_str) == Some("listener") { Order::ByListener } else { Order::Added };
                self.with_room(|p, s| p.jam_set_order(s, order));
            }
            "JamShuffleOnce" => self.with_room(Player::jam_shuffle_once),
            // The host's cap on songs each guest has waiting: a number, or null for none.
            "JamGuestWaiting" => {
                let cap = match v.get("songs").and_then(Value::as_u64) {
                    Some(n) => crate::jam::GuestCap::songs(u32::try_from(n).unwrap_or(u32::MAX)),
                    None => crate::jam::GuestCap::UNLIMITED,
                };
                self.with_room(|_, s| s.guest_waiting = cap);
            }
            // The app put the room's link or code on the clipboard.
            "JamCopied" => toast(if v.get("link").and_then(Value::as_bool).unwrap_or(false) { crate::tr!("status-link-copied") } else { crate::tr!("jam-code-copied") }.into()),
            other => anyhow::bail!("unknown player command {other}"),
        }
        Ok(())
    }

    /// What the system's media controls asked for (the notification, the lock screen,
    /// headphones, a car), as the desktop takes it from its own (`ui::responses::pump`).
    pub(crate) fn media_command(&self, cmd: MediaCommand) {
        let audio = &self.audio;
        let unplayed_only = self.shuffles_unplayed();
        self.with(|p| match cmd {
            MediaCommand::Play | MediaCommand::Pause if p.jam.guest() => p.toggle(),
            MediaCommand::Play if p.resume_at.is_some() => p.toggle(),
            MediaCommand::Play => audio.send(AudioCmd::Resume),
            MediaCommand::Pause | MediaCommand::Stop => audio.send(AudioCmd::Pause),
            MediaCommand::Toggle => p.toggle(),
            MediaCommand::Next => p.next(),
            MediaCommand::Previous => p.prev(),
            // Seeks go the way the seek bar's do, and none without a length to keep them in.
            MediaCommand::SeekTo { ms } => {
                let len = audio.status.duration().or(p.current().and_then(|t| t.duration).map(|d| Duration::from_secs(d as u64)));
                if let Some(len) = len {
                    p.seek_to(Duration::from_millis(ms).min(len));
                }
            }
            // A song picked from the queue a car or watch shows, as a queue row does.
            MediaCommand::Jump { index } => {
                let i = index as usize;
                if i < p.queue.entries.len() {
                    p.queue.index = Some(i);
                    p.queue.drop_explicit();
                    p.picked = true;
                    p.play_current();
                }
            }
            MediaCommand::SetShuffle { on } => {
                if on != p.queue.shuffled() {
                    p.toggle_shuffle_with_history(unplayed_only);
                }
            }
            MediaCommand::SetRepeat { mode } => p.queue.repeat = repeat_of(&mode),
        });
    }

    /// A backend answer: the player takes the ones about what it plays, and the rest go
    /// on to the app.
    pub(crate) fn on_resp(&self, r: Resp) -> Option<Resp> {
        match r {
            Resp::Radio { seed, tracks, smart, ask } => self.with(|p| p.on_radio(seed, tracks, smart, ask)),
            Resp::RadioFailed { ask } => self.with(|p| p.radio_failed(ask)),
            Resp::SongDetails(t) => self.with(|p| p.on_song_details(t)),
            Resp::PlayingAs { generation, listed, song } => self.with(|p| p.on_playing_as(generation, listed, song)),
            Resp::StagedSong { generation, listed, song } => self.with(|p| p.on_staged_song(generation, listed, song)),
            Resp::MusicVideo { song, video } => self.with(|p| {
                p.music_videos.insert(song, video);
            }),
            Resp::VideoStream { video_id, max_height, stream } => self.on_video_stream(video_id, max_height, stream),
            Resp::Canvas { video_id, clip } => self.on_canvas(video_id, clip),
            Resp::Segments { video_id, segments } => self.on_segments(video_id, segments),
            Resp::PlayError { generation, msg, offer_backup_at } => {
                let logged_in = self.backend.is_logged_in();
                self.with(|p| p.on_play_error(generation, msg, offer_backup_at, logged_in));
            }
            Resp::ServerQueue(q) => self.with(|p| p.adopt_server_queue(q)),
            // The lyrics and what's done with them (`lyrics.rs`).
            Resp::Lyrics { video_id, lyrics, custom, edit } => self.on_lyrics(video_id, lyrics, custom, edit),
            Resp::LyricsExtras { video_id, source, target, extras, generation } => self.on_lyric_extras(video_id, source, target, extras, generation),
            Resp::CustomLyricsSaved { video_id, lyrics, edit } => self.on_custom_lyrics(video_id, lyrics, edit),
            Resp::ManualLyricsSearch { video_id, generation, results } => self.on_lyrics_search(video_id, generation, results),
            Resp::UnisonCredit { video_id, credits } => self.on_unison_credit(video_id, credits),
            Resp::Art { key, art } => {
                let current = self.player.lock().unwrap().current_id().map(str::to_owned);
                {
                    let mut c = self.cover.lock().unwrap();
                    // An older request's failure doesn't take away a cover already showing.
                    let covered = c.key.as_deref() == Some(key.as_str()) && !c.uncovered;
                    if current.as_deref() == Some(key.as_str()) && (art.is_some() || !covered) {
                        c.uncovered = art.is_none();
                        // No cover: the idle backdrop's colours, not the song before's (#356).
                        let mut art = art.unwrap_or_else(crate::art::idle);
                        crate::art::soften(&mut art, crate::preset::active().background.blur_passes.saturating_sub(6));
                        c.art = art;
                        c.key = Some(key);
                        c.revision += 1;
                        c.changed = self.now();
                    }
                }
                self.with(|_| ());
            }
            other => return Some(other),
        }
        None
    }

    /// A song starts: its lyrics are the ones wanted, asked for once they're due (the
    /// desktop's `refresh_lyrics`).
    fn refresh_lyrics(&self, playing: &Track) {
        self.want_lyrics(playing);
        // SponsorBlock's segments are timed to what plays too.
        self.refresh_segments();
    }

    /// Now playing's cover filling the screen behind it, where the theme has one
    /// (`nowplaying::backdrop`): how bright it's drawn, in hundredths, and the theme's
    /// crossfade to the next song's (its delay and length, in seconds). Not through
    /// `look::drawing`, whose lock a surface holds while it may seek.
    fn fullbleed(&self) -> Value {
        let look = crate::preset::active();
        let b = &look.background;
        if !b.fullbleed(false) {
            return Value::Null;
        }
        let state = self.scene();
        let s = crate::look::scene(&crate::look::choices(), look, &state);
        if s.flat_bg {
            return Value::Null;
        }
        let d = crate::scene::NpDim::new(&s, false, self.on_video());
        json!({
            "light": (d.fullbleed_level * d.readable * 100.0).round() / 100.0,
            "fade": b.fullbleed_fade.then_some([b.crossfade_delay, b.crossfade_secs]),
        })
    }

    /// The lyrics have come, and no source that's on has any (the desktop's `no_lyrics`).
    fn no_lyrics(&self) -> bool {
        let sung = self.sung();
        sung.lyrics.is_some() && self.lyric_prefs(|p| sung.shown(p).is_none())
    }

    /// Romanization and translation of the lyrics shown, once (`request_lyric_extras`).
    pub(crate) fn request_lyric_extras(&self) {
        let prefs = self.lyric_prefs.lock().unwrap();
        let mut s = self.sung.lock().unwrap();
        let Some(sung) = s.lyrics.clone() else { return };
        let (id, set) = &*sung;
        let Some(l) = s.shown(&prefs).and_then(|p| set.get(p)) else { return };
        // Numbered, so an answer about lyrics picked anew (or reset) meanwhile is left out.
        let Some((want, req)) = crate::ui::lyric_prefs::extras_request(show_roman(), show_trans(), &prefs.target, id, l, s.extras_gen) else { return };
        if s.asked.as_ref() == Some(&want) {
            return;
        }
        s.asked = Some(want);
        if let Some(r) = req {
            self.backend.request(r);
        }
    }

    /// The playing song's lyrics.
    pub(crate) fn sung(&self) -> Sung {
        self.sung.lock().unwrap().clone()
    }

    /// Change the listener's lyrics settings.
    pub(crate) fn lyric_prefs_mut<R>(&self, f: impl FnOnce(&mut crate::ui::lyric_prefs::Prefs) -> R) -> R {
        f(&mut self.lyric_prefs.lock().unwrap())
    }

    /// The playing song's lyrics asked for again (a source switched on).
    pub(crate) fn refetch_lyrics(&self) {
        let track = {
            let p = self.player.lock().unwrap();
            p.playing_as().or_else(|| p.current()).cloned()
        };
        if let Some(t) = track {
            self.ask_lyrics_now(t);
        }
    }

    /// `f` with the listener's lyrics settings.
    pub(crate) fn lyric_prefs<R>(&self, f: impl FnOnce(&crate::ui::lyric_prefs::Prefs) -> R) -> R {
        f(&self.lyric_prefs.lock().unwrap())
    }

    /// Where the song audibly is (the device plays what it's handed a buffer later),
    /// whether it plays, and how fast; and how late the device plays.
    pub(crate) fn heard(&self) -> (f64, bool, f64, f64) {
        let playing = self.player.lock().unwrap().playing();
        let s = &self.audio.status;
        let latency = s.lyric_latency().as_secs_f64();
        (s.position_smooth().as_secs_f64() - latency, playing, s.speed() as f64, latency)
    }

    /// A line of the lyrics shown, or all of them (`line` none), as text to copy: the
    /// desktop's Copy lyric line and Copy lyrics.
    pub(crate) fn lyric_text(&self, line: Option<usize>) -> Option<String> {
        let sung = self.sung();
        self.lyric_prefs(|p| {
            let (_, lyrics) = sung.chosen(p)?;
            match line {
                Some(i) => lyrics.lines.get(i).filter(|l| !l.instrumental).map(crate::lyrics::line_words).filter(|w| !w.is_empty()),
                None => Some(crate::lyrics::copy_text(lyrics)),
            }
        })
    }

    /// The playing song's cover colours, as the desktop's `request_art`: once a song, again
    /// for one that got none.
    fn request_art(&self, p: &Player) {
        let Some(track) = p.current() else { return };
        let c = self.cover.lock().unwrap();
        if c.key.as_deref() == Some(track.id.as_str()) && !c.uncovered {
            return;
        }
        self.backend.request(Req::Art { key: track.id.clone(), url: crate::backend::art_url(track) });
    }

    /// The cover's colours again, for a theme picked (`settings_themes`: what a theme
    /// does to the art is done as it arrives).
    pub(crate) fn refresh_art(&self) {
        self.cover.lock().unwrap().key = None;
        let p = self.player.lock().unwrap();
        self.request_art(&p);
    }

    /// The accent sampled from the cover showing (the theme's accent when it's "cover").
    pub(crate) fn cover_accent(&self) -> egui::Color32 {
        self.cover.lock().unwrap().art.accent
    }

    /// A Last.fm or ListenBrainz account connected or gone: the play is told again.
    pub(crate) fn reset_scrobbling(&self) {
        self.scrobbling.lock().unwrap().reset();
    }

    /// The visualizer's bands, as the audio engine has them now.
    pub(crate) fn spectrum(&self) -> Vec<f32> {
        self.audio.status.spectrum().to_vec()
    }

    /// Seconds since the core started: the clock the background is drawn on.
    pub(crate) fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// What the background is drawn from: the cover's colours (with their count and when
    /// they changed, on [`Self::now`]'s clock), whether music plays and how loud it is now.
    pub(crate) fn scene(&self) -> SceneState {
        // One lock at a time: the player's is taken before the cover's elsewhere.
        let (playing, current) = {
            let p = self.player.lock().unwrap();
            (p.playing(), p.current_id().map(str::to_owned))
        };
        // An animated cover's colours while it's up (`cover_colours`).
        let clip = current.and_then(|id| self.clip_colours(&id));
        let c = self.cover.lock().unwrap();
        SceneState { revision: c.revision, art: clip.unwrap_or_else(|| c.art.clone()), changed: c.changed, playing, level: self.audio.status.level() }
    }

    /// The queue now plays from `source` (an album, playlist or artist), or nothing in
    /// particular, as the desktop's `queue_source` is set as a play starts. The song list
    /// it was started from is that too, unless `set_list` says otherwise after.
    pub(crate) fn set_source(&self, source: Option<Target>) {
        *self.list.lock().unwrap() = source.as_ref().and_then(QueueList::of);
        *self.source.lock().unwrap() = source;
    }

    /// The song list the queue was started from (`App::queue_list`): History, Uploads or
    /// Downloads, which no page source names.
    pub(crate) fn set_list(&self, list: Option<QueueList>) {
        *self.list.lock().unwrap() = list;
    }

    pub(crate) fn list(&self) -> Option<QueueList> {
        self.list.lock().unwrap().clone()
    }

    /// The song playlist `id` was played up to and left at, for its Resume.
    pub(crate) fn left_at(&self, id: &str) -> Option<String> {
        self.left_lists.lock().unwrap().at(id).map(str::to_owned)
    }

    pub(crate) fn source(&self) -> Option<Target> {
        self.source.lock().unwrap().clone()
    }

    /// Settings › Playback: an album shuffled leaves the songs already heard behind
    /// (the desktop's `toggle_shuffle`).
    fn shuffles_unplayed(&self) -> bool {
        crate::settings::flag("shuffle_unplayed_albums", false) && matches!(self.source(), Some(Target::Album(_)))
    }

    /// How many plays waiting for their list have been called off (`DropPendingPlay`).
    pub(crate) fn drops(&self) -> u64 {
        self.drops.load(Ordering::Relaxed)
    }

    /// This year's own count, for Your Recap (`listening.rs`); `row` writes a song as the
    /// app's song rows take it.
    pub(crate) fn listening_json(&self, row: impl Fn(&Track) -> Value) -> Value {
        self.listening.lock().unwrap().json(row)
    }

    /// Settings › Content › Hide explicit songs.
    pub(crate) fn hide_explicit(&self) -> bool {
        self.player.lock().unwrap().settings.hide_explicit
    }

    /// A song is current: Now playing has something to show.
    pub(crate) fn has_current(&self) -> bool {
        self.player.lock().unwrap().current().is_some()
    }

    /// The song in the player, and whether it plays (for Recognize song's pause).
    pub(crate) fn current_playing(&self) -> (Option<String>, bool) {
        let p = self.player.lock().unwrap();
        (p.current_id().map(str::to_owned), p.playing())
    }

    /// The stream's length while `id` plays, for a song listed without one (Song info).
    pub(crate) fn stream_secs(&self, id: &str) -> Option<u32> {
        let p = self.player.lock().unwrap();
        (p.playing_id() == Some(id)).then(|| self.audio.status.stream_duration(p.generation)).flatten().map(|d| d.as_secs() as u32)
    }

    /// `id` is the song playing: as listed, or what stands in for it (`playing_song`).
    pub(crate) fn plays(&self, id: &str) -> bool {
        let p = self.player.lock().unwrap();
        [p.current(), p.playing_as()].into_iter().flatten().any(|t| t.id == id)
    }

    /// Where the song is, for the progress line, as the player bar reads it: the stream's
    /// length, else the song's listed one; the position as the audio clock smooths it.
    pub(crate) fn position_json(&self) -> String {
        let p = self.player.lock().unwrap();
        let (pos, total) = self.place_of(&p);
        json!({ "pos": pos, "total": total, "playing": p.playing(), "buffering": p.buffering }).to_string()
    }

    /// Where the song is and how long it is, in seconds.
    #[cfg(target_os = "android")]
    pub(crate) fn place(&self) -> (f32, f32) {
        self.place_of(&self.player.lock().unwrap())
    }

    fn place_of(&self, p: &Player) -> (f32, f32) {
        let status = &self.audio.status;
        let total = status.duration().map(|d| d.as_secs_f32()).or(p.current().and_then(|t| t.duration).map(|d| d as f32)).unwrap_or(0.0);
        (status.position_smooth().as_secs_f32().min(total.max(0.0)), total)
    }

    pub(crate) fn on_audio(&self, ev: AudioEvent) {
        self.with(|p| p.on_audio(ev));
    }

    /// How long the events loop may wait before looking after the player again: `most`, or
    /// less for what comes sooner and is to be on time (an A-B loop's end, the sleep timer,
    /// a stretch SponsorBlock skips).
    pub(crate) fn wait(&self, most: Duration) -> Duration {
        let now = Instant::now();
        let due = *self.loop_due.lock().unwrap();
        let sleep = match self.player.lock().unwrap().sleep {
            Some(Sleep::At(at)) => Some(at),
            _ => None,
        };
        let wait = [due, sleep].into_iter().flatten().map(|at| at.saturating_duration_since(now)).fold(most, Duration::min);
        self.next_segment().map_or(wait, |s| wait.min(s))
    }

    /// Nothing is about to start and no room is listened with: a song goes on by itself, or
    /// none plays, and what happens to it says so. The player needs looking after only now
    /// and then (`wait`).
    pub(crate) fn quiet(&self) -> bool {
        if self.jam_active() {
            return false;
        }
        let p = self.player.lock().unwrap();
        !p.buffering && p.ab_loop().is_none()
    }

    /// The visualizer's bands are worked out only while they're drawn (the desktop's
    /// `sync_spectrum`): Now playing on screen with the visualizer on, a song playing and
    /// no video in the cover's place. Not with the app in the background, or Now playing
    /// closed: its surfaces are hidden then.
    pub(crate) fn sync_spectrum(&self) {
        #[cfg(target_os = "android")]
        let shown = crate::stage::np_shown();
        #[cfg(not(target_os = "android"))]
        let shown = true;
        let running = shown && self.np_open.load(Ordering::Relaxed) && crate::settings::flag("visualizer", false) && {
            let p = self.player.lock().unwrap();
            p.playing() && p.current().is_some() && p.shown_video().is_none()
        };
        if self.spectrum.swap(running, Ordering::Relaxed) != running {
            self.audio.set_spectrum(running);
        }
    }

    /// What the desktop window does for the player every frame.
    pub(crate) fn tick(&self) {
        let now = self.started.elapsed().as_secs_f64();
        let logged_in = self.backend.is_logged_in();
        // Listen together: what the room sent, and the host's playback sent to it.
        if self.jam.lock().unwrap().active() {
            self.with_room(Player::jam_tick);
        }
        let looping = self.with_queue(false, |p, _| {
            p.sync_sleep(Instant::now());
            p.sync_staged();
            p.sync_started();
            p.sync_server_queue(false, now, logged_in);
            // Last.fm and ListenBrainz hear what plays (`sync_scrobbles`).
            let (lastfm, listenbrainz) = (crate::lastfm::user().is_some(), crate::listenbrainz::user().is_some());
            self.scrobbling.lock().unwrap().sync(p, &self.audio.status, &self.backend, lastfm, listenbrainz);
            self.listening.lock().unwrap().sync(p);
            // A-B repeat goes back at its end (`keep_looping`).
            p.keep_looping()
        });
        *self.loop_due.lock().unwrap() = looping.map(|wait| Instant::now() + wait);
        self.skip_segments();
        self.sync_spectrum();
        // The playing song's lyrics, once they're due (`ask_lyrics`).
        self.ask_lyrics();
        let due = self.saved_at.lock().unwrap().elapsed() >= SAVE_EVERY;
        if due {
            // The listening count keeps its own, longer pace (`Listening::sync`).
            self.save_session();
        }
    }

    /// Keep the session, where long tracks were left, Repeat and the settings (the app
    /// also asks when it goes to the background, where Android may end it).
    pub(crate) fn save(&self) {
        self.listening.lock().unwrap().save();
        self.save_session();
    }

    fn save_session(&self) {
        *self.saved_at.lock().unwrap() = Instant::now();
        let kept = {
            let p = self.player.lock().unwrap();
            Kept {
                session: p.session_json_with(self.list.lock().unwrap().as_ref()),
                resume_points: serde_json::to_string(&p.resume).ok(),
                repeat: Some(repeat_name(p.queue.repeat).to_owned()),
                settings: Some(settings_json(&p.settings)),
                playlist_left_at: serde_json::to_string(&*self.left_lists.lock().unwrap()).ok(),
            }
        };
        let Ok(text) = serde_json::to_string(&kept) else { return };
        // Paused, nothing of it changes: the disk is left alone.
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            text.hash(&mut h);
            h.finish()
        };
        let mut last = self.kept.lock().unwrap();
        if *last == key {
            return;
        }
        // Written beside it and moved over, so a kill midway leaves the last one whole.
        let tmp = self.file.with_extension("json.tmp");
        match std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &self.file)) {
            Ok(()) => *last = key,
            Err(e) => log::warn!("couldn't save the player: {e}"),
        }
    }

    /// In a room someone else hosts: what would change its playback goes to the host.
    pub(crate) fn jam_guest(&self) -> bool {
        self.jam.lock().unwrap().guest()
    }

    /// In a Listen together room, hosting it or not.
    pub(crate) fn jam_active(&self) -> bool {
        self.jam.lock().unwrap().active()
    }

    /// Hosting a room.
    pub(crate) fn jam_host(&self) -> bool {
        self.jam.lock().unwrap().is_host()
    }

    /// Now playing is open, over the pages.
    pub(crate) fn np_open(&self) -> bool {
        self.np_open.load(Ordering::Relaxed)
    }

    /// Now playing opened or closed: the Song/Video switch is looked into while it's open.
    pub(crate) fn set_np_open(&self, open: bool) {
        if self.np_open.swap(open, Ordering::Relaxed) != open {
            self.with(|_| ());
            self.sync_spectrum();
        }
    }
}

/// A string argument of a command (empty without it).
fn str_arg(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// Listen together's room, for its page: the code, who's in it, what guests may do.
fn jam_json(s: &Session) -> Value {
    let code = s.conn.as_ref().map(|c| c.code.clone());
    let status = if !s.active() {
        None
    } else if !s.welcomed {
        Some(crate::tr!("jam-connecting"))
    } else if s.reconnecting {
        Some(crate::tr!("jam-reconnecting"))
    } else {
        None
    };
    let members: Vec<Value> = s
        .members
        .iter()
        .map(|m| {
            let you = if m.id == s.you { " (you)" } else { "" };
            json!({ "name": format!("{}{you}", m.name), "host": m.id == s.host })
        })
        .collect();
    json!({
        "active": s.active(),
        "host": s.is_host(),
        "guest": s.guest(),
        "link": code.as_deref().map(crate::jam::share_link),
        "code": code,
        "status": status,
        "control": s.control,
        "queue": s.queue,
        // Songs each guest may have waiting; null: no limit.
        "guestWaiting": s.guest_waiting.limit(),
        "order": if s.order == Order::ByListener { "listener" } else { "added" },
        "members": members,
        "people": crate::tr!("jam-listening-count", count = s.members.len()),
        "name": s.name,
        "codeInput": s.code_input,
        "error": s.error,
    })
}

/// A toast, as the player's own (`Effect::Toast`).
fn toast(text: String) {
    emit(Event::Player { json: json!({ "type": "Toast", "text": text }).to_string() });
}

/// The video on show, and Now playing's Song/Video switch (`nowplaying::body`): whether
/// it shows (looked into only with Now playing open, as the desktop does while drawing
/// it: a song's music video is looked up then), and which side it has picked.
fn video_json(p: &mut Player, np_open: bool, height: Option<u32>) -> Value {
    let shown = p.shown_video().map(|t| t.id.clone());
    let switch = np_open && crate::preset::active().now_playing.show_video_switch && p.current().cloned().is_some_and(|track| {
        // Songs, not music videos, with videos off: no switch on a song, and no music video
        // looked up for it, unless this play already chose a side. A song standing in for a
        // liked video is that video's too, as a music video is.
        let songs_only = p.settings.play_songs && !p.settings.show_video && track.stands_for.is_none();
        let jam = p.jam.active();
        let found = !jam && !track.has_video() && !songs_only && p.video_choice().is_none() && p.playing_as().is_none() && p.song_video().is_some();
        crate::player::shows_video_switch(songs_only, p.video_choice(), track.has_video(), p.playing_as().is_some(), found, jam)
    });
    json!({
        "shown": shown,
        "picked": p.video_picked(),
        "switch": switch,
        // What it plays at (a video may not come as sharp as asked), and what's asked.
        "height": height,
        "quality": videos::quality(),
        // Settings › Music videos › Animated covers: the cover gets a surface for its clip.
        "animatedCovers": videos::animated_covers(),
        // Its full screen fills the screen rather than fitting the video whole.
        "fill": videos::fill(),
    })
}

/// What Now playing draws from beside the player (`Play::no_lyrics`, `Play::fullbleed`).
struct NpState {
    no_lyrics: bool,
    fullbleed: Value,
}

/// Tells one queue from another as `queue_json` writes them, without writing it.
fn queue_key(p: &Player) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    p.queue.entries.len().hash(&mut h);
    for e in &p.queue.entries {
        e.track.hash(&mut h);
        e.jam.as_ref().and_then(|j| j.by.as_deref()).hash(&mut h);
        p.queue.is_mixed(&e.track.id).hash(&mut h);
    }
    h.finish()
}

/// The queue's fields of a state (`"queue": […], "added": […]`), told only when they change.
fn queue_json(p: &Player) -> String {
    let queue: Vec<&Track> = p.queue.entries.iter().map(|e| &e.track).collect();
    // A jam's songs say who added them, and Smart shuffle's say so (`queue_list`).
    let added: Vec<Option<String>> = p
        .queue
        .entries
        .iter()
        .map(|e| match e.jam.as_ref().and_then(|j| j.by.as_deref()) {
            Some(name) => Some(crate::tr!("player-added-by", name = name)),
            None => p.queue.is_mixed(&e.track.id).then(|| crate::tr!("settings-smart-shuffle").to_owned()),
        })
        .collect();
    let json = |v: serde_json::Result<String>| v.unwrap_or_else(|_| "[]".into());
    format!(r#""queue":{},"added":{}"#, json(serde_json::to_string(&queue)), json(serde_json::to_string(&added)))
}

/// How the player stands, for the app's player bar, Now playing and queue; the queue itself
/// apart (`queue_json`).
fn state_json(p: &Player, cover: Value, source: Option<Target>, video: Value, play_on: Value, jam: Value, np: NpState) -> String {
    // In minutes left, rounded up, so the state doesn't change on every tick.
    let sleep = match p.sleep {
        Some(Sleep::At(at)) => json!({ "minutes": at.saturating_duration_since(Instant::now()).as_secs().div_ceil(60) }),
        Some(Sleep::SongEnd) => json!("songEnd"),
        None => Value::Null,
    };
    json!({
        "type": "State",
        "index": p.queue.index,
        "generation": p.generation,
        "playing": p.playing(),
        "buffering": p.buffering,
        "shuffled": p.queue.shuffled(),
        "repeat": repeat_name(p.queue.repeat),
        "playingAs": p.playing_as(),
        "resumeAtMs": p.resume_at.map(|d| d.as_millis() as u64),
        "sleep": sleep,
        // A-B repeat's stretch on the seek line (`ab_loop::paint_loop`): where it starts,
        // and where it goes back from once it has an end.
        "abLoop": p.ab_loop().map(|l| json!({ "start": l.start, "end": p.ab_stretch().map(|(_, end)| end) })),
        "ended": p.ended,
        // A radio is on its way: Up next's end shows songs coming.
        "moreComing": p.radio_pending.is_some(),
        // Picking songs out of Up next (`shell::pick_bar`): the rows picked, and the bar's count.
        "picks": p.queue.sel.on.then(|| {
            let n = p.queue.sel.rows.len();
            let label = if n == 0 { crate::tr!("ui-select-songs").to_owned() } else { crate::tr!("ui-selected-count", count = n) };
            json!({ "rows": p.queue.sel.rows, "label": label })
        }),
        "backupOffered": p.backup_prompt == crate::player::BackupPrompt::Open,
        "settings": settings_json(&p.settings),
        // Settings › Playback › Keep screen on, while playing (`awake::Keep::of`).
        "keepScreenOn": p.playing() && crate::settings::flag("keep_screen_on", false),
        // The cover's colours, which the look takes its accent from (`look::tokens`).
        "cover": cover,
        // The album, playlist or artist playing, while the song playing is one of it.
        "source": source,
        "video": video,
        // Now playing's "Play on" button (`play_on::button`).
        "playOn": play_on,
        // Listen together's room (`jam_json`).
        "jam": jam,
        // The lyrics came, and no source that's on has any: the Lyrics chip is off.
        "noLyrics": np.no_lyrics,
        // The theme's cover filling Now playing behind it: how bright it's drawn.
        "fullbleed": np.fullbleed,
    })
    .to_string()
}

/// What the player asks of the app, as JSON; `None` for what only the desktop does (Listen
/// together, the seek being dragged…).
fn effect_json(e: Effect) -> Option<String> {
    let v = match e {
        Effect::Toast(text) => json!({ "type": "Toast", "text": text }),
        Effect::ShowInMedia(track) => json!({ "type": "ShowInMedia", "track": track }),
        Effect::MediaStart(at) => json!({ "type": "MediaStart", "atMs": at.as_millis() as u64 }),
        Effect::RefreshLyrics(track) => json!({ "type": "RefreshLyrics", "track": track }),
        Effect::Seeked(at) => json!({ "type": "Seeked", "atMs": at.as_millis() as u64 }),
        Effect::PlayContinues { from, to } => json!({ "type": "PlayContinues", "from": from, "to": to }),
        // Asked for here (`request_art`): the answer comes in the state's `cover`.
        Effect::RequestArt
        | Effect::QueueReplaced
        | Effect::QueueCameBack
        | Effect::OrderAsAdded
        | Effect::JamRequest(_)
        | Effect::RoomQueue
        | Effect::ForgetQueueUndo
        | Effect::DropPendingPlay
        | Effect::ForgetQueueSource
        | Effect::DropSeekDrag
        | Effect::ListPlace(_) => return None,
    };
    Some(v.to_string())
}

/// What the system's media controls are asked to do, as the desktop's `MediaControlEvent`s.
#[derive(uniffi::Enum, Debug)]
pub enum MediaCommand {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    SeekTo { ms: u64 },
    Jump { index: u32 },
    SetShuffle { on: bool },
    /// `off`, `all` or `one`.
    SetRepeat { mode: String },
}

/// What the system's media controls show: the song, playing or paused and where, and
/// the queue (for Next and Back, and a car's or a watch's list).
#[derive(uniffi::Record, Clone, Debug)]
pub struct MediaState {
    /// Nothing to show: no song yet.
    pub empty: bool,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub art: Option<String>,
    pub duration_ms: Option<u64>,
    /// Playing (or a song starting, which counts), and the position the controls count
    /// on from while it does.
    pub playing: bool,
    pub loading: bool,
    pub position_ms: u64,
    pub shuffle: bool,
    pub repeat: String,
    /// `None` while it's the one last told.
    pub queue: Option<Vec<MediaItem>>,
    pub index: Option<u32>,
}

#[derive(uniffi::Record, Clone, Debug)]
pub struct MediaItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub art: Option<String>,
    pub duration_ms: Option<u64>,
}

/// The media controls' side: what they were told, to tell them again only what changed.
struct MediaSide {
    sync: MediaSync,
    /// The queue (its key), and its place, Shuffle, Repeat and loading, as last told.
    told_queue: Option<u64>,
    told: Option<u64>,
    backend: Backend,
    /// The song's cover, once it's a file of ours (`media_cover`).
    cover: media_cover::Ready,
}

impl MediaSide {
    /// What the player asked for (`effects`), then what the desktop window does for the
    /// media controls every frame. The state to send, when they need telling. `queue`: the
    /// queue's key.
    fn follow(&mut self, p: &Player, audio: &AudioHandle, effects: &[Effect], queue: u64) -> Option<MediaState> {
        let now = Instant::now();
        let mut changed = false;
        // ui::responses::pump: the cover, now a file the system can read offline.
        let cover = self.cover.lock().unwrap().take();
        if let Some((id, file)) = cover
            && p.current().is_some_and(|t| t.id == id)
            && self.sync.set_cover(&file)
        {
            changed = true;
        }
        for e in effects {
            match e {
                // ui::playback::show_in_media: the song playing, with the listed track's
                // art: its file once there is one, the URL until then.
                Effect::ShowInMedia(shown) => {
                    let Some(listed) = p.current() else { continue };
                    let url = crate::backend::art_url(listed);
                    let kept = media_cover::kept(&listed.id);
                    let art = kept.as_deref().or(url.as_deref());
                    self.sync.set_track(Shown::new(&shown.title, &shown.artist_line(), shown.album.as_ref().map(|a| a.name.as_str()), art, shown.duration));
                    if kept.is_none() {
                        media_cover::fetch(&self.backend, self.cover.clone(), listed.id.clone(), url);
                    }
                    changed = true;
                }
                Effect::MediaStart(from) => {
                    self.sync.sent(true, *from, now);
                    changed = true;
                }
                _ => {}
            }
        }
        // Not for a song shown without loading, while the last one may still be stopping.
        if p.resume_at.is_none() && self.sync.sync_length(audio.status.stream_duration(p.generation)) {
            changed = true;
        }
        // A song not loaded yet is at its start point; the player may still be stopping.
        let playing = p.playing() || p.buffering;
        if let Some((pos, _)) = self.sync.due(playing, p.buffering, p.resume_at.unwrap_or_else(|| audio.status.position()), now, false) {
            self.sync.sent(playing, pos, now);
            changed = true;
        }
        let requeued = self.told_queue.replace(queue) != Some(queue);
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            (p.queue.index, p.queue.shuffled(), repeat_name(p.queue.repeat), p.buffering).hash(&mut h);
            h.finish()
        };
        if self.told.replace(key) != Some(key) || requeued {
            changed = true;
        }
        if !changed {
            return None;
        }
        let (playing, pos) = self.sync.shown_at(now).unwrap_or((false, Duration::ZERO));
        let ms = |d: Duration| d.as_millis() as u64;
        let track = self.sync.track();
        Some(MediaState {
            empty: track.is_none(),
            title: track.map(|t| t.title.clone()).unwrap_or_default(),
            artist: track.map(|t| t.artist.clone()).unwrap_or_default(),
            album: track.and_then(|t| t.album.clone()),
            art: track.and_then(|t| t.cover.clone()),
            duration_ms: track.and_then(|t| t.len).map(ms),
            playing,
            loading: p.buffering,
            position_ms: ms(pos),
            shuffle: p.queue.shuffled(),
            repeat: repeat_name(p.queue.repeat).to_owned(),
            queue: requeued.then(|| {
                let item = |e: &crate::player::queue::Entry| MediaItem {
                    id: e.track.id.clone(),
                    title: e.track.title.clone(),
                    artist: e.track.artist_line(),
                    art: crate::backend::art_url(&e.track),
                    duration_ms: e.track.duration.map(|d| d as u64 * 1000),
                };
                p.queue.entries.iter().map(item).collect()
            }),
            index: p.queue.index.map(|i| i as u32),
        })
    }
}
