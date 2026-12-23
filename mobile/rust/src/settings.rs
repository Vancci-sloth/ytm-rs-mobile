//! Settings (`ui::pages::settings_*`), as a phone shows them: the categories, a page of
//! sections and rows for each, and Settings' search, all worked out here for the app to
//! draw (docs/mobile/ui-spec.md §4). The rows are the desktop's, with its strings, keys
//! and defaults, less what a phone hasn't (a tray, a title bar, global shortcuts…).
//!
//! What's kept is kept as the desktop keeps it in app.ron: under the same keys, a flag as
//! "1" or "0", in `settings.json`. The player's own settings stay in its `player.json`,
//! and Themes and Appearance in `look.json` (`look.rs`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::api::{Event, emit};
use crate::audio::stereo::{self, Crossfeed};
use crate::audio::{AudioHandle, Normalize};
use crate::backend::Backend;
use crate::content::Content;
use crate::nav::{LibTab, Page, START_PAGES};
use crate::play::Play;
use crate::proxy::{self, Setting};
use crate::tr;

// ---- What's kept ----

static KEPT: Mutex<Option<BTreeMap<String, String>>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::data_dir().join("settings.json")
}

fn kept<R>(f: impl FnOnce(&mut BTreeMap<String, String>) -> R) -> R {
    let mut kept = KEPT.lock().unwrap();
    let map = kept.get_or_insert_with(|| std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default());
    f(map)
}

/// A setting as kept, under the desktop's key.
pub(crate) fn get(key: &str) -> Option<String> {
    kept(|m| m.get(key).cloned())
}

/// A switch: on when kept as "1", `default` when never changed.
pub(crate) fn flag(key: &str, default: bool) -> bool {
    get(key).map_or(default, |v| v == "1")
}

pub(crate) fn put(key: &str, value: impl Into<String>) {
    let value = value.into();
    kept(|m| {
        if m.get(key) == Some(&value) {
            return;
        }
        m.insert(key.to_owned(), value);
        match serde_json::to_string(m) {
            Ok(text) => {
                // Beside it and moved over it: closed midway, the last one is left whole.
                let (file, tmp) = (file(), file().with_extension("json.tmp"));
                if let Err(e) = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, file)) {
                    log::warn!("couldn't keep the settings: {e}");
                }
            }
            Err(e) => log::warn!("couldn't keep the settings: {e}"),
        }
    });
}

/// What's kept, as the desktop's settings are kept by eframe: for the shared code that
/// saves its own (`lyric_prefs::Prefs::save`).
struct Kept;

impl eframe::Storage for Kept {
    fn get_string(&self, key: &str) -> Option<String> {
        get(key)
    }

    fn set_string(&mut self, key: &str, value: String) {
        put(key, value);
    }

    fn remove_string(&mut self, key: &str) {
        kept(|m| m.remove(key));
    }

    fn flush(&mut self) {}
}

pub(crate) fn put_flag(key: &str, on: bool) {
    put(key, if on { "1" } else { "0" });
}

/// The interface language picked (`language`): None for the system's.
pub(crate) fn language() -> Option<String> {
    get("language").filter(|l| !l.is_empty())
}

fn normalize() -> Normalize {
    get("normalize").map_or_else(Normalize::default, |v| Normalize::from_key(&v))
}

fn stereo() -> stereo::Settings {
    stereo::Settings {
        crossfeed: get("crossfeed").map(|v| Crossfeed::from_key(&v)).unwrap_or_default(),
        mono: flag("mono", false),
        balance: get("balance").and_then(|v| v.parse::<i8>().ok()).unwrap_or(0).clamp(-100, 100),
    }
}

/// The language and country YouTube answers in: the ones picked in Settings › General,
/// else the phone's, as YouTube Music's own app does.
pub(crate) fn locale() -> crate::locale::Locale {
    // The phone's own ("es-MX"), asked once: a change of it restarts the app.
    static PHONE: std::sync::OnceLock<(Option<String>, Option<String>)> = std::sync::OnceLock::new();
    let (hl, gl) = PHONE.get_or_init(|| sys_locale::get_locale().map_or((None, None), |tag| phone_codes(&tag))).clone();
    crate::locale::Locale::from_codes(get("content_language").or(hl).as_deref(), get("content_country").or(gl).as_deref())
}

/// A phone's language tag as YouTube's codes: the language with its region where YouTube
/// lists it so ("es-US", "pt-PT"), Latin America's Spanish for the rest of it, else the
/// language alone; and the region as the country.
fn phone_codes(tag: &str) -> (Option<String>, Option<String>) {
    let mut parts = tag.split(['-', '_']);
    let lang = parts.next().unwrap_or_default().to_ascii_lowercase();
    let region = parts.rfind(|p| (p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic())) || (p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))).map(str::to_ascii_uppercase);
    let hl = match &region {
        Some(r) if crate::locale::language(&format!("{lang}-{r}")).is_some() => format!("{lang}-{r}"),
        Some(r) if lang == "es" && r != "ES" => "es-419".to_owned(),
        _ => lang,
    };
    (Some(hl), region)
}

/// Settings › Content › Show podcasts.
pub(crate) fn podcasts() -> bool {
    flag("podcasts", false)
}

/// Settings › Content › Use YouTube's Restricted Mode (only with explicit songs hidden).
pub(crate) fn restricted_mode() -> bool {
    flag("restricted_mode", false)
}

/// Settings › Playback › Crossfade style.
fn crossfade_style() -> crate::audio::CrossfadeStyle {
    get("crossfade_style").map_or_else(Default::default, |v| crate::audio::CrossfadeStyle::from_key(&v))
}

/// Settings › General › Sharing › Copy as YouTube links: Copy link hands out youtube.com's.
pub(crate) fn youtube_links() -> bool {
    flag("youtube_links", false)
}

/// What the desktop sets as its window opens (`App::new`), from what's kept.
pub(crate) fn apply_at_start(audio: &AudioHandle, backend: &Backend) {
    audio.set_crossfade_style(crossfade_style());
    crate::downloads::set_cleanup(flag("kept_cleanup", false));
    audio.set_normalize(normalize());
    audio.set_pause_fade(flag("pause_fade", true));
    audio.set_skip_silence(flag("skip_silence", false));
    audio.set_stereo(stereo());
    backend.set_high_quality(flag("high_quality", true));
    backend.set_locale(locale());
    crate::ytm::set_podcasts(podcasts());
    // Only while the visualizer is drawn (`Play::sync_spectrum`).
    audio.set_spectrum(false);
    set_eq(audio);
    sync_tempo(audio);
}

/// Settings › Equalizer, as kept (`eq`, `eq_gains`, `eq_no_clip`).
fn eq_gains() -> crate::audio::eq::Gains {
    use crate::audio::eq::MAX_DB;
    let parse = |s: String| {
        let mut out = [0.0; 10];
        let mut parts = s.split(',');
        for g in &mut out {
            *g = parts.next()?.trim().parse::<f32>().ok().filter(|v| v.is_finite())?.clamp(-MAX_DB, MAX_DB);
        }
        parts.next().is_none().then_some(out)
    };
    get("eq_gains").and_then(parse).unwrap_or_default()
}

fn set_eq(audio: &AudioHandle) {
    audio.set_eq(flag("eq", false), &eq_gains(), flag("eq_no_clip", true));
}

fn reverb_room() -> crate::audio::reverb::RoomSize {
    get("reverb_room").map(|v| crate::audio::reverb::RoomSize::from_key(&v)).unwrap_or_default()
}

/// In a Listen together room, as last looked (`tick`): Speed and effects are held normal.
static IN_JAM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Looked after with the player (the desktop does it each frame): joining or leaving a
/// Listen together room puts Speed and effects back to normal, or as they were.
pub(crate) fn tick(play: &Play, audio: &AudioHandle) {
    let jam = play.jam_active();
    if IN_JAM.swap(jam, std::sync::atomic::Ordering::Relaxed) != jam {
        sync_tempo(audio);
        changed();
    }
}

/// Speed and effects to the engine (`sync_tempo`): normal with Playback speed off, or in a
/// Listen together room, so everyone hears the same song. The speed, transpose and reverb
/// aren't kept: normal at each launch. Fast with the pitch kept, the transpose can only go
/// so low; it's held there.
fn sync_tempo(audio: &AudioHandle) {
    let normal = IN_JAM.load(std::sync::atomic::Ordering::Relaxed) || !flag("tempo", false);
    let keep_pitch = flag("keep_pitch", true);
    let (speed, transpose, reverb) = passing(|ps| {
        let speed = ps.speed.unwrap_or(1.0);
        if !normal {
            ps.transpose = ps.transpose.max(crate::audio::tempo::lowest_semitones(speed, keep_pitch));
        }
        (speed, ps.transpose, ps.reverb)
    });
    audio.set_speed(if normal { 1.0 } else { speed });
    audio.set_keep_pitch(keep_pitch);
    audio.set_pitch(if normal { 0 } else { transpose });
    audio.set_reverb(if normal { 0 } else { reverb }, reverb_room());
}

// ---- What isn't kept ----

/// How big the cache is (`cache::Storage`).
#[derive(Clone, Copy, Default)]
enum Cache {
    #[default]
    Unknown,
    Measuring,
    Known(u64),
    Clearing,
}

#[derive(Default)]
struct Passing {
    cache: Cache,
    /// Settings › Network › Proxy as shown: the one saved, or Custom while its address is
    /// typed.
    proxy_mode: Option<Setting>,
    /// The custom address, as saved or typed.
    proxy_url: Option<String>,
    proxy_saved: Option<Setting>,
    proxy_error: Option<String>,
    /// Test connection: checking (None), or what it found.
    proxy_test: Option<Option<String>>,
    /// Connections: Last.fm's sign-in under way, and ListenBrainz's token and server as
    /// typed and its check under way.
    lastfm_busy: bool,
    lb_token: String,
    lb_server: Option<String>,
    lb_busy: bool,
    /// Speed and effects: the speed (none: 1×), transpose and reverb, not kept.
    speed: Option<f32>,
    transpose: i32,
    reverb: u8,
}

static PASSING: Mutex<Option<Passing>> = Mutex::new(None);

fn passing<R>(f: impl FnOnce(&mut Passing) -> R) -> R {
    f(PASSING.lock().unwrap().get_or_insert_with(Passing::default))
}

/// The app reads Settings again: something changed that it didn't ask for (the cache
/// measured, a test done).
fn changed() {
    emit(Event::Player { json: json!({ "type": "Settings" }).to_string() });
}

// ---- The categories ----

/// The categories a phone has (`pages::SettingsTab`), in the desktop's order. Mini
/// player, Discord and Keyboard shortcuts are the desktop's alone; the rest come with
/// their features (docs/mobile/PLAN.md).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    Playback,
    Sound,
    Equalizer,
    Lyrics,
    Videos,
    Content,
    Themes,
    Appearance,
    AppIcon,
    Account,
    Connections,
    General,
    Downloads,
    Advanced,
    About,
}

impl Tab {
    const ALL: [Self; 15] = [
        Self::Playback,
        Self::Sound,
        Self::Equalizer,
        Self::Lyrics,
        Self::Videos,
        Self::Content,
        Self::Themes,
        Self::Appearance,
        Self::AppIcon,
        Self::Account,
        Self::Connections,
        Self::General,
        Self::Downloads,
        Self::Advanced,
        Self::About,
    ];

    fn groups() -> [(&'static str, &'static [Self]); 4] {
        use Tab::*;
        [
            (tr!("settings-group-listening"), &[Playback, Sound, Equalizer, Lyrics, Videos, Content]),
            (tr!("settings-group-look"), &[Themes, Appearance, AppIcon]),
            (tr!("settings-group-accounts"), &[Account, Connections]),
            (tr!("settings-group-app"), &[General, Downloads, Advanced, About]),
        ]
    }

