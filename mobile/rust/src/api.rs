//! What the Expo app calls. The app starts the core once (`start`), then talks to it the
//! way the desktop interface talks to the backend: requests in, events out.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// Something the core tells the app.
#[derive(uniffi::Enum, Clone, Debug)]
pub enum Event {
    /// Open this link or folder (an Android intent).
    OpenUrl { url: String },
    /// The lyrics need a Cloudflare Turnstile token: answer with `turnstile_token`.
    TurnstileNeeded,
    /// A backend response, as JSON (`{"type": …, …}`), shaped like `backend::Resp`.
    Response { json: String },
    /// An audio engine event, as JSON, shaped like `audio::AudioEvent`.
    Audio { json: String },
}

/// The app's side of the event stream.
#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    fn on_event(&self, event: Event);
}

static LISTENER: Mutex<Option<Arc<dyn Listener>>> = Mutex::new(None);

pub(crate) fn emit(event: Event) {
    log::info!("event: {}", match &event {
        Event::Response { json } | Event::Audio { json } => &json[..json.len().min(120)],
        Event::OpenUrl { .. } => "open url",
        Event::TurnstileNeeded => "turnstile",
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
}

static CORE: OnceLock<Core> = OnceLock::new();

/// Start the core: `data_dir` is the app's private files folder, `language` the
/// interface language (`es-ES`…), or empty for the system's.
#[uniffi::export]
pub fn start(data_dir: String, language: String, listener: Arc<dyn Listener>) -> Result<(), CoreError> {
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
    crate::i18n::init((!language.is_empty()).then_some(language.as_str()));

    let (audio_tx, audio_rx) = crossbeam_channel::unbounded();
    let audio = crate::audio::spawn(0.8, true, crate::destination::Destination::default(), audio_tx, || {});
    let (resp_tx, resp_rx) = crossbeam_channel::unbounded();
    let backend = crate::backend::Backend::new(data_dir, resp_tx, audio.clone(), Arc::new(|| {}))?;

    std::thread::Builder::new()
        .name("events".into())
        .spawn(move || {
            loop {
                crossbeam_channel::select! {
                    recv(resp_rx) -> r => match r {
                        Ok(resp) => emit(Event::Response { json: crate::wire::resp(&resp) }),
                        Err(_) => break,
                    },
                    recv(audio_rx) -> e => match e {
                        Ok(ev) => emit(Event::Audio { json: crate::wire::audio(&ev) }),
                        Err(_) => break,
                    },
                }
            }
        })
        .map_err(|e| CoreError::Failed(e.to_string()))?;

    let _ = CORE.set(Core { backend, audio });
    Ok(())
}

fn core() -> Result<&'static Core, CoreError> {
    CORE.get().ok_or_else(|| CoreError::Failed("the core isn't started".into()))
}

/// Send a backend request, as JSON shaped like `backend::Req`.
#[uniffi::export]
pub fn request(json: String) -> Result<(), CoreError> {
    let req = crate::wire::req(&json)?;
    log::info!("request: {}", json.split(',').next().unwrap_or_default());
    let core = core()?;
    // What the desktop interface does as it asks for a song (ui/playback.rs, start_current):
    // the engine is told which play is wanted, so older ones are dropped, and gets ready.
    // Until the player logic moves out of the interface (docs/mobile/PLAN.md, milestone 2).
    if let crate::backend::Req::Play { generation, song, .. } = &req {
        use std::sync::atomic::Ordering;
        core.audio.status.wanted_gen.store(*generation, Ordering::Relaxed);
        let ms = song.as_ref().and_then(|s| s.duration).map_or(0, |d| d as u64 * 1000);
        core.audio.status.duration_ms.store(ms, Ordering::Relaxed);
        core.audio.send(crate::audio::AudioCmd::Stop);
        core.audio.send(crate::audio::AudioCmd::Warm);
    }
    core.backend.request(req);
    Ok(())
}

/// Send an audio engine command, as JSON shaped like `audio::AudioCmd`.
#[uniffi::export]
pub fn audio(json: String) -> Result<(), CoreError> {
    let cmd = crate::wire::audio_cmd(&json)?;
    core()?.audio.send(cmd);
    Ok(())
}

/// The answer to `Event::TurnstileNeeded`: the token, or why there's none.
#[uniffi::export]
pub fn turnstile_token(token: Option<String>, error: Option<String>) {
    crate::turnstile::answer(token.ok_or_else(|| error.unwrap_or_else(|| "cancelled".into())));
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
