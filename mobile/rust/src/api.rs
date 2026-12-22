//! What the Expo app calls. The app starts the core once (`start`), then talks to it the
//! way the desktop interface talks to the backend: requests in, events out.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Something the core tells the app.
#[derive(uniffi::Enum, Clone, Debug)]
pub enum Event {
    /// Open this link or folder (an Android intent).
    OpenUrl { url: String },
    /// The lyrics need a Cloudflare Turnstile token: answer with `turnstile_token`.
    TurnstileNeeded,
    /// Show a sign-in page (`android/login.rs`): `start` in a WebView titled `title`,
    /// telling `sign_in_page` each page that loads; once it says so, or when it closes,
    /// `sign_in_closed`. `home` is the site whose cookies it hands over.
    SignIn { title: String, start: String, home: String },
    /// A backend response, as JSON (`{"type": …, …}`), shaped like `backend::Resp`.
    Response { json: String },
    /// An audio engine event, as JSON, shaped like `audio::AudioEvent`.
    Audio { json: String },
    /// The player: how it stands (`{"type": "State", …}`, when that changes) or what it
    /// asks of the app (`Toast`, `ShowInMedia`…). See `play.rs`.
    Player { json: String },
    /// What the system's media controls show (the notification, the lock screen…).
    Media { state: crate::play::MediaState },
    /// The pages' content changed: the page shown reads its `content` again.
    Content { revision: u64 },
}

/// The app's side of the event stream.
#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    fn on_event(&self, event: Event);
}

static LISTENER: Mutex<Option<Arc<dyn Listener>>> = Mutex::new(None);

pub(crate) fn emit(event: Event) {
    // A toast doesn't name the request's address an error came from (`App::toast`).
    let event = match event {
        Event::Player { json } if json.contains(" for url (") && json.contains(r#""type":"Toast""#) => {
            let mut v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
            if let Some(text) = v.get_mut("text").and_then(|t| t.as_str().map(str::to_owned)).map(without_urls) {
                v["text"] = text.into();
            }
            Event::Player { json: v.to_string() }
        }
        event => event,
    };
    log::info!("event: {}", match &event {
        Event::Response { json } | Event::Audio { json } | Event::Player { json } => &json[..json.floor_char_boundary(120)],
        Event::OpenUrl { .. } => "open url",
        Event::Media { .. } => "media",
        Event::Content { .. } => "content",
        Event::TurnstileNeeded => "turnstile",
        Event::SignIn { .. } => "sign in",
    });
    let listener = LISTENER.lock().unwrap().clone();
    match listener {
        Some(l) => l.on_event(event),
        None => log::warn!("event before the app listened: {event:?}"),
    }
}

#[derive(uniffi::Error, Debug, thiserror::Error)]
pub enum CoreError {
    #[error("{0}")]
    Failed(String),
}

impl From<anyhow::Error> for CoreError {
    fn from(e: anyhow::Error) -> Self {
        CoreError::Failed(format!("{e:#}"))
    }
}

struct Core {
    backend: crate::backend::Backend,
    audio: crate::audio::AudioHandle,
    play: crate::play::Play,
    shell: Mutex<crate::shell::Shell>,
    content: Mutex<crate::content::Content>,
    recognizing: crate::recognizing::Recognizing,
}

static CORE: OnceLock<Core> = OnceLock::new();

/// Wakes the events loop (`start`).
static WAKE: OnceLock<crossbeam_channel::Sender<()>> = OnceLock::new();

/// The app asked for something: the events loop looks after everything now, and often for
/// a while, instead of when it next would have with nothing going on.
pub(crate) fn stir() {
    if let Some(wake) = WAKE.get() {
        let _ = wake.try_send(());
    }
}

/// How long the events loop waits with nothing loading or under way (`rest`): a song playing
/// says itself when it ends, and what's to be on time is waited for.
const RESTING: Duration = Duration::from_secs(1);
/// How long after the last thing that happened it starts to: what was asked for settles.
const SETTLED: Duration = Duration::from_secs(3);

/// How long the events loop may wait for something to happen, `stirred` being when
/// something last did.
fn rest(core: &Core, stirred: Instant) -> Duration {
    let resting = stirred.elapsed() >= SETTLED && core.play.quiet() && !core.recognizing.under_way() && !crate::transfer_view::running() && *core.shell.lock().unwrap().page() != crate::nav::Page::Transfer;
    core.play.wait(if resting { RESTING } else { crate::play::TICK })
}