    fn id(self) -> &'static str {
        match self {
            Self::Playback => "Playback",
            Self::Sound => "Sound",
            Self::Equalizer => "Equalizer",
            Self::Lyrics => "Lyrics",
            Self::Videos => "Videos",
            Self::Content => "Content",
            Self::Themes => "Themes",
            Self::Appearance => "Appearance",
            Self::AppIcon => "AppIcon",
            Self::Account => "Account",
            Self::Connections => "Connections",
            Self::General => "General",
            Self::Downloads => "Downloads",
            Self::Advanced => "Advanced",
            Self::About => "About",
        }
    }

    pub(crate) fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Playback => tr!("settings-playback"),
            Self::Sound => tr!("settings-sound"),
            Self::Equalizer => tr!("settings-equalizer"),
            Self::Lyrics => tr!("settings-lyrics"),
            Self::Videos => tr!("settings-music-videos"),
            Self::Content => tr!("settings-content-and-ratings"),
            Self::Themes => tr!("settings-themes"),
            Self::Appearance => tr!("settings-appearance"),
            Self::AppIcon => tr!("settings-app-icon"),
            Self::Account => tr!("settings-account"),
            Self::Connections => tr!("settings-connections"),
            Self::General => tr!("settings-general"),
            Self::Downloads => tr!("settings-downloads"),
            Self::Advanced => tr!("settings-advanced"),
            Self::About => tr!("settings-about"),
        }
    }

    /// A glyph of the icon font, by its name.
    fn icon(self) -> Value {
        match self {
            Self::Playback => json!({ "glyph": "PLAY" }),
            Self::Sound => json!({ "glyph": "VOLUME_2" }),
            Self::Equalizer => json!({ "glyph": "SLIDERS" }),
            Self::Lyrics => json!({ "glyph": "MIC_VOCAL" }),
            Self::Videos => json!({ "glyph": "CLAPPERBOARD" }),
            Self::Content => json!({ "glyph": "SHIELD" }),
            Self::Themes => json!({ "glyph": "PALETTE" }),
            Self::Appearance => json!({ "glyph": "PAINTBRUSH" }),
            Self::AppIcon => json!({ "glyph": "IMAGE" }),
            Self::Account => json!({ "glyph": "CIRCLE_USER" }),
            Self::Connections => json!({ "glyph": "LINK" }),
            Self::General => json!({ "glyph": "SETTINGS" }),
            Self::Downloads => json!({ "glyph": "DOWNLOAD" }),
            Self::Advanced => json!({ "glyph": "WRENCH" }),
            Self::About => json!({ "glyph": "INFO" }),
        }
    }
}

// ---- Rows and sections ----

/// A row (`setting_row`): its title and what it does, and its control.
struct Row {
    key: String,
    title: String,
    desc: Option<String>,
    enabled: bool,
    control: Value,
    /// A logo before the title ("spotify").
    badge: Option<&'static str>,
}

fn row(key: &str, title: &str, desc: Option<&str>, control: Value) -> Row {
    Row { key: key.to_owned(), title: title.to_owned(), desc: desc.map(str::to_owned), enabled: true, control, badge: None }
}

impl Row {
    /// Faded, and its control can't be used (`add_enabled_ui(false)`).
    fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    fn json(&self) -> Value {
        json!({ "key": self.key, "title": self.title, "desc": self.desc, "enabled": self.enabled, "control": self.control, "badge": self.badge })
    }
}

fn toggle(on: bool) -> Value {
    json!({ "kind": "toggle", "on": on })
}

/// A dropdown `width` wide, its options as (value, label).
fn choice(value: &str, options: Vec<(String, String)>, width: u32) -> Value {
    let label = options.iter().find(|(v, _)| v == value).map(|(_, l)| l.clone()).unwrap_or_default();
    let options: Vec<Value> = options.into_iter().map(|(v, l)| json!({ "value": v, "label": l })).collect();
    json!({ "kind": "choice", "value": value, "label": label, "options": options, "width": width })
}

/// A step slider (`step_slider_home`): `labels` names the value, the low end and the high.
fn slider(v: f32, (lo, hi, step): (f32, f32, f32), fill_from: Option<f32>, home: Option<f32>, text: impl Fn(f32) -> String) -> Value {
    json!({
        "kind": "slider", "value": v, "min": lo, "max": hi, "step": step, "fillFrom": fill_from, "home": home,
        "label": text(v), "lo": text(lo), "hi": text(hi),
        // Each step's label, for the value shown while dragging.
        "labels": steps(lo, hi, step).map(&text).collect::<Vec<_>>(),
    })
}

fn steps(lo: f32, hi: f32, step: f32) -> impl Iterator<Item = f32> {
    let n = ((hi - lo) / step).round() as usize;
    (0..=n).map(move |i| lo + i as f32 * step)
}

/// Pills (`widgets::pill`): each `{label, glyph, primary, act}`, its act sent as this
/// row's value.
fn pill(label: &str, glyph: Option<&str>, primary: bool, act: &str) -> Value {
    json!({ "label": label, "glyph": glyph, "primary": primary, "act": act })
}

fn pills(pills: Vec<Value>) -> Value {
    json!({ "kind": "pills", "pills": pills })
}

fn none() -> Value {
    json!({ "kind": "none" })
}

fn busy() -> Value {
    json!({ "kind": "busy" })
}

/// A section (`settings_section`): a heading, maybe a note under it, a card of rows, and
/// maybe a line under the card.
struct Section {
    title: String,
    /// What the heading shows on its right (the theme picked).
    value: Option<String>,
    note: Option<String>,
    rows: Vec<Row>,
    below: Option<String>,
}

fn section(title: &str, rows: Vec<Row>) -> Section {
    Section { title: title.to_owned(), note: None, rows, value: None, below: None }
}

/// What the rows read besides what's kept.
pub(crate) struct Sources<'a> {
    pub play: &'a Play,
    pub audio: &'a AudioHandle,
    pub backend: &'a Backend,
    pub content: &'a mut Content,
}

fn pages_of(tab: Tab, s: &mut Sources) -> Vec<Section> {
    match tab {
        Tab::Playback => vec![playback(s), tempo(s.play.jam_active())],
        Tab::Sound => vec![sound(s)],
        Tab::Equalizer => vec![equalizer()],
        Tab::Lyrics => lyrics(s),
        Tab::Videos => vec![videos(s)],
        Tab::Content => content(s),
        Tab::Themes => themes(),
        Tab::Appearance => vec![appearance()],
        Tab::AppIcon => vec![app_icon()],
        Tab::Account => vec![account(s)],
        Tab::Connections => vec![connections(), import(s.backend)],
        Tab::General => general(),
        Tab::Downloads => vec![downloads(s)],
        Tab::Advanced => advanced(s),
        Tab::About => vec![about(), sign_off()],
    }
}

fn player_settings(s: &Sources) -> crate::player::Settings {
    s.play.with(|p| p.settings.clone())
}

/// Settings › Playback (`settings_playback`).
fn playback(s: &Sources) -> Section {
    let p = player_settings(s);
    let mut rows = vec![
        row("autoplay", tr!("settings-autoplay"), Some(tr!("settings-autoplay-desc")), toggle(p.autoplay)),
        row("pick_up_queue", tr!("settings-pick-up-queue"), Some(tr!("settings-pick-up-queue-desc")), toggle(p.pick_up_queue)),
        row("resume_on_open", tr!("settings-resume-on-open"), Some(tr!("settings-resume-on-open-desc")), toggle(flag("resume_on_open", false))),
        // Read as Shuffle is turned on during an album (`play.rs`, `ToggleShuffle`).
        row("shuffle_unplayed_albums", tr!("settings-shuffle-unplayed-albums"), Some(tr!("settings-shuffle-unplayed-albums-desc")), toggle(flag("shuffle_unplayed_albums", false))),
        row("smart_shuffle", tr!("settings-smart-shuffle"), Some(tr!("settings-smart-shuffle-desc")), toggle(p.smart_shuffle)),
        // Off (and shown off) while crossfade is on: songs overlap rather than chaining end to end.
        row("gapless", tr!("settings-gapless-playback"), Some(tr!("settings-gapless-playback-desc")), toggle(!p.crossfade && p.gapless)).enabled(!p.crossfade),
        row("crossfade", tr!("settings-crossfade-songs"), Some(tr!("settings-crossfade-songs-desc")), toggle(p.crossfade)),
    ];
    if p.crossfade {
        let max = crate::player::CROSSFADE_MAX as f32;
        rows.push(row("crossfade_secs", tr!("settings-crossfade-length"), None, slider(p.crossfade_secs as f32, (1.0, max, 1.0), None, None, |v| format!("{v} s"))));
        let styles = crate::audio::CrossfadeStyle::ALL.iter().map(|c| (c.key().to_owned(), c.label().to_owned())).collect();
        rows.push(row("crossfade_style", tr!("settings-crossfade-style"), Some(tr!("settings-crossfade-style-desc")), choice(crossfade_style().key(), styles, 160)));
        rows.push(row("crossfade_skips", tr!("settings-crossfade-when-skipping"), Some(tr!("settings-crossfade-when-skipping-desc")), toggle(p.crossfade_skips)));
    }
    rows.push(row("skip_silence", tr!("settings-skip-silence"), Some(tr!("settings-skip-silence-desc")), toggle(flag("skip_silence", false))));
    rows.push(row("keep_screen_on", tr!("settings-keep-screen-on"), Some(tr!("settings-keep-screen-on-desc")), toggle(flag("keep_screen_on", false))));
    // The phone's own: Android's player on the lock screen, or Onii-Sound's whole page
    // over it (the app's `LockScreenActivity`, which reads this through `api::setting`).
    let lock_screens = vec![("simple".to_owned(), tr!("settings-lock-screen-simple").to_owned()), ("full".to_owned(), tr!("settings-lock-screen-full").to_owned())];
    rows.push(row("lock_screen", tr!("settings-lock-screen"), Some(tr!("settings-lock-screen-desc")), choice(&lock_screen(), lock_screens, 140)));
    section(tr!("settings-playback"), rows)
}

/// Settings › Playback › Lock screen: `simple` (Android's player) or `full`.
fn lock_screen() -> String {
    let full = get("lock_screen").as_deref() == Some("full");
    (if full { "full" } else { "simple" }).to_owned()
}

/// A speed as it's shown: 1×, 1.5×, 1.25×.
fn times(v: f32) -> String {
    format!("{}×", (v * 100.0).round() / 100.0)
}

/// A transpose as it's shown: 0, +2, −3.
fn semitones(n: i32) -> String {
    match n {
        0 => "0".to_owned(),
        n if n > 0 => format!("+{n}"),
        n => format!("\u{2212}{}", -n),
    }
}

