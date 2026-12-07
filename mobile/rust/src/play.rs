//! The desktop's player (`crate::player`) as the app drives it: commands in, what it
//! asks for and how it stands out (`Event::Player`), and what the desktop window does
//! around it every frame (`tick`), the answers it waits for (`on_resp`, `on_audio`) and
//! its session, kept across launches in a file of the app's.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::api::{Event, emit};
use crate::audio::AudioEvent;
use crate::backend::{Backend, Resp};
use crate::model::Track;
use crate::player::{CROSSFADE_MAX, Effect, Player, Repeat, Settings, Sleep};

pub(crate) struct Play {
    player: Mutex<Player>,
    backend: Backend,
    file: PathBuf,
    started: Instant,
    /// The last state the app was told, so it's told again only when it changed.
    told: Mutex<String>,
    saved_at: Mutex<Instant>,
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
        backend.set_hide_explicit(settings.hide_explicit, false);
        let repeat = kept.repeat.as_deref().map_or(Repeat::Off, repeat_of);
        let resume = kept.resume_points.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
        let mut player = Player::new(backend.clone(), audio, settings, repeat, resume);
        player.set_gapless();
        player.set_crossfade();
        if let Some(s) = &kept.session {
            player.restore_session(s);
        }
        Self { player: Mutex::new(player), backend, file, started: Instant::now(), told: Mutex::new(String::new()), saved_at: Mutex::new(Instant::now()) }
    }

    /// Do `f` with the player, then tell the app what it asked for and how it stands now.
    fn with<R>(&self, f: impl FnOnce(&mut Player) -> R) -> R {
        let (r, effects, state) = {
            let mut p = self.player.lock().unwrap();
            let r = f(&mut p);
            (r, p.take_effects(), state_json(&p))
        };
        for e in effects {
            if let Some(json) = effect_json(e) {
                emit(Event::Player { json });
            }
        }
        let mut told = self.told.lock().unwrap();
        if *told != state {
            emit(Event::Player { json: state.clone() });
            *told = state;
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
            "ToggleShuffle" => self.with(Player::toggle_shuffle),
            // The Repeat button: off, all, one (or the one asked for).
            "Repeat" => self.with(|p| {
                p.queue.repeat = v.get("mode").and_then(Value::as_str).map_or(p.queue.repeat.next(), repeat_of);
            }),
            "PlaySongVersion" => self.with(Player::play_song_version),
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
                    if s.gapless != before.gapless {
                        p.set_gapless();
                    }
                    if s.crossfade != before.crossfade || s.crossfade_secs != before.crossfade_secs {
                        p.set_crossfade();
                    }
                    if s.hide_explicit != before.hide_explicit {
                        backend.set_hide_explicit(s.hide_explicit, false);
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
            other => anyhow::bail!("unknown player command {other}"),
        }
        Ok(())
    }

    /// A backend answer: the player takes the ones about what it plays, and the rest go
    /// on to the app.
    pub(crate) fn on_resp(&self, r: Resp) -> Option<Resp> {
        match r {
            Resp::Radio { seed, tracks, smart, ask } => self.with(|p| p.on_radio(seed, tracks, smart, ask)),
            Resp::RadioFailed { ask } => self.with(|p| p.radio_failed(ask)),
            Resp::PlayingAs { generation, listed, song } => self.with(|p| p.on_playing_as(generation, listed, song)),
            Resp::StagedSong { generation, listed, song } => self.with(|p| p.on_staged_song(generation, listed, song)),
            Resp::MusicVideo { song, video } => self.with(|p| {
                p.music_videos.insert(song, video);
            }),
            Resp::PlayError { generation, msg, offer_backup_at } => {
                let logged_in = self.backend.is_logged_in();
                self.with(|p| p.on_play_error(generation, msg, offer_backup_at, logged_in));
            }
            Resp::ServerQueue(q) => self.with(|p| p.adopt_server_queue(q)),
            other => return Some(other),
        }
        None
    }

    pub(crate) fn on_audio(&self, ev: AudioEvent) {
        // No A-B repeat on the phone yet: nothing loops.
        self.with(|p| p.on_audio(ev, None));
    }

    /// What the desktop window does for the player every frame.
    pub(crate) fn tick(&self) {
        let now = self.started.elapsed().as_secs_f64();
        let logged_in = self.backend.is_logged_in();
        self.with(|p| {
            p.sync_sleep(Instant::now());
            p.sync_staged();
            p.sync_started();
            p.sync_server_queue(false, now, logged_in);
        });
        let due = self.saved_at.lock().unwrap().elapsed() >= SAVE_EVERY;
        if due {
            self.save();
        }
    }

    /// Keep the session, where long tracks were left, Repeat and the settings (the app
    /// also asks when it goes to the background, where Android may end it).
    pub(crate) fn save(&self) {
        *self.saved_at.lock().unwrap() = Instant::now();
        let kept = {
            let p = self.player.lock().unwrap();
            Kept {
                session: p.session_json(),
                resume_points: serde_json::to_string(&p.resume).ok(),
                repeat: Some(repeat_name(p.queue.repeat).to_owned()),
                settings: Some(settings_json(&p.settings)),
            }
        };
        let Ok(text) = serde_json::to_string(&kept) else { return };
        // Written beside it and moved over, so a kill midway leaves the last one whole.
        let tmp = self.file.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &self.file)) {
            log::warn!("couldn't save the player: {e}");
        }
    }
}

/// How the player stands, for the app's player bar, Now playing and queue.
fn state_json(p: &Player) -> String {
    // In minutes left, rounded up, so the state doesn't change on every tick.
    let sleep = match p.sleep {
        Some(Sleep::At(at)) => json!({ "minutes": at.saturating_duration_since(Instant::now()).as_secs().div_ceil(60) }),
        Some(Sleep::SongEnd) => json!("songEnd"),
        None => Value::Null,
    };
    let queue: Vec<&Track> = p.queue.entries.iter().map(|e| &e.track).collect();
    json!({
        "type": "State",
        "queue": queue,
        "index": p.queue.index,
        "generation": p.generation,
        "playing": p.playing(),
        "buffering": p.buffering,
        "shuffled": p.queue.shuffled(),
        "repeat": repeat_name(p.queue.repeat),
        "playingAs": p.playing_as(),
        "resumeAtMs": p.resume_at.map(|d| d.as_millis() as u64),
        "sleep": sleep,
        "ended": p.ended,
        "backupOffered": p.backup_prompt == crate::player::BackupPrompt::Open,
        "settings": settings_json(&p.settings),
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
        Effect::RequestArt => json!({ "type": "RequestArt" }),
        Effect::RefreshLyrics(track) => json!({ "type": "RefreshLyrics", "track": track }),
        Effect::Seeked(at) => json!({ "type": "Seeked", "atMs": at.as_millis() as u64 }),
        Effect::PlayContinues { from, to } => json!({ "type": "PlayContinues", "from": from, "to": to }),
        Effect::QueueReplaced
        | Effect::QueueCameBack
        | Effect::OrderAsAdded
        | Effect::JamRequest(_)
        | Effect::DropPendingPlay
        | Effect::ForgetQueueSource
        | Effect::DropSeekDrag
        | Effect::LoopedBack => return None,
    };
    Some(v.to_string())
}