/// Start the core: `data_dir` is the app's private files folder, `language` the
/// interface language (`es-ES`…), or empty for the system's.
#[uniffi::export]
pub fn start(data_dir: String, music_dir: String, language: String, listener: Arc<dyn Listener>) -> Result<(), CoreError> {
    *LISTENER.lock().unwrap() = Some(listener);
    if CORE.get().is_some() {
        return Ok(());
    }
    #[cfg(target_os = "android")]
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("ytm-core"));
    // Android drops stderr, where a panic says what went wrong: say it in the log too.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("panic: {info}");
        default_hook(info);
    }));
    let data_dir = PathBuf::from(data_dir);
    std::fs::create_dir_all(&data_dir).map_err(|e| CoreError::Failed(e.to_string()))?;
    let _ = crate::DATA_DIR.set(data_dir.clone());
    crate::proxy::init(&data_dir);
    crate::lastfm::init(&data_dir);
    crate::listenbrainz::init(&data_dir);
    // Downloads go in the Music folder as the desktop's (Music/ytm-rs), with its settings.
    crate::downloads::init(
        &data_dir,
        &PathBuf::from(music_dir).join("ytm-rs").to_string_lossy(),
        crate::settings::flag("download_folder_per_list", false),
        crate::downloads::FileLyrics::from_key(&crate::settings::get("download_lyrics").unwrap_or_default()),
        crate::downloads::FileFormat::from_key(&crate::settings::get("download_format").unwrap_or_default()),
        crate::settings::flag("download_opus_only", false),
    );
    // Settings › General › Language, else the phone's.
    crate::i18n::init(crate::settings::language().as_deref().or((!language.is_empty()).then_some(language.as_str())));

    let (audio_tx, audio_rx) = crossbeam_channel::unbounded();
    let audio = crate::audio::spawn(0.8, true, crate::play_on::at_start(), audio_tx, || {});
    let (resp_tx, resp_rx) = crossbeam_channel::unbounded();
    // What wakes the desktop's window (a Listen together room's message) wakes the loop below.
    let (wake_tx, wake_rx) = crossbeam_channel::bounded::<()>(1);
    let _ = WAKE.set(wake_tx.clone());
    let backend = crate::backend::Backend::new(data_dir.clone(), resp_tx, audio.clone(), Arc::new(move || {
        let _ = wake_tx.try_send(());
    }))?;
    // As the desktop's window opens: Sound's settings, the quality, Song info, podcasts.
    crate::settings::apply_at_start(&audio, &backend);
    let play = crate::play::Play::new(backend.clone(), audio.clone(), &data_dir);
    // Settings › Playback › Resume playback when the app opens: once the app says whether
    // it was opened with a link (`Opened`).
    crate::transfer_view::init(&data_dir);
    let shell = crate::shell::Shell::new(&data_dir, backend.is_logged_in());
    let content = Mutex::new(crate::content::Content::new(backend.clone(), shell.page().clone()));
    let first = shell.page().clone();
    let _ = CORE.set(Core { backend, audio, play, shell: Mutex::new(shell), content, recognizing: crate::recognizing::Recognizing::new() });
    // The page the app opens on loads, as the desktop's first `page_loaded`.
    if let Ok(core) = core() {
        let mut content = core.content.lock().unwrap();
        content.page_loaded(first);
        // Liked songs, for the hearts.
        content.request_liked(false);
        // The playlists kept downloaded, for the songs that joined them elsewhere.
        content.load_kept_downloaded();
    }

    // The desktop window's loop, without the window: answers and audio events reach the
    // player first, and it's looked after between them.
    std::thread::Builder::new()
        .name("events".into())
        .spawn(move || {
            let Ok(core) = core() else { return };
            let mut stirred = Instant::now();
            loop {
                let mut happened = true;
                crossbeam_channel::select! {
                    recv(resp_rx) -> r => match r {
                        Ok(resp) => {
                            let mut left = core.play.on_resp(resp);
                            let go = {
                                let mut content = core.content.lock().unwrap();
                                content.on_resp(&mut left, &core.play);
                                content.take_go()
                            };
                            // An answer that opens a page (a playlist just made).
                            if let Some(page) = go {
                                let _ = navigate(core, |s| {
                                    s.go_to(page);
                                    Ok(())
                                });
                                // The app reads the frame again.
                                emit(Event::Player { json: serde_json::json!({ "type": "Frame" }).to_string() });
                            }
                            if let Some(resp) = left {
                                emit(Event::Response { json: crate::wire::resp(&resp) });
                            }
                        }
                        Err(_) => break,
                    },
                    recv(audio_rx) -> e => match e {
                        Ok(ev) => {
                            emit(Event::Audio { json: crate::wire::audio(&ev) });
                            core.play.on_audio(ev);
                        }
                        Err(_) => break,
                    },
                    recv(wake_rx) -> _ => {}
                    default(rest(core, stirred)) => happened = false,
                }
                if happened {
                    stirred = Instant::now();
                }
                core.play.tick();
                // Playback speed holds at normal while in a Listen together room.
                crate::settings::tick(&core.play, &core.audio);
                // Recognize song's answer opens the search for it.
                if let Some(crate::recognizing::Go(q)) = core.recognizing.tick(&core.play, &core.audio).filter(|g| !g.0.is_empty()) {
                    let _ = navigate(core, |s| {
                        s.go_to(crate::nav::Page::Search(q));
                        Ok(())
                    });
                    emit(Event::Player { json: serde_json::json!({ "type": "Frame" }).to_string() });
                }
                let on_transfer = *core.shell.lock().unwrap().page() == crate::nav::Page::Transfer;
                let transfer_done = crate::transfer_view::poll(on_transfer, &core.backend);
                {
                    let mut content = core.content.lock().unwrap();
                    if transfer_done {
                        content.transfer_done();
                    }
                    content.tick();
                    content.tick_downloads(&core.play);
                    content.sync_ratings(&core.play);
                }
            }
        })
        .map_err(|e| CoreError::Failed(e.to_string()))?;
    Ok(())
}