/// What Speed and effects has off normal, as the player bar's speed button says it
/// (`shell::tempo_parts`): "1.25×", "+2 semitones", "Reverb 40%". For Now playing's menu's
/// row; nothing while it's off, or held normal in a jam.
pub(crate) fn tempo_parts() -> Vec<String> {
    if IN_JAM.load(std::sync::atomic::Ordering::Relaxed) || !flag("tempo", false) {
        return Vec::new();
    }
    let (speed, transpose, reverb) = passing(|ps| (ps.speed.unwrap_or(1.0), ps.transpose, ps.reverb));
    [
        ((speed - 1.0).abs() > 0.001).then(|| times(speed)),
        (transpose != 0).then(|| tr!("player-pitch-semitones", pitch = semitones(transpose), count = transpose.abs())),
        (reverb > 0).then(|| tr!("player-reverb-amount", percent = reverb)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Settings › Playback › Speed and effects (`settings_tempo`). In a Listen together room
/// they're held normal (`sync_tempo`), and say so.
fn tempo(jam: bool) -> Section {
    use crate::audio::reverb::RoomSize;
    use crate::audio::tempo::{MAX_SEMITONES, MAX_SPEED, MIN_SPEED};
    let tempo_on = flag("tempo", false);
    let on = tempo_on && !jam;
    let (speed, transpose, reverb) = passing(|ps| (ps.speed.unwrap_or(1.0), ps.transpose, ps.reverb));
    let max = MAX_SEMITONES as f32;
    let rooms = RoomSize::ALL.iter().map(|r| (r.key().to_owned(), r.label().to_owned())).collect();
    let mut sec = section(
        tr!("settings-playback-speed"),
        vec![
            row("tempo", tr!("settings-playback-speed"), Some(tr!("settings-playback-speed-desc")), toggle(tempo_on)),
            row("speed", tr!("settings-speed"), None, slider(speed, (MIN_SPEED, MAX_SPEED, 0.05), Some(1.0), Some(1.0), times)).enabled(on),
            row("keep_pitch", tr!("settings-keep-pitch"), Some(tr!("settings-keep-pitch-desc")), toggle(flag("keep_pitch", true))).enabled(on),
            row("transpose", tr!("settings-transpose"), Some(tr!("settings-transpose-desc")), slider(transpose as f32, (-max, max, 1.0), Some(0.0), Some(0.0), |v| semitones(v.round() as i32))).enabled(on),
            row("reverb", tr!("settings-reverb"), Some(tr!("settings-reverb-desc")), slider(f32::from(reverb), (0.0, 100.0, 5.0), Some(0.0), Some(0.0), |v| if v < 0.5 { tr!("ui-off").to_owned() } else { format!("{v}%") })).enabled(on),
            row("reverb_room", tr!("settings-reverb-room-size"), None, choice(reverb_room().key(), rooms, 120)).enabled(on),
        ],
    );
    sec.note = jam.then(|| tr!("settings-playback-speed-jam-note").to_owned());
    sec
}

/// A preset's name, in the interface language (`eq_preset_label`).
fn eq_preset_label(name: &'static str) -> &'static str {
    match name {
        "Flat" => tr!("settings-eq-flat"),
        "Bass boost" => tr!("settings-eq-bass-boost"),
        "Treble boost" => tr!("settings-eq-treble-boost"),
        "Vocal" => tr!("settings-eq-vocal"),
        "Rock" => tr!("settings-eq-rock"),
        "Pop" => tr!("settings-eq-pop"),
        "Electronic" => tr!("settings-eq-electronic"),
        "Acoustic" => tr!("settings-eq-acoustic"),
        "Classical" => tr!("settings-eq-classical"),
        "Late night" => tr!("settings-eq-late-night"),
        other => other,
    }
}

/// Settings › Equalizer (`settings_equalizer`): its switch, the presets, the ten bands
/// over the curve they make together (`eq_bands`), and Prevent clipping.
fn equalizer() -> Section {
    use crate::audio::eq::{self, BANDS, PRESETS};
    let on = flag("eq", false);
    let gains = eq_gains();
    let name = eq::preset_name(&gains);
    let mut presets: Vec<(String, String)> = PRESETS.iter().map(|(n, _)| ((*n).to_owned(), eq_preset_label(n).to_owned())).collect();
    if name.is_none() {
        presets.insert(0, ("custom".to_owned(), tr!("settings-custom").to_owned()));
    }
    let mut preset = choice(name.unwrap_or("custom"), presets, 180);
    // Custom is what the bands make, not a pick of its own.
    if let Some(Value::Array(o)) = preset.get_mut("options") {
        o.retain(|x| x["value"] != "custom");
    }
    // The curve, sampled on the bands' log axis from the first to the last.
    let response = eq::response(&gains);
    let (lo, hi) = (BANDS[0].ln(), BANDS[9].ln());
    let curve: Vec<f32> = (0..=180).map(|i| response((lo + (hi - lo) * i as f32 / 180.0).exp())).collect();
    let db = |v: f32| match v {
        v if v.abs() < 0.05 => tr!("settings-0-db").to_owned(),
        v if v > 0.0 => format!("+{} dB", (v * 10.0).round() / 10.0),
        v => format!("\u{2212}{} dB", (-v * 10.0).round() / 10.0),
    };
    let bands = json!({
        "kind": "eq", "gains": gains, "curve": curve, "max": eq::MAX_DB,
        "labels": gains.iter().map(|g| db(*g)).collect::<Vec<_>>(),
        "freqs": ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"],
    });
    section(
        tr!("settings-equalizer"),
        vec![
            row("eq", tr!("settings-equalizer"), Some(tr!("settings-equalizer-desc")), toggle(on)),
            row("eq_preset", tr!("settings-preset"), None, preset).enabled(on),
            // Found by the words its hidden label has (`settings-equalizer-search-words`).
            row("eq_band", tr!("settings-equalizer-search-words"), None, bands).enabled(on),
            row("eq_no_clip", tr!("settings-prevent-clipping"), Some(tr!("settings-prevent-clipping-desc")), toggle(flag("eq_no_clip", true))).enabled(on),
        ],
    )
}

/// Settings › Lyrics (`settings_lyrics`): how the lyrics show, their timing, and where
/// they come from. The full frame rate is the desktop's: a phone draws them at its own.
fn lyrics(s: &Sources) -> Vec<Section> {
    use crate::preset::Weight;
    use crate::ui::lyric_prefs::{DECO_SCALE, TEXT_SCALE};
    let theme_default = tr!("settings-theme-default");
    let weight_name = |w: Option<Weight>| match w {
        None => theme_default,
        Some(Weight::Light) => tr!("settings-weight-light"),
        Some(Weight::Regular) => tr!("settings-weight-regular"),
        Some(Weight::Medium) => tr!("settings-weight-medium"),
        Some(Weight::Semibold) => tr!("settings-weight-semibold"),
        Some(Weight::Bold) => tr!("settings-weight-bold"),
        Some(Weight::ExtraBold) => tr!("settings-weight-extra-bold"),
    };
    s.play.lyric_prefs(|p| {
        let mut targets: Vec<(String, String)> = Vec::new();
        for l in crate::i18n::LANGUAGES {
            if !targets.iter().any(|(c, _)| c == l.lyrics) {
                targets.push((l.lyrics.to_owned(), crate::i18n::lyrics_name(l.lyrics).into_owned()));
            }
        }
        let mut looks = vec![(String::new(), theme_default.to_owned())];
        looks.extend(crate::preset::all().iter().map(|t| (t.id.clone(), t.name.clone())));
        let mut weights = vec![(String::new(), theme_default.to_owned())];
        weights.extend(Weight::ALL.iter().map(|w| (w.key().to_owned(), weight_name(Some(*w)).to_owned())));
        let offset = |v: f32| json!({ "kind": "stepper", "label": format!("{v:+.1} s").replace("+0.0", "0.0"), "more": true, "less": true, "moreTip": tr!("settings-later"), "lessTip": tr!("settings-earlier") });
        let n = p.order.len();
        let sources: Vec<Row> = p
            .order
            .iter()
            .enumerate()
            .map(|(i, (pv, on))| {
                let kind = match pv.sync() {
                    crate::lyrics::SyncKind::Syllable => "syllable",
                    crate::lyrics::SyncKind::Word => "word",
                    crate::lyrics::SyncKind::Line => "line",
                    crate::lyrics::SyncKind::Unsynced => "plain",
                };
                let tip = pv.is_netease().then(|| tr!("settings-netease-source-desc"));
                row(&format!("source:{i}"), pv.name(), None, json!({ "kind": "source", "on": on, "sync": kind, "up": i > 0, "down": i + 1 < n, "tip": tip, "upTip": tr!("settings-higher"), "downTip": tr!("settings-lower") }))
            })
            .collect();
        let mut src = section(tr!("settings-lyrics-sources"), sources);
        src.note = Some(tr!("settings-lyrics-sources-note").to_owned());
        vec![
            section(
                tr!("settings-lyrics"),
                vec![
                    row("show_roman", tr!("settings-romanization"), Some(tr!("settings-romanization-desc")), toggle(flag("show_roman", true))),
                    row("show_trans", tr!("settings-translation"), Some(tr!("settings-translation-desc")), toggle(flag("show_trans", true))),
                    row("lyric_lang", tr!("settings-translate-into"), None, choice(&p.target, targets, 210)),
                    row("lyric_look", tr!("settings-lyrics-look"), Some(tr!("settings-lyrics-look-desc")), choice(p.look.as_deref().unwrap_or(""), looks, 210)),
                    row("lyric_scale", tr!("settings-text-size"), Some(tr!("settings-text-size-desc")), stepper(p.text_scale, TEXT_SCALE, tr!("settings-larger"), tr!("settings-smaller"))),
                    row("lyric_weight", tr!("settings-line-weight"), Some(tr!("settings-line-weight-desc")), choice(p.weight.map_or("", Weight::key), weights, 160)),
                    row("lyric_font", tr!("settings-lyrics-font"), Some(tr!("settings-lyrics-font-desc")), lyric_font()),
                    row("lyric_deco_scale", tr!("settings-translation-size"), Some(tr!("settings-translation-size-desc")), stepper(p.deco_scale, DECO_SCALE, tr!("settings-larger"), tr!("settings-smaller"))),
                    row("quick_lyric_scroll", tr!("settings-quick-line-changes"), Some(tr!("settings-quick-line-changes-desc")), toggle(flag("quick_lyric_scroll", false))),
                ],
            ),
            section(
                tr!("settings-lyrics-timing"),
                vec![
                    row("lyric_offset", tr!("settings-timing-offset"), Some(tr!("settings-timing-offset-desc")), offset(p.global_offset)),
                    row("lyric_trim_word", tr!("settings-word-synced-trim"), Some(tr!("settings-word-synced-trim-desc")), offset(p.word_trim)),
                    row("lyric_trim_line", tr!("settings-line-synced-trim"), Some(tr!("settings-line-synced-trim-desc")), offset(p.line_trim)),
                ],
            ),
            src,
        ]
    })
}

/// Settings › Lyrics › Lyrics font (`pages::font_picker`): the app's, or a font the app
/// brings (a phone has no fonts of its own to pick from); one kept from a desktop's
/// settings file shows by its name.
fn lyric_font() -> Value {
    let now = crate::theme::lyric_font_choice();
    let mut fonts = vec![(String::new(), tr!("settings-lyrics-font-app").to_owned())];
    fonts.extend(crate::theme::BUNDLED_FONTS.iter().map(|f| ((*f).to_owned(), (*f).to_owned())));
    if !fonts.iter().any(|(f, _)| *f == now) {
        fonts.push((now.clone(), now.clone()));
    }
    choice(&now, fonts, 210)
}

/// The lyrics settings changed by `f`: kept, handed on as the desktop's are, and drawn.
pub(crate) fn change_lyrics(play: &Play, f: impl FnOnce(&mut crate::ui::lyric_prefs::Prefs)) {
    play.lyric_prefs_mut(|p| {
        f(p);
        p.save(&mut Kept);
        p.share();
    });
    // The lyrics are drawn again, with the romanization or translation they now need.
    crate::look::changed();
    play.request_lyric_extras();
    // A source turned off may leave the song without lyrics: the Lyrics chip follows.
    play.with(|_| ());
}

/// Settings › Sound (`settings_sound`). A phone's volume is the phone's, so there's no
/// Logarithmic volume.
fn sound(s: &Sources) -> Section {
    let level = normalize();
    let what = match level {
        Normalize::Off => tr!("settings-normalization-off-desc"),
        Normalize::Normal => tr!("settings-normalization-normal-desc"),
        Normalize::Quiet => tr!("settings-normalization-quiet-desc"),
    };
    // While a song plays, what it does to this one (`shell::normalization_note`).
    let note = (level != Normalize::Off && s.play.has_current()).then(|| match s.audio.normalization() {
        None => tr!("settings-normalization-song-no-figure").to_owned(),
        Some(db) if db.abs() < 0.05 => tr!("settings-normalization-song-level").to_owned(),
        Some(db) => {
            let by = format!("{:.1}", db.abs());
            if db > 0.0 { tr!("settings-normalization-song-up", db = by) } else { tr!("settings-normalization-song-down", db = by) }
        }
    });
    let desc = note.map_or_else(|| what.to_owned(), |n| format!("{what} {n}"));
    let levels = Normalize::ALL.iter().map(|l| (l.key().to_owned(), l.label().to_owned())).collect();
    let st = stereo();
    let crossfeeds = Crossfeed::ALL.iter().map(|c| (c.key().to_owned(), c.label().to_owned())).collect();
    let shown = if st.mono { Crossfeed::Off } else { st.crossfeed };
    let side = |v: f32| match v {
        0.0 => tr!("settings-centre").to_owned(),
        v if v < 0.0 => format!("L {}", -v),
        v => format!("R {v}"),
    };
    section(
        tr!("settings-sound"),
        vec![
            row("normalize", tr!("settings-volume-normalization"), Some(&desc), choice(level.key(), levels, 120)),
            row("pause_fade", tr!("settings-fade-when-pausing"), Some(tr!("settings-fade-when-pausing-desc")), toggle(flag("pause_fade", true))),
            row("high_quality", tr!("settings-high-quality-audio"), Some(tr!("settings-high-quality-audio-desc")), toggle(flag("high_quality", true))),
            // Nothing for it to do on mono: it's off (and shown off) until then.
            row("crossfeed", tr!("settings-headphone-crossfeed"), Some(tr!("settings-headphone-crossfeed-desc")), choice(shown.key(), crossfeeds, 120)).enabled(!st.mono),
            row("mono", tr!("settings-mono-audio"), Some(tr!("settings-mono-audio-desc")), toggle(st.mono)),
            row("balance", tr!("settings-balance"), Some(tr!("settings-balance-desc")), slider(f32::from(st.balance), (-100.0, 100.0, 5.0), Some(0.0), Some(0.0), side)),
            // A button that opens "Play on" (`play_on_picker`), named for where it plays.
            row("output_device", tr!("settings-output-device"), Some(tr!("settings-output-device-desc-android")), json!({ "kind": "playOn", "label": crate::play_on::label() })),
            row("local_network", tr!("settings-local-network"), Some(tr!("settings-local-network-desc-android")), toggle(crate::play_on::local_network())),
        ],
    )
}

/// Settings › Music videos (`settings_videos`).
fn videos(s: &Sources) -> Section {
    let p = player_settings(s);
    let qualities = crate::video::QUALITIES.iter().map(|h| (h.to_string(), format!("{h}p"))).collect();
    section(
        tr!("settings-music-videos"),
        vec![
            row("play_songs", tr!("settings-songs-not-videos"), Some(tr!("settings-songs-not-videos-desc")), toggle(p.play_songs)),
            row("show_video", tr!("settings-show-music-videos"), Some(tr!("settings-show-music-videos-desc")), toggle(p.show_video)),
            row("video_quality", tr!("settings-video-quality"), Some(tr!("settings-video-quality-desc")), choice(&crate::play::video_quality().to_string(), qualities, 120)),
            row("ambient_light", tr!("settings-ambient-light"), Some(tr!("settings-ambient-light-desc")), toggle(crate::play::ambient_light())),
            row("animated_covers", tr!("settings-animated-covers"), Some(tr!("settings-animated-covers-desc")), toggle(crate::play::animated_covers())),
            row("hide_search_videos", tr!("settings-hide-videos-in-search"), Some(tr!("settings-hide-videos-in-search-desc")), toggle(flag("hide_search_videos", false))),
            row("sponsorblock", tr!("settings-skip-non-music-parts"), Some(tr!("settings-skip-non-music-parts-desc")), toggle(flag("sponsorblock", false))),
        ],
    )
}

/// Settings › Content & ratings (`settings_content`).
fn content(s: &Sources) -> Vec<Section> {
    let p = player_settings(s);
    let hold = get("ratings_unlike_hold_ms").and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(600.0, |v| v.round().clamp(200.0, 3000.0));
    let safe = flag("ratings_confirm_unlike", true);
    let ratings = vec![
        row("ratings_player_button", tr!("settings-ratings-player-button"), Some(tr!("settings-ratings-player-button-desc")), toggle(flag("ratings_player_button", true))),
        row("ratings_list_icons", tr!("settings-ratings-list-icons"), Some(tr!("settings-ratings-list-icons-desc")), toggle(flag("ratings_list_icons", true))),
        row("ratings_dim_disliked", tr!("settings-ratings-dim-disliked"), Some(tr!("settings-ratings-dim-disliked-desc")), toggle(flag("ratings_dim_disliked", true))),
        row("ratings_skip_disliked", tr!("settings-ratings-skip-disliked"), Some(tr!("settings-ratings-skip-disliked-desc")), toggle(flag("ratings_skip_disliked", false))),
        row("ratings_dislike_notices", tr!("settings-ratings-dislike-notices"), Some(tr!("settings-ratings-dislike-notices-desc")), toggle(flag("ratings_dislike_notices", true))),
        row("ratings_unlike_notices", tr!("settings-ratings-unlike-notices"), Some(tr!("settings-ratings-unlike-notices-desc")), toggle(flag("ratings_unlike_notices", true))),
        row("ratings_confirm_unlike", tr!("settings-ratings-safe-likes"), Some(tr!("settings-ratings-safe-likes-desc")), toggle(safe)),
        // Only with Safe likes on (`settings_content`): how long the heart is held.
        row("ratings_unlike_hold_ms", tr!("settings-ratings-hold-to-remove"), None, slider(hold, (200.0, 3000.0, 50.0), Some(600.0), Some(600.0), |v| format!("{v:.0} ms"))).enabled(safe),
    ];
    vec![
        section(
            tr!("settings-content"),
            vec![
                row("hide_explicit", tr!("settings-hide-explicit-songs"), Some(tr!("settings-hide-explicit-songs-desc")), toggle(p.hide_explicit)),
                row("podcasts", tr!("settings-show-podcasts"), Some(tr!("settings-show-podcasts-desc")), toggle(podcasts())),
                row("comments", tr!("settings-show-comments"), Some(tr!("settings-show-comments-desc")), toggle(flag("comments", false))),
                // Only with hiding on: it's off (and shown off) until then.
                row("restricted_mode", tr!("settings-use-youtubes-restricted-mode"), Some(tr!("settings-use-youtubes-restricted-mode-desc")), toggle(p.hide_explicit && restricted_mode()))
                    .enabled(p.hide_explicit),
            ],
        ),
        section(tr!("settings-song-ratings"), ratings),
    ]
}

/// A step's worth of a percentage (`percent_stepper`): its value as "N%", and whether it
/// can go up or down.
fn stepper(v: f32, (min, max, _): (f32, f32, f32), more: &str, less: &str) -> Value {
    json!({ "kind": "stepper", "label": format!("{:.0}%", v * 100.0), "more": v < max - 0.001, "less": v > min + 0.001, "moreTip": more, "lessTip": less })
}

/// A percentage stepped up or down, in hundredths so steps land on exact values.
fn step(v: f32, (min, max, step): (f32, f32, f32), up: bool) -> f32 {
    let snap = |x: f32| (x * 100.0).round() / 100.0;
    if up { snap(v + step).min(max) } else { snap(v - step).max(min) }
}

/// A colour to pick (`colorpick::button`): the swatch beside a control.
fn swatch(color: &str, key: &str, name: &str) -> Value {
    json!({ "color": color, "key": key, "name": name })
}

/// The look changed: kept, and the app reads it again.
fn choose_look(changes: Value) -> anyhow::Result<()> {
    crate::look::choose(&changes.to_string())?;
    crate::look::tell_app();
    Ok(())
}

/// Settings › Themes (`settings_themes`): light or dark, the accent colour, and the
/// themes to pick from. There's no colour file on a phone.
fn themes() -> Vec<Section> {
    use crate::theme::Appearance;
    let c = crate::look::choices();
    let mode = match c.mode.as_str() {
        "light" => Appearance::Light,
        "dark" => Appearance::Dark,
        _ => Appearance::System,
    };
    let modes = Appearance::ALL.iter().map(|a| (a.key().to_owned(), a.label().to_owned())).collect();
    // System is offered where the phone has an accent to follow (Android 12 on).
    let has_system = crate::theme::system_accent().is_some();
    let source = match c.accent.as_str() {
        "system" if has_system => "system",
        a if crate::preset::hex(a).is_some() => "custom",
        _ => "",
    };
    let mut sources = vec![(String::new(), tr!("ui-theme").to_owned())];
    if has_system {
        sources.push(("system".to_owned(), tr!("ui-system").to_owned()));
    }
    sources.push(("custom".to_owned(), tr!("settings-custom").to_owned()));
    let mut accent = choice(source, sources, 120);
    if source == "custom" {
        accent["swatch"] = swatch(&c.accent, "accent_color", tr!("settings-custom-accent-colour"));
    }
    let desc = if has_system { tr!("settings-accent-desc-android") } else { tr!("settings-accent-desc-android-no-system") };
    let current = crate::preset::get(&c.theme).name.clone();
    let cards: Vec<Value> = crate::preset::all()
        .iter()
        .map(|p| {
            let byline = if p.creators.is_empty() { tr!("extra-built-in").to_owned() } else { tr!("extra-theme-author", name = p.creators.join(", ")) };
            json!({
                "id": p.id, "name": p.name, "byline": byline, "cover": crate::preset::cover(&p.id).is_some(),
                "selected": crate::preset::get(&c.theme).id == p.id,
                "search": format!("{} {} {}", p.name, p.creators.join(" "), p.blurb),
            })
        })
        .collect();
    let mut gallery = section(tr!("settings-themes"), vec![row("theme", tr!("settings-themes"), None, json!({ "kind": "themes", "cards": cards }))]);
    gallery.note = Some(tr!("settings-themes-note").to_owned());
    gallery.value = Some(current);
    vec![
        section(
            tr!("settings-colours"),
            vec![
                row("mode", tr!("settings-mode"), Some(tr!("settings-mode-desc")), choice(mode.key(), modes, 160)),
                row("accent", tr!("settings-accent-colour"), Some(desc), accent),
                row("accent_controls", tr!("settings-accent-coloured-controls"), Some(tr!("settings-accent-coloured-controls-desc")), toggle(c.accent_controls)),
            ],
        ),
        gallery,
    ]
}

/// Settings › Appearance (`settings_appearance`): what a phone draws of it. The window's
/// material, title bar, centred search bar, zoom and smooth scrolling are the desktop's;
/// Frosted glass comes with its drawing.
fn appearance() -> Section {
    use crate::scene::{BG_BRIGHTNESS, BG_SPEED};
    let c = crate::look::choices();
    let bg_speed = c.bg_speed.unwrap_or(1.0);
    let bg_brightness = c.bg_brightness.unwrap_or(1.0);
    let mut flat = toggle(c.flat_bg);
    if c.flat_bg {
        let color = if crate::preset::hex(&c.flat_color).is_some() {
            c.flat_color.clone()
        } else {
            // The theme's own colour until one's picked.
            crate::look::hex(crate::preset::get(&c.theme).solid())
        };
        flat["swatch"] = swatch(&color, "flat_color", tr!("settings-flat-background-colour"));
    }
    let mut fonts = vec![(String::new(), tr!("settings-themes-font").to_owned())];
    fonts.extend(crate::theme::BUNDLED_FONTS.iter().map(|f| ((*f).to_owned(), (*f).to_owned())));
    let (min, _, _) = crate::theme::ANIM_SPEED_RANGE;
    let anim = c.anim_speed.unwrap_or(1.0);
    let off = anim >= crate::theme::ANIM_OFF;
    let anim_label = if off { tr!("ui-off").to_owned() } else { format!("{:.0}%", anim * 100.0) };
    let anim_step = json!({ "kind": "stepper", "label": anim_label, "more": !off, "less": anim > min + 0.001, "moreTip": tr!("settings-faster"), "lessTip": tr!("settings-slower") });
    section(
        tr!("settings-appearance"),
        vec![
            row("seek_knob", tr!("settings-always-show-seek-knob"), Some(tr!("settings-always-show-seek-knob-desc")), toggle(c.seek_knob)),
            row("anim_bg", tr!("settings-animated-background"), Some(tr!("settings-animated-background-desc")), toggle(c.anim_bg.unwrap_or(true))),
            row("bg_speed", tr!("settings-background-speed"), Some(tr!("settings-background-speed-desc")), stepper(bg_speed, BG_SPEED, tr!("settings-faster"), tr!("settings-slower"))),
            row("bg_brightness", tr!("settings-background-brightness"), Some(tr!("settings-background-brightness-desc")), stepper(bg_brightness, BG_BRIGHTNESS, tr!("settings-brighter"), tr!("settings-darker"))),
            row("flat_bg", tr!("settings-flat-background"), Some(tr!("settings-flat-background-desc")), flat),
            row("reactive_bg", tr!("settings-pulse-with-the-music"), Some(tr!("settings-pulse-with-the-music-desc")), toggle(c.reactive_bg.unwrap_or(true))),
            row("visualizer", tr!("settings-visualizer"), Some(tr!("settings-visualizer-desc")), toggle(flag("visualizer", false))),
            row("dim_bright", tr!("settings-dim-bright-covers"), Some(tr!("settings-dim-bright-covers-desc")), toggle(c.dim_bright.unwrap_or(true))),
            row("font", tr!("settings-font"), Some(tr!("settings-font-desc-android")), choice(&c.font, fonts, 220)),
            row("anim_speed", tr!("settings-animation-speed"), Some(tr!("settings-animation-speed-desc")), anim_step),
        ],
    )
}

/// The launcher's icons: Onii-Sound's mark in its three colourways, the first the one a
/// new install has (the app's plugins/withAppIcons.js makes a launcher entry of each).
const APP_ICONS: [&str; 3] = ["sumi", "washi", "shu"];

/// A colourway's name, the brand's own for the colour behind the mark: ink, paper, red.
fn app_icon_name(id: &str) -> &'static str {
    match id {
        "washi" => "Washi",
        "shu" => "Shu",
        _ => "Sumi",
    }
}

/// The launcher's icon picked (`app_icon`): the first until another is.
pub(crate) fn app_icon_id() -> String {
    get("app_icon").filter(|id| APP_ICONS.contains(&id.as_str())).unwrap_or_else(|| APP_ICONS[0].to_owned())
}

/// Settings › App icon (`settings_app_icon`): the launcher's icon, a tile each. There's
/// no taskbar to preview it on.
fn app_icon() -> Section {
    let current = app_icon_id();
    let tiles: Vec<Value> = APP_ICONS.iter().map(|id| json!({ "id": id, "name": app_icon_name(id), "selected": *id == current })).collect();
    let mut sec = section(tr!("settings-app-icon"), vec![row("app_icon", tr!("settings-app-icon"), Some(tr!("settings-app-icon-note-android")), json!({ "kind": "appicons", "tiles": tiles }))]);
    sec.note = Some(tr!("settings-app-icon-note-android").to_owned());
    sec.value = Some(app_icon_name(&current).to_owned());
    sec
}

/// Settings › Account (`settings_account`). Switching channels is still to come.
fn account(s: &mut Sources) -> Section {
    let a = s.content.account();
    let signed_in = a["signedIn"].as_bool().unwrap_or(false);
    let signing_in = a["signingIn"].as_bool().unwrap_or(false);
    let mut sec = if signed_in {
        let name = a["name"].as_str().unwrap_or("YouTube Music");
        let mut sec = section(
            tr!("settings-account"),
            vec![row("account", name, Some(tr!("settings-signed-in-desc-android")), pills(vec![pill(tr!("settings-sign-out"), Some("LOG_OUT"), false, "signOut")]))],
        );
        if let Some(crate::content::ChannelChoice { options, current, switching }) = s.content.channel_choice() {
            let mut picker = choice(&current, options, 220);
            if switching {
                picker["label"] = json!(tr!("settings-switching"));
            } else if picker["label"] == "" {
                picker["label"] = json!(tr!("settings-another-channel"));
            }
            sec.rows.push(row("channel", tr!("settings-channel"), Some(tr!("settings-channel-desc")), picker).enabled(!switching));
        }
        sec
    } else {
        let control = if signing_in { busy() } else { pills(vec![pill(tr!("settings-sign-in-with-google"), Some("CIRCLE_USER"), true, "signIn")]) };
        // Or the Cookie header, copied from a computer's browser and pasted in a sheet.
        let cookies = json!({
            "kind": "cookies", "label": tr!("settings-paste-cookies"), "title": tr!("settings-sign-in-with-cookies"),
            "instructions": tr!("settings-cookie-instructions-android"), "hint": tr!("settings-cookie-hint"), "submit": tr!("settings-sign-in"),
        });
        section(
            tr!("settings-account"),
            vec![
                row("account", tr!("settings-not-signed-in"), Some(tr!("settings-not-signed-in-desc")), control),
                row("cookies", tr!("settings-sign-in-with-cookies"), Some(tr!("settings-sign-in-with-cookies-desc")), cookies).enabled(!signing_in),
            ],
        )
    };
    if signing_in && !signed_in {
        sec.below = Some(tr!("settings-sign-in-finish").to_owned());
    }
    sec
}

/// Settings › Connections (`settings_connections`): Last.fm and ListenBrainz, which hear
/// what plays. The Stream Deck plugin is the desktop's.
fn connections() -> Section {
    let (lastfm_busy, lb_busy, token, server) = passing(|ps| {
        let server = ps.lb_server.get_or_insert_with(|| crate::listenbrainz::server().unwrap_or_default()).clone();
        (ps.lastfm_busy, ps.lb_busy, ps.lb_token.clone(), server)
    });
    let lastfm = crate::lastfm::user();
    let available = crate::lastfm::available();
    let desc = match &lastfm {
        Some(name) => tr!("settings-lastfm-connected", name = name.as_str()),
        None if !available => tr!("settings-lastfm-unavailable").to_owned(),
        None if lastfm_busy => tr!("settings-lastfm-allow").to_owned(),
        None => tr!("settings-lastfm-desc").to_owned(),
    };
    let control = if lastfm.is_some() {
        pills(vec![pill(tr!("settings-disconnect"), None, false, "disconnect")])
    } else if lastfm_busy {
        busy()
    } else if available {
        pills(vec![pill(tr!("settings-connect"), None, false, "connect")])
    } else {
        none()
    };
    let mut rows = vec![row("lastfm", "Last.fm", Some(&desc), control)];
    let lb = crate::listenbrainz::user();
    let desc = match (&lb, crate::listenbrainz::server_host()) {
        (Some(name), Some(server)) => tr!("settings-listenbrainz-connected-server", name = name.as_str(), server = server),
        (Some(name), None) => tr!("settings-listenbrainz-connected", name = name.as_str()),
        (None, _) => tr!("settings-listenbrainz-desc").to_owned(),
    };
    let typed = !token.trim().is_empty();
    let control = if lb.is_some() {
        pills(vec![pill(tr!("settings-disconnect"), None, false, "disconnect")])
    } else if lb_busy {
        busy()
    } else {
        pills(vec![pill(tr!("settings-connect"), None, typed, "connect")])
    };
    rows.push(row("listenbrainz", "ListenBrainz", Some(&desc), control));
    // Not connected: the token, where to get it, and the server (`text_field`).
    if lb.is_none() {
        rows.push(row(
            "lb_token",
            &format!("ListenBrainz {desc}"),
            None,
            json!({
                "kind": "field", "label": tr!("settings-user-token"), "value": token, "hint": tr!("settings-listenbrainz-token-hint"), "submit": "listenbrainz",
                "link": { "label": tr!("settings-listenbrainz-token-link"), "url": "https://listenbrainz.org/settings/" },
            }),
        ));
        rows.push(row(
            "lb_server",
            &format!("ListenBrainz {desc}"),
            None,
            json!({ "kind": "field", "label": tr!("settings-listenbrainz-server"), "value": server, "hint": tr!("settings-listenbrainz-server-hint"), "submit": "listenbrainz" }),
        ));
    }
    section(tr!("settings-connections"), rows)
}

/// Settings › Connections › Import (`transfer::settings_section`): the Spotify transfer,
/// its account, and how often synced playlists are checked.
fn import(backend: &crate::backend::Backend) -> Section {
    let (rows, below) = crate::transfer_view::settings_rows(backend);
    let rows = rows
        .into_iter()
        .map(|r| {
            let control = match r.control {
                Some(c) => c,
                None if r.busy => busy(),
                None => pills(r.pills.iter().map(|(label, primary, act)| pill(label, None, *primary, act)).collect()),
            };
            let mut row = row(r.key, &r.title, Some(&r.desc), control);
            row.badge = (r.key == "transfer").then_some("spotify");
            row
        })
        .collect();
    Section { below, ..section(tr!("transfer-import"), rows) }
}

/// Settings › Downloads (`settings_downloads`). The folder is the phone's Music folder:
/// Android gives an app no other by its path, so it has no Change.
fn downloads(s: &Sources) -> Section {
    use crate::downloads::{FileFormat, FileLyrics};
    let folder = crate::downloads::folder().display().to_string();
    let lyric = |m: FileLyrics| match m {
        FileLyrics::Synced => tr!("settings-file-lyrics-synced"),
        FileLyrics::Plain => tr!("settings-file-lyrics-plain"),
        FileLyrics::Off => tr!("settings-file-lyrics-off"),
    };
    let format = |f: FileFormat| match f {
        FileFormat::Aac => tr!("settings-file-format-aac"),
        FileFormat::Opus => tr!("settings-file-format-opus"),
    };
    let mut rows = vec![
        row("download_dir", tr!("settings-download-folder"), Some(&folder), none()),
        row("download_liked", tr!("settings-download-liked"), Some(tr!("settings-download-liked-desc")), toggle(s.content.download_liked())),
        row("kept_cleanup", tr!("settings-kept-cleanup"), Some(tr!("settings-kept-cleanup-desc")), toggle(crate::downloads::cleanup())),
        row("download_folder_per_list", tr!("settings-folder-per-list"), Some(tr!("settings-folder-per-list-desc")), toggle(crate::downloads::per_list())),
        row(
            "download_lyrics",
            tr!("settings-file-lyrics"),
            Some(tr!("settings-file-lyrics-desc")),
            choice(crate::downloads::file_lyrics().key(), FileLyrics::ALL.iter().map(|m| (m.key().to_owned(), lyric(*m).to_owned())).collect(), 160),
        ),
        row(
            "download_format",
            tr!("settings-file-format"),
            Some(tr!("settings-file-format-desc")),
            choice(crate::downloads::format().key(), FileFormat::ALL.iter().map(|f| (f.key().to_owned(), format(*f).to_owned())).collect(), 160),
        ),
    ];
    if crate::downloads::format() == FileFormat::Opus {
        let only = if crate::downloads::opus_only() { "1" } else { "0" };
        let options = vec![("0".to_owned(), tr!("settings-no-opus-aac").to_owned()), ("1".to_owned(), tr!("settings-no-opus-skip").to_owned())];
        rows.push(row("download_opus_only", tr!("settings-no-opus"), Some(tr!("settings-no-opus-desc")), choice(only, options, 160)));
    }
    Section { note: Some(tr!("settings-downloads-note").to_owned()), ..section(tr!("settings-downloads"), rows) }
}

/// Where Settings › General › Open on leads (`start_page_label`).
fn start_page_label(page: &Page) -> String {
    match page {
        Page::Explore => tr!("nav-explore").to_owned(),
        Page::Library(tab) => tr!("nav-library-section", tab = tab.label()),
        _ => tr!("settings-home").to_owned(),
    }
}

/// Settings › General: Language, Song info and, of Window, Open on.
fn general() -> Vec<Section> {
    use crate::i18n;
    use crate::locale::{COUNTRIES, LANGUAGES};
    let system = tr!("settings-language-system", language = i18n::name(i18n::resolve(None)));
    let mut languages = vec![(String::new(), system)];
    languages.extend(i18n::LANGUAGES.iter().map(|l| (l.locale.to_owned(), i18n::name(l.locale))));
    let loc = locale();
    let song_languages = LANGUAGES.iter().map(|l| (l.0.to_owned(), crate::locale::language_label(l))).collect();
    let countries = COUNTRIES.iter().map(|c| (c.0.to_owned(), i18n::country_name(c.0))).collect();
    let start = START_PAGES.iter().find(|(k, ..)| Some(*k) == get("start_page").as_deref()).map_or(Page::Home, |(.., p)| p.clone());
    let pages = START_PAGES
        .iter()
        // Podcasts is a Library tab only with Settings › Content › Show podcasts on.
        .filter(|(_, p)| *p != Page::Library(LibTab::Podcasts) || podcasts() || start == *p)
        .map(|(k, p)| ((*k).to_owned(), start_page_label(p)))
        .collect();
    let start_key = START_PAGES.iter().find(|(.., p)| *p == start).map_or("home", |(k, ..)| k);
    vec![
        section(
            tr!("settings-language"),
            vec![row("language", tr!("settings-language"), Some(tr!("settings-language-desc")), choice(&language().unwrap_or_default(), languages, 210))],
        ),
        section(
            tr!("settings-song-info"),
            vec![
                row("content_language", tr!("settings-song-info-language"), Some(tr!("settings-song-info-language-desc")), choice(loc.hl, song_languages, 210)),
                row("content_country", tr!("settings-song-info-country"), Some(tr!("settings-song-info-country-desc")), choice(loc.gl, countries, 210)),
            ],
        ),
        // What Copy link hands out (`content.rs`, `Share`).
        section(tr!("settings-sharing"), vec![row("youtube_links", tr!("settings-youtube-links"), Some(tr!("settings-youtube-links-desc")), toggle(youtube_links()))]),
        hidden_on_home(),
        section(tr!("settings-window"), vec![row("start_page", tr!("settings-open-on"), Some(tr!("settings-open-on-desc")), choice(start_key, pages, 200))]),
    ]
}

/// Settings › General › Hidden on Home (`settings_home`): the sections hidden from Home
/// (each one's ⋮ › Hide this section), each with Show, which brings it back.
fn hidden_on_home() -> Section {
    let hidden = crate::content::hidden_home();
    if hidden.is_empty() {
        return section(tr!("settings-hidden-home"), vec![row("hidden_home_none", tr!("settings-hidden-home-none"), None, none())]);
    }
    let rows = hidden.iter().map(|t| row("hidden_home_show", crate::model::shelf_title(t), None, pills(vec![pill(tr!("settings-hidden-home-show"), None, false, t)]))).collect();
    section(tr!("settings-hidden-home"), rows)
}

fn proxy_key(s: &Setting) -> &'static str {
    match s {
        Setting::System => "system",
        Setting::Off => "off",
        Setting::Custom(_) => "custom",
    }
}

/// Settings › Advanced: of it, the settings file, Network and Storage (the rest is how the
/// desktop's window is drawn).
fn advanced(s: &Sources) -> Vec<Section> {
    let (mode, url, saved, error, test) = passing(|ps| {
        let saved = ps.proxy_saved.get_or_insert_with(|| proxy::active().clone()).clone();
        let mode = ps.proxy_mode.clone().unwrap_or_else(|| saved.clone());
        let url = ps.proxy_url.get_or_insert_with(|| if let Setting::Custom(u) = &saved { u.clone() } else { String::new() }).clone();
        (mode, url, saved, ps.proxy_error.clone(), ps.proxy_test.clone())
    });
    let modes = [Setting::System, Setting::Off, Setting::Custom(String::new())].iter().map(|m| (proxy_key(m).to_owned(), m.label().to_owned())).collect();
    let mut net = section(
        tr!("settings-network"),
        vec![
            // No Backup stream: it's yt-dlp's, which a phone can't run.
            row("proxy", tr!("settings-proxy"), Some(tr!("settings-proxy-desc")), choice(proxy_key(&mode), modes, 220)),
        ],
    );
    match &mode {
        Setting::System => {
            let desc = match proxy::system() {
                Some(p) => tr!("settings-proxy-environment-sets", proxy = proxy::redact(&p)),
                None => tr!("settings-proxy-environment-none").to_owned(),
            };
            net.rows.push(row("system_proxy", tr!("settings-system-proxy"), Some(&desc), none()));
        }
        // The address, Save and its note, across the card (`text_field`).
        Setting::Custom(_) => {
            let done = saved == Setting::Custom(url.trim().to_owned());
            net.rows.push(row(
                "proxy_url",
                tr!("settings-proxy-address"),
                None,
                json!({
                    "kind": "field", "label": tr!("settings-address"), "value": url,
                    "hint": "http://127.0.0.1:8080 or socks5://user:pass@host:1080",
                    "save": { "label": if done { tr!("settings-saved") } else { tr!("settings-save") }, "primary": !done, "key": "proxy_url_save" },
                    "submit": "proxy_url_save",
                    "note": tr!("settings-proxy-password-note-system"),
                }),
            ));
        }
        Setting::Off => {}
    }
    if let Some(e) = error {
        net.rows.push(row("proxy_error", &e, None, json!({ "kind": "error" })));
    }
    let (desc, control) = match &test {
        Some(None) => (tr!("settings-checking").to_owned(), busy()),
        Some(Some(msg)) => (msg.clone(), pills(vec![pill(tr!("settings-test"), None, false, "test")])),
        None => (tr!("settings-proxy-test-desc").to_owned(), pills(vec![pill(tr!("settings-test"), None, false, "test")])),
    };
    net.rows.push(row("proxy_test", tr!("settings-test-connection"), Some(&desc), control));
    let cache = passing(|ps| ps.cache);
    if matches!(cache, Cache::Unknown) {
        measure_cache(s.backend);
    }
    let desc = match cache {
        Cache::Clearing => tr!("settings-clearing").to_owned(),
        Cache::Known(n) => crate::cache::size_text(n),
        Cache::Unknown | Cache::Measuring => tr!("settings-measuring").to_owned(),
    };
    let storage = section(tr!("settings-storage"), vec![row("cache", tr!("settings-cache"), Some(&desc), pills(vec![pill(tr!("settings-clear-cache"), None, false, "clear")]))]);
    // Export… and Import… (`settings_advanced`), through Android's own Save and Open.
    let file = row(
        "settings_file",
        tr!("settings-settings-file"),
        Some(tr!("settings-settings-file-desc-android")),
        pills(vec![pill(tr!("settings-import-settings"), None, false, "import"), pill(tr!("settings-export-settings"), None, false, "export")]),
    );
    vec![section(tr!("settings-advanced"), vec![file]), net, storage]
}

fn measure_cache(backend: &Backend) {
    passing(|ps| ps.cache = Cache::Measuring);
    let dir = backend.data_dir().to_owned();
    std::thread::spawn(move || {
        let n = crate::cache::size(&dir);
        passing(|ps| {
            if matches!(ps.cache, Cache::Measuring) {
                ps.cache = Cache::Known(n);
            }
        });
        changed();
    });
}

/// Clear the cache (the confirm dialog's Clear): the toast says what it freed.
pub(crate) fn clear_cache(backend: &Backend) {
    passing(|ps| ps.cache = Cache::Clearing);
    changed();
    let dir = backend.data_dir().to_owned();
    std::thread::spawn(move || {
        let freed = crate::cache::clear(&dir, true);
        passing(|ps| ps.cache = Cache::Unknown);
        emit(Event::Player { json: json!({ "type": "Toast", "text": tr!("settings-cache-cleared", size = crate::cache::size_text(freed)) }).to_string() });
        changed();
    });
}

/// The cache's size as last measured, for the dialog asking to clear it.
pub(crate) fn cache_known() -> Option<u64> {
    passing(|ps| if let Cache::Known(n) = ps.cache { Some(n) } else { None })
}

/// Settings › About (`settings_about`): the version, and the credits. There are no log
/// files to open: Android keeps the app's log.
fn about() -> Section {
    let version = crate::update::build_version();
    let mut rows = vec![row("version", &format!("Onii-Sound {version}"), Some(tr!("settings-about-tagline")), pills(vec![pill(tr!("settings-copy"), Some("COPY"), false, "copy")]))];
    for (title, desc) in [
        (tr!("settings-about-based-on"), tr!("settings-about-based-on-credit")),
        (tr!("settings-lyrics"), tr!("settings-about-lyrics-sources")),
        (tr!("settings-themes"), tr!("settings-about-themes-credit")),
        (tr!("settings-background"), tr!("settings-about-background-credit")),
        (tr!("settings-fonts-and-icons"), tr!("settings-about-fonts-credit")),
    ] {
        rows.push(row("credit", title, Some(desc), none()));
    }
    section(tr!("settings-about"), rows)
}

/// The last thing on About (`settings_sign_off`): the app's icon, its name and how many
/// times it's been downloaded, counted on GitHub as the desktop counts it.
fn sign_off() -> Section {
    static UPDATER: std::sync::OnceLock<crate::update::Updater> = std::sync::OnceLock::new();
    let updater = UPDATER.get_or_init(|| crate::update::Updater::new(&crate::data_dir(), false, changed));
    let text = match updater.downloads() {
        Some(n) => {
            let s = n.to_string();
            let mut shown = String::new();
            for (i, c) in s.chars().enumerate() {
                if i > 0 && (s.len() - i).is_multiple_of(3) {
                    shown.push(',');
                }
                shown.push(c);
            }
            tr!("settings-downloads-and-counting", count = n, shown = shown)
        }
        None => tr!("settings-counting-downloads").to_owned(),
    };
    let mut sec = section("", vec![row("sign_off", "Onii-Sound", Some(&text), json!({ "kind": "signoff", "icon": app_icon_id() }))]);
    sec.title.clear();
    sec
}

/// Why a restart is needed to apply what's picked (`restart_reasons`): the language, and
/// the proxy.
fn restart_reasons() -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if crate::i18n::resolve(language().as_deref()) != crate::i18n::current() {
        reasons.push(tr!("settings-language-restart-desc"));
    }
    if passing(|ps| ps.proxy_saved.clone()).is_some_and(|s| s != *proxy::active()) {
        reasons.push(tr!("settings-proxy-restart-desc"));
    }
    reasons
}

fn sections_json(tab: Tab, sections: &[Section], searching: bool) -> Vec<Value> {
    sections
        .iter()
        .enumerate()
        .map(|(i, sec)| {
            // The tab's own first section is named by the header already (`section_label`).
            let heading = !sec.title.is_empty() && !(i == 0 && sec.title == tab.label() && !searching);
            let value = if searching { (sec.title != tab.label()).then(|| tab.label().to_owned()) } else { sec.value.clone() };
            json!({
                "title": sec.title, "heading": heading, "value": value, "note": sec.note,
                "rows": sec.rows.iter().map(Row::json).collect::<Vec<_>>(),
                "below": sec.below,
            })
        })
        .collect()
}

/// Settings as the app shows it: the categories, `tab`'s page, or what `query` finds in
/// all of them (`settings_body`).
pub(crate) fn view(tab: Option<&str>, query: &str, s: &mut Sources) -> Value {
    let restart = restart_reasons();
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_owned).collect();
    if !words.is_empty() {
        let mut found = Vec::new();
        for tab in Tab::ALL {
            let mut sections = pages_of(tab, s);
            for sec in &mut sections {
                let title = sec.title.clone();
                // The theme cards are narrowed to those that match, their note left out.
                for r in sec.rows.iter_mut().filter(|r| r.control["kind"] == "themes") {
                    if let Some(Value::Array(cards)) = r.control.get_mut("cards") {
                        cards.retain(|c| crate::find::theme_match(&words, &title, c["search"].as_str().unwrap_or_default()));
                    }
                    sec.note = None;
                }
                sec.rows.retain(|r| r.control["kind"] != "signoff");
                sec.rows.retain(|r| match r.control["cards"].as_array() {
                    Some(cards) => !cards.is_empty(),
                    None => crate::find::words_match(&words, &title, &format!("{} {}", r.title, r.desc.as_deref().unwrap_or(""))),
                });
            }
            sections.retain(|sec| !sec.rows.is_empty());
            found.extend(sections_json(tab, &sections, true));
        }
        let none = tr!("settings-no-match", query = query.trim());
        return json!({ "kind": "search", "sections": found, "restart": restart, "noMatch": none });
    }
    match tab.and_then(Tab::of) {
        Some(tab) => json!({ "kind": "page", "tab": tab.id(), "title": tab.label(), "sections": sections_json(tab, &pages_of(tab, s), false), "restart": restart }),
        None => {
            let groups: Vec<Value> = Tab::groups()
                .iter()
                .map(|(title, tabs)| json!({ "title": title, "tabs": tabs.iter().map(|t| json!({ "id": t.id(), "label": t.label(), "icon": t.icon() })).collect::<Vec<_>>() }))
                .collect();
            json!({ "kind": "list", "groups": groups, "restart": restart })
        }
    }
}

/// The page's name, for the header: a category's, or Settings' own.
pub(crate) fn title(tab: Option<&str>) -> &'static str {
    tab.and_then(Tab::of).map_or(tr!("settings-title"), Tab::label)
}

fn player_setting(play: &Play, key: &str, value: Value) -> anyhow::Result<()> {
    play.command(&json!({ "type": "Settings", key: value }).to_string())
}

/// A row's control changed (`key`, as the view names it, and its new `value`). What the
/// app's left to do comes back: `{copy}` (put on the clipboard), `{toast}`, `{restart}`,
/// `{appIcon, appIcons}` (the launcher's icon to switch to, of all of them).
pub(crate) fn set(key: &str, value: &Value, s: &mut Sources) -> anyhow::Result<Value> {
    let on = value.as_bool().unwrap_or(false);
    let text = value.as_str().unwrap_or_default();
    let mut out = json!({});
    match key {
        // The player's own, kept with it (`play.rs`).
        "autoplay" => player_setting(s.play, "autoplay", value.clone())?,
        "pick_up_queue" => player_setting(s.play, "pickUpQueue", value.clone())?,
        "smart_shuffle" => player_setting(s.play, "smartShuffle", value.clone())?,
        "gapless" => player_setting(s.play, "gapless", value.clone())?,
        "crossfade" => player_setting(s.play, "crossfade", value.clone())?,
        "crossfade_secs" => player_setting(s.play, "crossfadeSecs", json!(value.as_f64().unwrap_or(5.0).round() as u64))?,
        "crossfade_skips" => player_setting(s.play, "crossfadeSkips", value.clone())?,
        "play_songs" => player_setting(s.play, "playSongs", value.clone())?,
        "backup_stream" => player_setting(s.play, "backupStream", value.clone())?,
        // The default for new plays; the song playing goes with it (`Action::ToggleVideo`).
        "show_video" => {
            if on != player_settings(s).show_video {
                s.play.command(&json!({ "type": "ToggleVideo" }).to_string())?;
                s.play.save();
            }
        }
        "video_quality" => {
            if let Ok(h) = text.parse::<u32>() {
                s.play.command(&json!({ "type": "VideoQuality", "height": h }).to_string())?;
            }
        }
        "ambient_light" => put_flag(key, on),
        // A Home section hidden from its ⋮, shown again: its Show pill names it.
        "hidden_home_show" => {
            let mut hidden = crate::content::hidden_home();
            hidden.retain(|t| t != text);
            crate::content::set_hidden_home(&hidden);
        }
        // "Play on": this phone (""), or a network speaker by its id. Now playing's button
        // says where it plays, so the player's state goes out again.
        "output_device" => {
            crate::play_on::pick_id(text, s.audio);
            s.play.with(|_| ());
        }
        "local_network" => {
            crate::play_on::set_local_network(on, s.audio);
            s.play.with(|_| ());
        }
        "animated_covers" => {
            put_flag(key, on);
            // How the player stands says whether the cover has a clip.
            s.play.with(|_| ());
        }
        "sponsorblock" => {
            put_flag(key, on);
            s.play.request_segments();
        }
        // With Restricted Mode as it's set (`play.rs`).
        "hide_explicit" => player_setting(s.play, "hideExplicit", value.clone())?,
        "restricted_mode" => {
            put_flag(key, on);
            s.backend.set_hide_explicit(player_settings(s).hide_explicit, on);
        }
        "comments" => {
            put_flag(key, on);
            // The frame says whether Now playing has the Comments tab.
            emit(Event::Player { json: json!({ "type": "Frame" }).to_string() });
        }
        "download_liked" => s.content.keep_downloaded(crate::lists::LIKED_MUSIC, on),
        "download_folder_per_list" => {
            put_flag(key, on);
            crate::downloads::set_per_list(on);
        }
        "download_lyrics" => {
            let m = crate::downloads::FileLyrics::from_key(text);
            put(key, m.key());
            crate::downloads::set_file_lyrics(m);
        }
        "download_format" => {
            let f = crate::downloads::FileFormat::from_key(text);
            put(key, f.key());
            crate::downloads::set_format(f);
        }
        "download_opus_only" => {
            put_flag(key, text == "1");
            crate::downloads::set_opus_only(text == "1");
        }
        "resume_on_open" | "hide_search_videos" | "ratings_skip_disliked" | "ratings_dislike_notices" | "ratings_unlike_notices" | "ratings_player_button" | "ratings_list_icons" | "ratings_dim_disliked" | "ratings_confirm_unlike" => put_flag(key, on),
        "ratings_unlike_hold_ms" => put(key, ((value.as_f64().unwrap_or(600.0) / 50.0).round() * 50.0).clamp(200.0, 3000.0).to_string()),
        "visualizer" => {
            put_flag(key, on);
            s.play.sync_spectrum();
            crate::look::changed();
        }
        "lock_screen" => put(key, if text == "full" { "full" } else { "simple" }),
        "keep_screen_on" => {
            put_flag(key, on);
            // How the player stands says whether the screen stays on.
            s.play.with(|_| ());
        }
        "skip_silence" => {
            put_flag(key, on);
            s.audio.set_skip_silence(on);
        }
        "pause_fade" => {
            put_flag(key, on);
            s.audio.set_pause_fade(on);
        }
        "high_quality" => {
            put_flag(key, on);
            s.backend.set_high_quality(on);
        }
        "normalize" => {
            let level = Normalize::from_key(text);
            put(key, level.key());
            s.audio.set_normalize(level);
        }
        "crossfeed" | "mono" | "balance" => {
            match key {
                "crossfeed" => put(key, Crossfeed::from_key(text).key()),
                "mono" => put_flag(key, on),
                _ => put(key, ((value.as_f64().unwrap_or(0.0) / 5.0).round() * 5.0).clamp(-100.0, 100.0).to_string()),
            }
            s.audio.set_stereo(stereo());
        }
        "podcasts" => {
            put_flag(key, on);
            crate::ytm::set_podcasts(on);
            s.content.podcasts_changed();
        }
        "language" => put(key, text),
        "content_language" | "content_country" => {
            put(key, text);
            s.backend.set_locale(locale());
            s.content.locale_changed();
        }
        "start_page" => put(key, text),
        "proxy" => {
            let picked = match text {
                "off" => Setting::Off,
                "custom" => Setting::Custom(String::new()),
                _ => Setting::System,
            };
            passing(|ps| {
                ps.proxy_error = None;
                ps.proxy_test = None;
                ps.proxy_mode = Some(picked.clone());
            });
            // System and Off take effect as picked; a custom address once it's saved.
            if !matches!(picked, Setting::Custom(_)) {
                save_proxy(s.backend, picked);
            }
        }
        "proxy_url" => passing(|ps| ps.proxy_url = Some(text.to_owned())),
        "proxy_url_save" => {
            let url = passing(|ps| ps.proxy_url.clone().unwrap_or_default());
            save_proxy(s.backend, Setting::Custom(url.trim().to_owned()));
        }
        "proxy_test" => test_proxy(s.backend),
        "cache" => s.content.ask_clear_cache(),
        "channel" => s.content.switch_channel(text),
        // The Cookie header pasted in its sheet (`cookie_paste_box`): signed in with it, or
        // told why not.
        "cookies" => {
            let cookie = crate::signin::normalize_cookie_header(text);
            if !cookie.is_empty() {
                s.backend.request(crate::backend::Req::SetCookie(cookie));
            }
        }
        "transfer" | "spotify" | "spotify_cookies" | "sync_auto" => {
            if let Some(page) = crate::transfer_view::settings_set(key, text, s.backend) {
                out["go"] = json!(page);
            }
        }
        "lastfm" if text == "disconnect" => {
            crate::lastfm::sign_out();
            s.play.reset_scrobbling();
        }
        // Last.fm's page asks to allow it, in the browser; its answer comes back here.
        "lastfm" => {
            if passing(|ps| std::mem::replace(&mut ps.lastfm_busy, true)) {
                return Ok(out);
            }
            let http = s.backend.http();
            s.backend.spawn(async move {
                let r = crate::lastfm::sign_in(&http).await;
                passing(|ps| ps.lastfm_busy = false);
                toast(&match r {
                    Ok(name) => tr!("settings-lastfm-connected", name = name.as_str()),
                    Err(e) => tr!("backend-error", operation = "Last.fm", error = format!("{e:#}")),
                });
                changed();
            });
        }
        "lb_token" => passing(|ps| ps.lb_token = text.to_owned()),
        "lb_server" => passing(|ps| ps.lb_server = Some(text.to_owned())),
        "listenbrainz" if text == "disconnect" => {
            crate::listenbrainz::sign_out();
            s.play.reset_scrobbling();
        }
        // Check the pasted token with the typed server (ListenBrainz when empty), then keep it.
        "listenbrainz" => {
            let Some((server, token)) = passing(|ps| {
                if ps.lb_busy || ps.lb_token.trim().is_empty() {
                    return None;
                }
                ps.lb_busy = true;
                Some((ps.lb_server.clone().unwrap_or_default().trim().to_owned(), ps.lb_token.trim().to_owned()))
            }) else {
                return Ok(out);
            };
            let http = s.backend.http();
            s.backend.spawn(async move {
                let r = crate::listenbrainz::connect(&http, &server, &token).await;
                passing(|ps| {
                    ps.lb_busy = false;
                    if r.is_ok() {
                        ps.lb_token.clear();
                    }
                });
                toast(&match r {
                    Ok(name) => tr!("settings-listenbrainz-connected", name = name.as_str()),
                    Err(e) => tr!("backend-error", operation = "ListenBrainz", error = format!("{e:#}")),
                });
                changed();
            });
        }
        "app_icon" if APP_ICONS.contains(&text) => {
            put(key, text);
            // The app switches the launcher's alias.
            out["appIcon"] = json!(text);
            out["appIcons"] = json!(APP_ICONS);
        }
        "version" => {
            out["copy"] = json!(crate::update::build_version());
            out["toast"] = json!(tr!("settings-version-copied"));
        }
        "account" => match text {
            "signOut" => {
                s.content.act(&json!({ "type": "SignOut" }).to_string(), s.play)?;
            }
            _ => {
                s.content.act(&json!({ "type": "SignIn" }).to_string(), s.play)?;
            }
        },
        "restart" => {
            s.play.save();
            out["restart"] = json!(true);
        }
        // Speed and effects (`settings_tempo`).
        "tempo" | "keep_pitch" => {
            put_flag(key, on);
            sync_tempo(s.audio);
        }
        "speed" => {
            passing(|ps| ps.speed = Some(value.as_f64().unwrap_or(1.0) as f32));
            sync_tempo(s.audio);
        }
        "transpose" => {
            passing(|ps| ps.transpose = value.as_f64().unwrap_or(0.0).round() as i32);
            sync_tempo(s.audio);
        }
        "reverb" => {
            passing(|ps| ps.reverb = value.as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u8);
            sync_tempo(s.audio);
        }
        "reverb_room" => {
            put(key, crate::audio::reverb::RoomSize::from_key(text).key());
            sync_tempo(s.audio);
        }
        // Settings › Equalizer.
        "eq" | "eq_no_clip" => {
            put_flag(key, on);
            set_eq(s.audio);
        }
        "eq_preset" | "eq_band" => {
            use crate::audio::eq::{MAX_DB, PRESETS};
            let mut gains = eq_gains();
            if key == "eq_preset" {
                let Some((_, g)) = PRESETS.iter().find(|(n, _)| *n == text) else { return Ok(out) };
                gains = *g;
            } else {
                // `[band, dB]`, in half decibels.
                let i = value[0].as_u64().unwrap_or(0) as usize;
                let db = value[1].as_f64().unwrap_or(0.0) as f32;
                if let Some(g) = gains.get_mut(i) {
                    *g = ((db * 2.0).round() / 2.0).clamp(-MAX_DB, MAX_DB);
                }
            }
            put("eq_gains", gains.map(|g| g.to_string()).join(","));
            set_eq(s.audio);
        }
        // Settings › Lyrics, kept as `lyric_prefs` keeps them.
        "show_roman" | "show_trans" | "quick_lyric_scroll" => {
            put_flag(key, on);
            crate::look::changed();
            s.play.request_lyric_extras();
        }
        "lyric_lang" => change_lyrics(s.play, |p| p.target = text.to_owned()),
        "lyric_look" => change_lyrics(s.play, |p| p.look = (!text.is_empty()).then(|| text.to_owned())),
        "lyric_weight" => change_lyrics(s.play, |p| p.weight = crate::preset::Weight::ALL.into_iter().find(|w| w.key() == text)),
        "lyric_font" => {
            crate::theme::set_lyric_font_choice(text);
            put("lyric_font", text);
            // The lyrics are laid out again in it.
            crate::look::changed();
        }
        "lyric_scale" | "lyric_deco_scale" => {
            use crate::ui::lyric_prefs::{DECO_SCALE, TEXT_SCALE};
            let up = text == "more";
            change_lyrics(s.play, |p| match key {
                "lyric_scale" => p.text_scale = step(p.text_scale, TEXT_SCALE, up),
                _ => p.deco_scale = step(p.deco_scale, DECO_SCALE, up),
            });
        }
        "lyric_offset" | "lyric_trim_word" | "lyric_trim_line" => {
            let by = if text == "more" { 0.1 } else { -0.1 };
            change_lyrics(s.play, |p| {
                let v = match key {
                    "lyric_offset" => &mut p.global_offset,
                    "lyric_trim_word" => &mut p.word_trim,
                    _ => &mut p.line_trim,
                };
                *v = ((*v + by) * 10.0).round() / 10.0;
            });
        }
        source if source.starts_with("source:") => {
            let i: usize = source["source:".len()..].parse()?;
            let mut netease_on = false;
            change_lyrics(s.play, |p| {
                let n = p.order.len();
                match text {
                    "up" if i > 0 && i < n => p.order.swap(i, i - 1),
                    "down" if i + 1 < n => p.order.swap(i, i + 1),
                    "toggle" if i < n => {
                        p.order[i].1 = !p.order[i].1;
                        netease_on = p.order[i].0.is_netease() && p.order[i].1;
                    }
                    _ => {}
                }
            });
            // NetEase switched on: the song playing is asked for its lyrics again.
            if netease_on {
                s.play.refetch_lyrics();
            }
        }
        // Settings › Themes and Appearance, kept with the look (`look.rs`).
        "mode" => choose_look(json!({ "mode": text }))?,
        "accent" => {
            let accent = match text {
                // Custom starts from the colour showing now.
                "custom" => {
                    let t = crate::look::tokens(&crate::look::choices(), s.play.cover_accent());
                    t["dark"]["accent"].as_str().unwrap_or("#ff3048").to_owned()
                }
                other => other.to_owned(),
            };
            choose_look(json!({ "accent": accent }))?;
        }
        "accent_color" | "flat_color" if crate::preset::hex(text).is_some() => {
            choose_look(json!({ if key == "accent_color" { "accent" } else { "flatColor" }: text }))?;
        }
        "theme" => {
            choose_look(json!({ "theme": text }))?;
            // The blur is baked into the art as it arrives: the song playing needs it again.
            s.play.refresh_art();
        }
        "font" => choose_look(json!({ "font": text }))?,
        "accent_controls" => choose_look(json!({ "accentControls": on }))?,
        "seek_knob" => choose_look(json!({ "seekKnob": on }))?,
        "anim_bg" => choose_look(json!({ "animBg": on }))?,
        "flat_bg" => choose_look(json!({ "flatBg": on }))?,
        "reactive_bg" => choose_look(json!({ "reactiveBg": on }))?,
        "dim_bright" => choose_look(json!({ "dimBright": on }))?,
        "bg_speed" | "bg_brightness" => {
            use crate::scene::{BG_BRIGHTNESS, BG_SPEED};
            let c = crate::look::choices();
            let up = text == "more";
            let (field, v) = match key {
                "bg_speed" => ("bgSpeed", step(c.bg_speed.unwrap_or(1.0), BG_SPEED, up)),
                _ => ("bgBrightness", step(c.bg_brightness.unwrap_or(1.0), BG_BRIGHTNESS, up)),
            };
            choose_look(json!({ field: v }))?;
        }
        // Animation speed (`anim_speed_stepper`): its steps, and Off past the fastest.
        "anim_speed" => {
            use crate::theme::{ANIM_OFF, ANIM_SPEED_RANGE};
            let (min, max, step) = ANIM_SPEED_RANGE;
            let v = crate::look::choices().anim_speed.unwrap_or(1.0);
            let snap = |x: f32| (x * 100.0).round() / 100.0;
            let v = match text {
                "more" if v >= max - 0.001 => ANIM_OFF,
                "more" => snap(v + step).min(max),
                _ if v >= ANIM_OFF => max,
                _ => snap(v - step).max(min),
            };
            choose_look(json!({ "animSpeed": v }))?;
        }
        "shuffle_unplayed_albums" | "youtube_links" => put_flag(key, on),
        "crossfade_style" => {
            let style = crate::audio::CrossfadeStyle::from_key(text);
            put(key, style.key());
            s.audio.set_crossfade_style(style);
        }
        // Settings › Downloads › Delete songs that leave kept playlists: the downloads are
        // told again which songs the kept playlists list (`relist_kept`).
        "kept_cleanup" => {
            put_flag(key, on);
            crate::downloads::set_cleanup(on);
            s.content.relist_kept();
        }
        // Settings › Advanced › Settings file: the app saves the text where the person
        // picks (`saveText`), or picks a file and hands it back (`pickFile`).
        "settings_file" if text == "export" => {
            let file = crate::settings_file::export(|k| file_value(k, s));
            out["saveText"] = json!({ "name": "Onii-Sound settings.json", "mime": "application/json", "text": file, "back": { "type": "Saved", "what": "settings" } });
        }
        "settings_file" => out["pickFile"] = json!({ "mime": ["application/json", "text/plain", "application/octet-stream"], "key": "settings_file_import" }),
        // The file picked, copied where the core can read it: nothing changes unless it's
        // all good, and then the app starts again with it, as the desktop does.
        "settings_file_import" => {
            let path = url::Url::parse(text).ok().filter(|u| u.scheme() == "file").and_then(|u| u.to_file_path().ok()).unwrap_or_else(|| PathBuf::from(text));
            let read = crate::settings_file::read(&path);
            // The picker's copy, in the app's cache.
            let _ = std::fs::remove_file(&path);
            match read {
                Err(bad) => out["toast"] = json!(bad.say()),
                Ok(settings) => {
                    import_file(&settings, s)?;
                    out["toast"] = json!(tr!("status-settings-imported"));
                    out["restart"] = json!(true);
                }
            }
        }
        other => anyhow::bail!("unknown setting {other}"),
    }
    Ok(out)
}