/// The player, once the core has started (for what draws on its own thread: `stage.rs`).
pub(crate) fn play() -> Option<&'static crate::play::Play> {
    CORE.get().map(|c| &c.play)
}

fn core() -> Result<&'static Core, CoreError> {
    CORE.get().ok_or_else(|| CoreError::Failed("the core isn't started".into()))
}

/// Send a backend request, as JSON shaped like `backend::Req`. Songs play through
/// `player`, which decides what plays, as the desktop's does.
#[uniffi::export]
pub fn request(json: String) -> Result<(), CoreError> {
    stir();
    let req = crate::wire::req(&json)?;
    log::info!("request: {}", json.split(',').next().unwrap_or_default());
    core()?.backend.request(req);
    Ok(())
}

/// Tell the player something, as JSON (`{"type": "PlayList", "tracks": […], "start": 0}`,
/// `{"type": "Next"}`…; see `play.rs`).
#[uniffi::export]
pub fn player(json: String) -> Result<(), CoreError> {
    stir();
    log::info!("player: {}", &json[..json.floor_char_boundary(80)]);
    core()?.play.command(&json)?;
    Ok(())
}

/// Recognize song's button and card, as JSON: `{"type": "Toggle"}` (start, or stop what's
/// under way), `Close`, `Play`, `Playlist` (Add to playlist's picker) or `Denied` (no
/// microphone allowed). The card comes as the player's `{"type": "Recognize", "card"}`.
#[uniffi::export]
pub fn recognize(json: String) -> Result<(), CoreError> {
    stir();
    let core = core()?;
    let v: serde_json::Value = serde_json::from_str(&json).map_err(anyhow::Error::from)?;
    let kind = v.get("type").and_then(serde_json::Value::as_str).unwrap_or_default();
    log::info!("recognize: {kind}");
    let r = &core.recognizing;
    match kind {
        "Toggle" => r.toggle(&core.play, &core.backend, &core.audio),
        "Denied" => crate::recognizing::denied(),
        "Play" => {
            if let Some(t) = r.act(kind, &core.play) {
                core.play.command(&serde_json::json!({ "type": "PlayList", "tracks": [t], "start": 0 }).to_string())?;
            }
        }
        "Playlist" => {
            if let Some(t) = r.act(kind, &core.play) {
                core.content.lock().unwrap().act(&serde_json::json!({ "type": "AddToPlaylist", "tracks": [t] }).to_string(), &core.play)?;
            }
        }
        _ => {
            r.act(kind, &core.play);
        }
    }
    Ok(())
}

/// What Recognize song hears now, 0 to 1 from low to high: its card's meter.
#[uniffi::export]
pub fn recognize_bars() -> Vec<f32> {
    core().map(|c| c.recognizing.bars()).unwrap_or_default()
}

/// What the system's media controls asked for.
#[uniffi::export]
pub fn media_command(cmd: crate::play::MediaCommand) {
    stir();
    log::info!("media: {cmd:?}");
    if let Ok(core) = core() {
        core.play.media_command(cmd);
    }
}

/// Keep the player's session now: the app is going to the background, where Android
/// may end it without warning.
#[uniffi::export]
pub fn save_player() {
    if let Ok(core) = core() {
        core.play.save();
    }
}