/// A preference as a settings file has it (`settings_file::KEYS`), under the desktop's key
/// and as the desktop writes it, from where the phone keeps it: the player's own, the look,
/// or here. Never changed, it's the default the phone goes by. The desktop's alone (the
/// window's, the mini player's) are as an imported file left them, so they go back out.
fn file_value(key: &str, s: &Sources) -> Option<String> {
    let b = |on: bool| Some(if on { "1" } else { "0" }.to_owned());
    let p = player_settings(s);
    let c = crate::look::choices();
    let st = stereo();
    match key {
        "autoplay" => b(p.autoplay),
        "smart_shuffle" => b(p.smart_shuffle),
        "pick_up_queue" => b(p.pick_up_queue),
        "gapless" => b(p.gapless),
        "crossfade" => b(p.crossfade),
        "crossfade_secs" => Some(p.crossfade_secs.to_string()),
        "crossfade_skips" => b(p.crossfade_skips),
        "play_songs" => b(p.play_songs),
        "show_video" => b(p.show_video),
        "hide_explicit" => b(p.hide_explicit),
        "backup_stream" => b(p.backup_stream),
        "appearance" => Some(if c.mode.is_empty() { "system".to_owned() } else { c.mode }),
        "custom_accent" => Some(c.accent),
        "theme" => Some(crate::preset::get(&c.theme).id.clone()),
        "font" => Some(c.font),
        "accent_controls" => b(c.accent_controls),
        "seek_knob_always" => b(c.seek_knob),
        "anim_bg" => b(c.anim_bg.unwrap_or(true)),
        "reactive_bg" => b(c.reactive_bg.unwrap_or(true)),
        "dim_bright" => b(c.dim_bright.unwrap_or(true)),
        "flat_bg" => b(c.flat_bg),
        "flat_color" => crate::preset::hex(&c.flat_color).is_some().then_some(c.flat_color),
        "bg_speed" => Some(format!("{:.2}", c.bg_speed.unwrap_or(1.0))),
        "bg_brightness" => Some(format!("{:.2}", c.bg_brightness.unwrap_or(1.0))),
        "anim_speed" => Some(match c.anim_speed.unwrap_or(1.0) {
            v if v >= crate::theme::ANIM_OFF => "off".to_owned(),
            v => format!("{v:.2}"),
        }),
        "normalize" => Some(normalize().key().to_owned()),
        "crossfade_style" => Some(crossfade_style().key().to_owned()),
        "crossfeed" => Some(st.crossfeed.key().to_owned()),
        "mono" => b(st.mono),
        "balance" => Some(st.balance.to_string()),
        "reverb_room" => Some(reverb_room().key().to_owned()),
        "eq_gains" => Some(eq_gains().map(|g| g.to_string()).join(",")),
        "video_quality" => Some(crate::play::video_quality().to_string()),
        "video_fill" => b(crate::play::video_fill()),
        "ambient_light" => b(crate::play::ambient_light()),
        "animated_covers" => b(crate::play::animated_covers()),
        "ratings_unlike_hold_ms" => Some(get(key).and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(600.0, |v| v.round().clamp(200.0, 3000.0)).to_string()),
        "download_liked" => b(s.content.download_liked()),
        "kept_cleanup" => b(crate::downloads::cleanup()),
        "download_folder_per_list" => b(crate::downloads::per_list()),
        "download_lyrics" => Some(crate::downloads::file_lyrics().key().to_owned()),
        "download_format" => Some(crate::downloads::format().key().to_owned()),
        "download_opus_only" => b(crate::downloads::opus_only()),
        "language" => Some(language().unwrap_or_default()),
        "start_page" => Some(get(key).filter(|k| START_PAGES.iter().any(|(page, ..)| *page == k.as_str())).unwrap_or_else(|| "home".to_owned())),
        "shuffle_unplayed_albums" | "skip_silence" | "resume_on_open" | "keep_screen_on" | "sponsorblock" | "eq" | "tempo" | "hide_search_videos" | "podcasts"
        | "comments" | "restricted_mode" | "youtube_links" | "ratings_skip_disliked" | "visualizer" | "quick_lyric_scroll" => b(flag(key, false)),
        "pause_fade" | "high_quality" | "eq_no_clip" | "keep_pitch" | "ratings_player_button" | "ratings_list_icons" | "ratings_dim_disliked"
        | "ratings_dislike_notices" | "ratings_unlike_notices" | "ratings_confirm_unlike" | "show_roman" | "show_trans" => b(flag(key, true)),
        // The lyrics' own, as `lyric_prefs` writes them.
        "lyric_providers" | "lyric_lang" | "lyric_offset" | "lyric_trim_word" | "lyric_trim_line" | "lyric_scale" | "lyric_weight" | "lyric_deco_scale" | "lyric_look" => {
            let mut written = Written::default();
            s.play.lyric_prefs(|p| p.save(&mut written));
            written.0.remove(key)
        }
        _ => get(key),
    }
}