/// Send an audio engine command, as JSON shaped like `audio::AudioCmd`.
#[uniffi::export]
pub fn audio(json: String) -> Result<(), CoreError> {
    stir();
    let cmd = crate::wire::audio_cmd(&json)?;
    core()?.audio.send(cmd);
    Ok(())
}

/// The answer to `Event::TurnstileNeeded`: the token, or why there's none.
#[uniffi::export]
pub fn turnstile_token(token: Option<String>, error: Option<String>) {
    crate::turnstile::answer(token.ok_or_else(|| error.unwrap_or_else(|| "cancelled".into())));
}

/// A page finished loading in the sign-in page (`Event::SignIn`): its `url`, and the
/// `Cookie` header the browser would send to the site's `home`. Whether it's over: the
/// page closes then, without `sign_in_closed`.
#[uniffi::export]
pub fn sign_in_page(url: String, cookies: String) -> bool {
    crate::login::page_loaded(&url, &cookies)
}

/// The sign-in page closed before it was over, or couldn't show (`error`).
#[uniffi::export]
pub fn sign_in_closed(error: Option<String>) {
    crate::login::closed(error);
}

/// A translated interface string, by its id in `locales/` (the desktop's `tr!`).
#[uniffi::export]
pub fn tr(id: String) -> String {
    // The catalog takes ids that live for the program; each id is kept once.
    static IDS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut ids = IDS.lock().unwrap();
    let id: &'static str = match ids.iter().find(|i| **i == id) {
        Some(i) => i,
        None => {
            let leaked: &'static str = Box::leak(id.into_boxed_str());
            ids.push(leaked);
            leaked
        }
    };
    crate::i18n::text(id).to_owned()
}

/// The look to draw with, as JSON (`look::tokens`): the theme and the listener's choices
/// resolved by the desktop's `theme.rs`, with the playing song's cover colour.
#[uniffi::export]
pub fn look() -> Result<String, CoreError> {
    let cover = core()?.play.cover_accent();
    Ok(crate::look::tokens(&crate::look::choices(), cover).to_string())
}

/// Change Settings › Appearance (`{"theme": "classic"}`, `{"mode": "light"}`, `{"accent":
/// "#ff00aa"}`, `{"font": "Figtree"}`, `{"animSpeed": 2}`), kept across launches.
#[uniffi::export]
pub fn set_look(json: String) -> Result<(), CoreError> {
    core()?;
    crate::look::choose(&json)?;
    Ok(())
}

/// The themes, as JSON: id, name, creators, blurb, source, and whether it has a cover.
#[uniffi::export]
pub fn theme_list() -> String {
    crate::look::list().to_string()
}

/// A drawn shape, `px` pixels square, as a white PNG to tint: "spotify", the logo's arcs.
/// (The heart and the thumbs-down are the icon font's now.)
#[uniffi::export]
pub fn shape_png(kind: String, px: u32, _density: f32) -> Option<Vec<u8>> {
    use crate::ui::vector::rasterize;
    let px = (px as usize).clamp(8, 320);
    let icon = |d: String, stroke| crate::preset::VectorIcon { view: [24.0, 24.0], origin: [0.0, 0.0], d, flip: false, stroke };
    png(match kind.as_str() {
        // The Spotify logo's three arcs, without its green square (`transfer::badge`).
        "spotify" => {
            let mut out: Option<egui::ColorImage> = None;
            for (i, (w, y, curve)) in [(14.0f32, -3.2f32, 2.0f32), (11.6, 0.6, 1.6), (9.0, 4.0, 1.2)].into_iter().enumerate() {
                let d = format!("M{} {}Q12 {} {} {}", 12.0 - w / 2.0, 12.0 + y, 12.0 + y - curve, 12.0 + w / 2.0, 12.0 + y + 1.2);
                let arc = rasterize(&icon(d, 2.3 - 0.25 * i as f32), px);
                match &mut out {
                    Some(o) => o.pixels.iter_mut().zip(&arc.pixels).for_each(|(a, b)| *a = if b.a() > a.a() { *b } else { *a }),
                    None => out = Some(arc),
                }
            }
            out?
        }
        _ => return None,
    })
}