/// What shared code writes as the desktop's settings, caught (`file_value`).
#[derive(Default)]
struct Written(BTreeMap<String, String>);

impl eframe::Storage for Written {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

/// A settings file's preferences, checked already (`settings_file::read`), kept where the
/// phone keeps each: the player's own with it, the look with the look, the rest here under
/// the desktop's keys, read as the app starts again.
fn import_file(settings: &BTreeMap<String, String>, s: &mut Sources) -> anyhow::Result<()> {
    use serde_json::Map;
    let (mut player, mut look) = (Map::new(), Map::new());
    let number = |v: &str, (lo, hi, _): (f32, f32, f32)| v.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(lo, hi));
    for (k, v) in settings {
        let on = v == "1";
        let to = |map: &mut Map<String, Value>, name: &str, value: Value| {
            map.insert(name.to_owned(), value);
        };
        match k.as_str() {
            "autoplay" => to(&mut player, "autoplay", json!(on)),
            "smart_shuffle" => to(&mut player, "smartShuffle", json!(on)),
            "pick_up_queue" => to(&mut player, "pickUpQueue", json!(on)),
            "gapless" => to(&mut player, "gapless", json!(on)),
            "crossfade" => to(&mut player, "crossfade", json!(on)),
            "crossfade_secs" => to(&mut player, "crossfadeSecs", json!(v.parse::<f64>().unwrap_or(5.0).round().max(1.0) as u64)),
            "crossfade_skips" => to(&mut player, "crossfadeSkips", json!(on)),
            "play_songs" => to(&mut player, "playSongs", json!(on)),
            "show_video" => to(&mut player, "showVideo", json!(on)),
            "hide_explicit" => to(&mut player, "hideExplicit", json!(on)),
            "backup_stream" => to(&mut player, "backupStream", json!(on)),
            "appearance" => to(&mut look, "mode", json!(v)),
            "custom_accent" => to(&mut look, "accent", json!(v)),
            "theme" => to(&mut look, "theme", json!(v)),
            "font" => to(&mut look, "font", json!(v)),
            "accent_controls" => to(&mut look, "accentControls", json!(on)),
            "seek_knob_always" => to(&mut look, "seekKnob", json!(on)),
            "anim_bg" => to(&mut look, "animBg", json!(on)),
            "reactive_bg" => to(&mut look, "reactiveBg", json!(on)),
            "dim_bright" => to(&mut look, "dimBright", json!(on)),
            "flat_bg" => to(&mut look, "flatBg", json!(on)),
            "flat_color" => to(&mut look, "flatColor", json!(v)),
            "bg_speed" => to(&mut look, "bgSpeed", json!(number(v, crate::scene::BG_SPEED))),
            "bg_brightness" => to(&mut look, "bgBrightness", json!(number(v, crate::scene::BG_BRIGHTNESS))),
            "anim_speed" => to(&mut look, "animSpeed", json!(if v == "off" { Some(crate::theme::ANIM_OFF) } else { number(v, crate::theme::ANIM_SPEED_RANGE) })),
            _ => put(k, v.as_str()),
        }
    }
    if !player.is_empty() {
        player.insert("type".to_owned(), json!("Settings"));
        s.play.command(&Value::Object(player).to_string())?;
        s.play.save();
    }
    if !look.is_empty() {
        crate::look::choose(&Value::Object(look).to_string())?;
    }
    Ok(())
}

/// A toast, from what runs on its own.
fn toast(text: &str) {
    emit(Event::Player { json: json!({ "type": "Toast", "text": text }).to_string() });
}

fn save_proxy(backend: &Backend, s: Setting) {
    let result = proxy::save(backend.data_dir(), &s);
    passing(|ps| match result {
        Ok(()) => {
            ps.proxy_saved = Some(s);
            ps.proxy_error = None;
        }
        Err(e) => ps.proxy_error = Some(format!("{e:#}")),
    });
}

/// Test connection (`network`): through the proxy shown, the custom one as typed.
fn test_proxy(backend: &Backend) {
    let s = passing(|ps| {
        ps.proxy_test = Some(None);
        match ps.proxy_mode.clone().unwrap_or_else(|| proxy::active().clone()) {
            Setting::Custom(_) => Setting::Custom(ps.proxy_url.clone().unwrap_or_default().trim().to_owned()),
            other => other,
        }
    });
    backend.spawn(async move {
        let msg = match proxy::test(&s).await {
            Ok(t) => tr!("settings-test-working", ms = t.as_millis() as u64),
            Err(e) => tr!("settings-test-failed", error = format!("{e:#}")),
        };
        passing(|ps| ps.proxy_test = Some(Some(msg)));
        changed();
    });
}