fn png(img: egui::ColorImage) -> Option<Vec<u8>> {
    let px = img.size[0];
    let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
    let buf = image::RgbaImage::from_raw(px as u32, px as u32, rgba)?;
    let mut out = std::io::Cursor::new(Vec::new());
    buf.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// A theme's cover (JPEG), for its card.
#[uniffi::export]
pub fn theme_cover(id: String) -> Option<Vec<u8>> {
    crate::preset::cover(&id).map(<[u8]>::to_vec)
}

/// How far up from the bottom Now playing's content ends, in points: the player bar is
/// over the rest (the visualizer stands on it).
#[uniffi::export]
pub fn set_np_bottom(points: f32) {
    #[cfg(target_os = "android")]
    crate::stage::set_np_bottom(points);
    #[cfg(not(target_os = "android"))]
    let _ = points;
}

/// The phone's accent colours (Material You's) for dark and light pages, `#rrggbb`, or
/// none where the phone has none: what Accent colour › System and a theme's "system"
/// accent use.
#[uniffi::export]
pub fn set_system_accent(dark: Option<String>, light: Option<String>) {
    let shades = dark.zip(light).and_then(|(d, l)| Some([crate::preset::hex(&d)?, crate::preset::hex(&l)?]));
    crate::theme::set_phone_accent(shades);
    crate::look::changed();
}

/// The app's frame: the page shown, Settings, Now playing and its tab, as JSON
/// (`shell::Shell::state`).
#[uniffi::export]
pub fn shell() -> Result<String, CoreError> {
    Ok(core()?.shell.lock().unwrap().state().to_string())
}

/// Tell the frame something (`{"type": "Go", "page": {"kind": "Explore"}}`, `{"type":
/// "Back"}`, `{"type": "OpenNowPlaying", "open": true}`, `{"type": "PickNpTab", "tab":
/// "UpNext"}`). Whether it did something: Back with nowhere to go doesn't.
#[uniffi::export]
pub fn shell_command(json: String) -> Result<bool, CoreError> {
    stir();
    let core = core()?;
    let current = core.play.has_current();
    // Back closes a search's Show all before it leaves the page (`nav_back`), once Now
    // playing and Settings, over the page, are closed.
    if json.contains("\"Back\"") && !core.shell.lock().unwrap().over_page() && core.content.lock().unwrap().back() {
        return Ok(true);
    }
    navigate(core, |s| s.command(&json, current))
}

/// Change the frame with `f`, then load the page it shows as the desktop does: a page
/// gone to loads (`page_loaded`), the page shown asked for again refreshes.
fn navigate<R>(core: &Core, f: impl FnOnce(&mut crate::shell::Shell) -> anyhow::Result<R>) -> Result<R, CoreError> {
    let (r, before, after, page, np_open) = {
        let mut shell = core.shell.lock().unwrap();
        let before = shell.counts();
        let r = f(&mut shell)?;
        (r, before, shell.counts(), shell.page().clone(), shell.np_open())
    };
    core.play.set_np_open(np_open);
    let mut content = core.content.lock().unwrap();
    if after.0 != before.0 {
        content.page_loaded(page);
    } else if after.1 != before.1 {
        content.refresh();
    }
    Ok(r)
}

/// What a page shows now, as JSON (`content::Content::view`): `{state, data}`.
/// `page` is a page as the frame gives it (`{"kind": "Album", "id": …}`).
#[uniffi::export]
pub fn content(page: String) -> Result<String, CoreError> {
    let core = core()?;
    let page: crate::nav::Page = serde_json::from_str(&page).map_err(anyhow::Error::from)?;
    Ok(core.content.lock().unwrap().view(&page, &core.play).to_string())
}

/// Something tapped on a page, as JSON shaped like the desktop's `ui::Action` (`{"type":
/// "Play", "tracks": […], "index": 0}`, `{"type": "Open", "target": {"Album": …}}`…; see
/// `content.rs`). What's left for the app comes back: `{"copy": …}` to put on the clipboard.
#[uniffi::export]
pub fn content_act(json: String) -> Result<String, CoreError> {
    stir();
    let core = core()?;
    log::info!("act: {}", &json[..json.floor_char_boundary(80)]);
    let out = core.content.lock().unwrap().act(&json, &core.play)?;
    if let Some(page) = out.go {
        navigate(core, |s| {
            s.go_to(page);
            Ok(())
        })?;
    }
    Ok(serde_json::json!({ "copy": out.copy, "stale": out.stale }).to_string())
}

/// The account, as JSON: `{signedIn, signingIn, name, avatar}` (read again on
/// `Event::Content`).
#[uniffi::export]
pub fn account() -> Result<String, CoreError> {
    Ok(core()?.content.lock().unwrap().account().to_string())
}

/// The dialog open over the pages, as JSON (`content::Content::dialog_view`): null, or
/// `{kind: "PickPlaylist", rows, empty}` (the playlists `query` finds), `{kind:
/// "NewPlaylist"}` or `{kind: "Confirm", title, body, ok, name, act}`. Read again on
/// `Event::Content`; its rows' acts go to `content_act`.
#[uniffi::export]
pub fn dialog(query: String) -> Result<String, CoreError> {
    Ok(core()?.content.lock().unwrap().dialog_view(&query).to_string())
}

/// Settings, as JSON (`settings::view`): the list of categories (`tab` none), one
/// category's sections and rows, or what `query` finds in all of them.
#[uniffi::export]
pub fn settings_view(tab: Option<String>, query: String) -> Result<String, CoreError> {
    let core = core()?;
    let mut content = core.content.lock().unwrap();
    let mut s = crate::settings::Sources { play: &core.play, audio: &core.audio, backend: &core.backend, content: &mut content };
    Ok(crate::settings::view(tab.as_deref(), &query, &mut s).to_string())
}

/// A setting changed: the row's `key` and its new value, as JSON (`true`, `"quiet"`, `40`,
/// or a pill's act). What's left for the app comes back: `{copy, toast, restart}`.
#[uniffi::export]
pub fn settings_set(key: String, value: String) -> Result<String, CoreError> {
    stir();
    let core = core()?;
    log::info!("setting: {key} = {}", &value[..value.floor_char_boundary(40)]);
    let value: serde_json::Value = serde_json::from_str(&value).map_err(anyhow::Error::from)?;
    let out = {
        let mut content = core.content.lock().unwrap();
        let mut s = crate::settings::Sources { play: &core.play, audio: &core.audio, backend: &core.backend, content: &mut content };
        crate::settings::set(&key, &value, &mut s)?
    };
    // Settings › Import › Open: the transfer's page.
    if let Some(page) = out.get("go").and_then(|p| serde_json::from_value::<crate::nav::Page>(p.clone()).ok()) {
        navigate(core, |s| {
            s.go_to(page);
            Ok(())
        })?;
    }
    Ok(out.to_string())
}

/// A setting as kept (`settings::get`), for the little the app's Android side reads
/// itself: Settings › Playback › Lock screen.
#[uniffi::export]
pub fn setting(key: String) -> Option<String> {
    core().ok()?;
    crate::settings::get(&key)
}

/// The song heard and whether it's liked, as the player bar's heart has it, as JSON
/// (`content::Content::heard_view`): for the app's own lock screen, which, unlike
/// `ratings`, leaves the rows on show alone.
#[uniffi::export]
pub fn heard_rating() -> Result<String, CoreError> {
    let core = core()?;
    Ok(core.content.lock().unwrap().heard_view(&core.play).to_string())
}

/// Song ratings, as JSON (`content::Content::ratings_view`): of `rows` (their songs'
/// ids, the rows now on show, which are asked about), and of the song heard, with
/// Settings › Song ratings' switches. Read again on `Event::Content`.
#[uniffi::export]
pub fn ratings(rows: Vec<String>) -> Result<String, CoreError> {
    let core = core()?;
    Ok(core.content.lock().unwrap().ratings_view(rows, &core.play).to_string())
}

/// "Play on" (`play_on::view`), as JSON; `opened`, it's just been opened and speakers are
/// looked for again. Read again while it's open: speakers turn up and connect meanwhile.
#[uniffi::export]
pub fn play_on(opened: bool) -> Result<String, CoreError> {
    let core = core()?;
    Ok(crate::play_on::view(opened, &core.audio).to_string())
}

/// Now playing's Comments panel for the song playing, as JSON (`comments_view::view`);
/// null with nothing playing. Read again on `Event::Content`.
#[uniffi::export]
pub fn comments() -> Result<String, CoreError> {
    let core = core()?;
    let Some(video) = core.play.read(|p| p.playing_id().map(str::to_owned)) else { return Ok("null".into()) };
    let signed_in = core.backend.is_logged_in();
    Ok(crate::comments_view::view(&video, &core.backend, signed_in).to_string())
}

/// Now playing's Related panel for the song playing, as JSON (`content::related`): null
/// without one. Read again on `Event::Content`.
#[uniffi::export]
pub fn related() -> Result<String, CoreError> {
    let core = core()?;
    let Some(video) = core.play.read(|p| p.playing_id().map(str::to_owned)) else { return Ok("null".into()) };
    let hide = core.play.hide_explicit();
    Ok(core.content.lock().unwrap().related(&video, hide).to_string())
}

/// Up next's "Playing from playlist" and its name, as JSON `{label, name, target, liked}`
/// (`content::playing_from`): null when the queue isn't from one. Read again on
/// `Event::Content` and as the player changes.
#[uniffi::export]
pub fn playing_from() -> Result<String, CoreError> {
    let core = core()?;
    Ok(core.content.lock().unwrap().playing_from(&core.play).to_string())
}

/// The search box's text changed, or it was focused: its suggestions are asked for
/// (`content::suggest`).
#[uniffi::export]
pub fn suggest(text: String) -> Result<(), CoreError> {
    core()?.content.lock().unwrap().suggest(&text);
    Ok(())
}

/// The search box's suggestions for `text`, as JSON (`content::suggestions_view`): none
/// until they've come for it. Read again on `Event::Content`.
#[uniffi::export]
pub fn suggestions(text: String) -> Result<String, CoreError> {
    let core = core()?;
    let hide_explicit = core.play.hide_explicit();
    Ok(core.content.lock().unwrap().suggestions_view(&text, hide_explicit).to_string())
}

/// The Related panel's Try again.
#[uniffi::export]
pub fn related_retry() -> Result<(), CoreError> {
    stir();
    core()?.content.lock().unwrap().related_retry();
    Ok(())
}

/// Something tapped or typed on the Comments panel, as JSON (`comments_view::act`).
#[uniffi::export]
pub fn comments_act(json: String) -> Result<(), CoreError> {
    stir();
    let core = core()?;
    let sign_in = crate::comments_view::act(&json, &core.backend, core.backend.is_logged_in())?;
    if sign_in {
        core.content.lock().unwrap().act(&serde_json::json!({ "type": "SignIn" }).to_string(), &core.play)?;
    }
    // The panel's drawn again.
    core.content.lock().unwrap().touch();
    Ok(())
}

/// Now playing's lyrics options and Search lyrics, as JSON (`play::lyrics`'s
/// `lyrics_view`). Read again on the player's `{"type": "Lyrics"}`.
#[uniffi::export]
pub fn lyrics_view() -> Result<String, CoreError> {
    Ok(core()?.play.lyrics_view().to_string())
}

/// Something tapped or typed on the lyrics options or Search lyrics, as JSON
/// (`{"type": "Source", "key": …}`…; see `play::lyrics`'s `lyrics_act`).
#[uniffi::export]
pub fn lyrics_act(json: String) -> Result<(), CoreError> {
    stir();
    let v: serde_json::Value = serde_json::from_str(&json).map_err(anyhow::Error::from)?;
    core()?.play.lyrics_act(&v)?;
    Ok(())
}

/// The Spotify transfer's page, as JSON (`transfer_view::view`). Read again on
/// `Event::Content`.
#[uniffi::export]
pub fn transfer() -> Result<String, CoreError> {
    let core = core()?;
    Ok(crate::transfer_view::view(&core.backend, core.backend.is_logged_in()).to_string())
}

/// Something tapped or typed on the transfer's page, as JSON (`transfer_view::act`).
/// What's left for the app comes back: `{"copy": …}` to put on the clipboard.
#[uniffi::export]
pub fn transfer_act(json: String) -> Result<String, CoreError> {
    stir();
    let core = core()?;
    log::info!("transfer: {}", &json[..json.floor_char_boundary(80)]);
    let out = crate::transfer_view::act(&json, &core.backend)?;
    if let Some(t) = out.play {
        core.content.lock().unwrap().act(&serde_json::json!({ "type": "Play", "tracks": [t], "index": 0 }).to_string(), &core.play)?;
    }
    if let Some(text) = &out.toast {
        emit(Event::Player { json: serde_json::json!({ "type": "Toast", "text": text }).to_string() });
    }
    if let Some(tab) = out.settings {
        navigate(core, |s| s.command(&serde_json::json!({ "type": "SettingsTab", "tab": tab, "open": true }).to_string(), false))?;
    }
    if let Some(page) = out.go {
        navigate(core, |s| {
            s.go_to(page);
            Ok(())
        })?;
    }
    Ok(serde_json::json!({ "copy": out.copy }).to_string())
}

/// The card that follows the Spotify transfer while browsing, above the player, as JSON
/// (`transfer_view::card`), or null. Read again on `Event::Content`.
#[uniffi::export]
pub fn transfer_card() -> String {
    core().map_or_else(|_| "null".to_owned(), |core| crate::transfer_view::card(&core.backend).to_string())
}

/// While a transfer's match is chosen on the search page: the banner over it, as JSON
/// (`transfer_view::pick_banner`), or null. Read again on `Event::Content`.
#[uniffi::export]
pub fn transfer_pick() -> String {
    crate::transfer_view::pick_banner().to_string()
}

/// A song tapped on the search page while choosing a match (`transfer_pick`), as JSON:
/// it becomes the match, and the transfer's page opens again.
#[uniffi::export]
pub fn transfer_use_pick(track: String) -> Result<(), CoreError> {
    stir();
    let core = core()?;
    let t: crate::model::Track = serde_json::from_str(&track).map_err(anyhow::Error::from)?;
    if let Some(page) = crate::transfer_view::use_pick(t) {
        navigate(core, |s| {
            s.go_to(page);
            Ok(())
        })?;
    }
    Ok(())
}

/// A song's or a card's menu, as JSON `[{glyph, label, act} | {divider: true}]`: from
/// `{"track": …, "album": …}` or `{"card": …}`. Each row's `act` goes to `content_act`.
/// `{"player": true}` is Now playing's menu and `{"player": "loop", "secs": …}` its seek
/// line's: some of their rows' acts are player commands (`{"type": "Player", "cmd": …}`),
/// open more rows (`"Items"`) or Speed and effects (`"Tempo"`).
#[uniffi::export]
pub fn menu(json: String) -> Result<String, CoreError> {
    let core = core()?;
    let v: serde_json::Value = serde_json::from_str(&json).map_err(anyhow::Error::from)?;
    let content = core.content.lock().unwrap();
    let mut items = if let Some(of) = v.get("player") {
        // Now playing's menu, or its seek line's (`content::player_menu`).
        match of.as_str() {
            Some("loop") => crate::content::player_menu::loop_menu(&core.play, v.get("secs").and_then(|s| s.as_f64()).unwrap_or(0.0)),
            _ => content.player_menu(&core.play),
        }
    } else if let Some(card) = v.get("card") {
        let card: crate::model::Card = serde_json::from_value(card.clone()).map_err(anyhow::Error::from)?;
        content.card_menu(&card)
    } else {
        let t: crate::model::Track = serde_json::from_value(v.get("track").cloned().unwrap_or_default()).map_err(anyhow::Error::from)?;
        let queued = v.get("queued").and_then(|q| q.as_u64()).map(|q| q as usize);
        let row = v.get("row").and_then(|q| q.as_u64()).map(|q| q as usize);
        let entry = v.get("entry").and_then(|q| q.as_u64()).map(|q| q as usize);
        let remove = content.remove_act(row, entry, &core.play);
        content.song_menu(&t, v.get("album").and_then(|a| a.as_str()), queued, remove)
    };
    // Now playing's ⋮ on a song (`{"lyrics": true}`) adds Search lyrics… and Reset to
    // automatic lyrics (`play::lyrics`).
    if v.get("lyrics").and_then(|l| l.as_bool()) == Some(true)
        && let Some(rows) = items.as_array_mut()
        && !rows.is_empty()
    {
        rows.extend(core.play.lyric_menu_rows());
    }
    Ok(items.to_string())
}

/// Where the song is, as JSON: `{pos, total, playing, buffering}`, seconds.
#[uniffi::export]
pub fn position() -> Result<String, CoreError> {
    Ok(core()?.play.position_json())
}

/// A cover to draw `px` physical pixels wide, from a list's thumbnails (JSON, as
/// `model::Thumb`), as the desktop's `widgets::paint_cover` picks it: `{url, uv: [x0,
/// y0, x1, y1], big}` with `uv` the square of the picture shown and `big` YouTube's 720p
/// picture to put over it when the one listed is smaller than drawn (always 16:9).
/// None without a thumbnail.
#[uniffi::export]
pub fn cover_image(thumbs: String, px: u32) -> Result<Option<String>, CoreError> {
    let thumbs: Vec<crate::model::Thumb> = serde_json::from_str(&thumbs).map_err(anyhow::Error::from)?;
    let px = crate::model::fetch_px(px);
    let Some(t) = crate::model::pick_thumb(&thumbs, px.min(544)) else { return Ok(None) };
    let uv = t.square_uv();
    let big = (px > t.height).then(|| crate::model::ytimg_max(&t.url)).flatten();
    Ok(Some(
        serde_json::json!({
            "url": crate::model::sized(&t.url, px),
            "uv": [uv.min.x, uv.min.y, uv.max.x, uv.max.y],
            "big": big,
        })
        .to_string(),
    ))
}

/// `msg` without the request URLs reqwest's errors name ("… for url (https://…)"), which
/// tell a listener nothing and run a toast across the screen (the desktop's
/// `ui::without_urls`, #361). The log keeps them.
pub(crate) fn without_urls(mut msg: String) -> String {
    const AT: &str = " for url (";
    while let Some(start) = msg.find(AT) {
        // Up to the bracket that closes it.
        let open = start + AT.len() - 1;
        let mut depth = 0;
        let end = msg[open..].char_indices().find_map(|(i, c)| {
            depth += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            (depth == 0).then_some(open + i + 1)
        });
        let Some(end) = end else { break };
        msg.replace_range(start..end, "");
    }
    msg
}
