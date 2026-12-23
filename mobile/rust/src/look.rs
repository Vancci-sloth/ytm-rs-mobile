//! The desktop's look, for the app to draw with: a theme preset and the listener's
//! choices (accent, font, animation speed) resolved by the desktop's own `theme.rs` into
//! the colours, corners, faces and timings its widgets use, for dark and light pages both
//! (Now playing draws dark whatever the pages are). See docs/mobile/ui-spec.md §7.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::Color32;
use serde_json::{Value, json};

use crate::{preset, theme};

/// What the look depends on besides the theme's own file: Settings › Appearance, kept in
/// `look.json` as the desktop keeps it in app.ron.
#[derive(serde::Deserialize, serde::Serialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Choices {
    /// Mode: "system" (or ""), "light" or "dark". The app knows the system's.
    pub mode: String,
    /// The theme's id (an unknown one is the app's own).
    pub theme: String,
    /// Settings › Appearance › Accent colour, as the desktop keeps it: "" (the theme's),
    /// "system" (the phone's), or "#rrggbb". "file" reads as the theme's: there's no
    /// theme.conf on a phone.
    pub accent: String,
    /// Settings › Appearance › Font: a bundled face's name, or "" for the theme's.
    pub font: String,
    /// Settings › Appearance › Animation speed (1-4, or 1000 for Off).
    pub anim_speed: Option<f32>,
    /// Settings › Appearance's background: Animated background, Reacts to music and Dim
    /// bright covers (all on unless turned off), Flat background and its colour
    /// ("#rrggbb", or "" for the theme's), Background speed and brightness (multiples of
    /// the theme's, in `scene::BG_SPEED` and `BG_BRIGHTNESS`).
    pub anim_bg: Option<bool>,
    pub reactive_bg: Option<bool>,
    pub dim_bright: Option<bool>,
    pub flat_bg: bool,
    pub flat_color: String,
    pub bg_speed: Option<f32>,
    pub bg_brightness: Option<f32>,
    /// Settings › Themes › Accent-colored controls: the play button in the accent.
    pub accent_controls: bool,
    /// Settings › Appearance › Always show the seek knob.
    pub seek_knob: bool,
}

/// The desktop's colours are global, so one look is worked out at a time.
static LOOK: Mutex<()> = Mutex::new(());

/// The listener's choices, once read.
static CHOSEN: Mutex<Option<Choices>> = Mutex::new(None);

/// Counts changes to the look, for what draws it to know when to draw again.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// The look changed (a choice, the phone's accent).
pub(crate) fn changed() {
    REVISION.fetch_add(1, Ordering::Relaxed);
}

/// The look changed with a choice the app didn't make itself (Settings): it reads the
/// look again.
pub(crate) fn tell_app() {
    crate::api::emit(crate::api::Event::Player { json: json!({ "type": "Look" }).to_string() });
}

pub(crate) fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

fn file() -> std::path::PathBuf {
    crate::data_dir().join("look.json")
}

/// The listener's choices (the theme's own look until they make any).
pub(crate) fn choices() -> Choices {
    CHOSEN
        .lock()
        .unwrap()
        .get_or_insert_with(|| std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
        .clone()
}

/// Change some of the choices (`{"theme": "classic"}`), and keep them.
pub(crate) fn choose(changes: &str) -> anyhow::Result<()> {
    let Value::Object(changes) = serde_json::from_str(changes)? else { anyhow::bail!("not an object") };
    let mut v = serde_json::to_value(choices())?;
    if let Value::Object(fields) = &mut v {
        fields.extend(changes);
    }
    let chosen: Choices = serde_json::from_value(v)?;
    std::fs::write(file(), serde_json::to_string(&chosen)?)?;
    *CHOSEN.lock().unwrap() = Some(chosen);
    changed();
    Ok(())
}

/// The look for these choices and the playing song's cover colour (`cover`: its accent,
/// as `art.rs` samples it; `theme::RED` before there's one).
pub(crate) fn tokens(choices: &Choices, cover: Color32) -> Value {
    let _one = LOOK.lock().unwrap();
    let p = install(choices);
    let was = theme::light();
    let modes = [false, true].map(|light| {
        theme::set_light(light);
        mode(p, choices, cover)
    });
    theme::set_light(was);
    let a = &p.app;
    let face = |name: &str| {
        let (key, files, line) = theme::bundled_face(name);
        json!({ "key": key, "faces": files, "lineHeight": line })
    };
    json!({
        "id": p.id,
        "mode": choices.mode,
        "choices": choices,
        "dark": modes[0],
        "light": modes[1],
        "glass": theme::glass_strength(),
        "radius": {
            "widget": p.chrome.radius.clamp(2.0, 28.0),
            "card": theme::card_radius(),
            "thumb": theme::thumb_radius(),
            "panel": theme::panel_radius(),
            "menu": theme::menu_radius(),
            "menuInset": theme::MENU_INSET,
            "menuItem": theme::menu_item_radius(),
            "menuRow": theme::menu_row_radius(),
            "input": a.input.map(|i| i.radius.clamp(0.0, 28.0)),
        },
        "hover": theme::hover_k(),
        "font": {
            "ui": face(&a.font),
            "lyrics": face(&p.lyrics.font),
            "allBold": a.all_bold,
            "icons": "OniiIcons",
        },
        "motion": {
            // A transition written as 1 s runs `speed × fade` (`theme::motion`); one timed
            // by the theme runs `speed`; one timed by hand, 1 / animSpeed (`theme::secs`).
            "speed": theme::speed(),
            "fade": theme::fade_factor(),
            "animSpeed": theme::anim_speed(),
            "off": theme::anim_off(),
        },
        "preset": p,
    })
}

/// The desktop's globals as `choices` have them. Under `LOOK`.
fn install(choices: &Choices) -> &'static preset::Preset {
    preset::set_active(&choices.theme);
    let p = preset::active();
    theme::set_chrome(p);
    theme::set_font_choice(&choices.font);
    theme::set_anim_factor(choices.anim_speed.unwrap_or(1.0));
    p
}

/// `f` with the desktop's globals as the listener's choices have them, for light pages
/// or dark: what draws with the desktop's code (`stage.rs`) runs in here.
pub(crate) fn drawing<R>(light: bool, f: impl FnOnce(&Choices, &'static preset::Preset) -> R) -> R {
    let choices = choices();
    let _one = LOOK.lock().unwrap();
    let p = install(&choices);
    let was = theme::light();
    theme::set_light(light);
    let r = f(&choices, p);
    theme::set_light(was);
    r
}

/// The accent pages show, light or dark as `theme::set_light` has it: the desktop's
/// `base_accent` and `accent_color` (ui/mod.rs), with the cover's `cover`.
pub(crate) fn accent(p: &preset::Preset, accent: &str, cover: Color32) -> Color32 {
    let base = match accent {
        "system" => theme::system_accent().unwrap_or_else(|| p.accent(cover)),
        c => preset::hex(c).unwrap_or_else(|| p.accent(cover)),
    };
    if theme::light() { theme::deepen(base, theme::bg(), 3.0) } else { base }
}

/// What the background is drawn from (`crate::scene`), within [`drawing`].
pub(crate) fn scene(choices: &Choices, p: &'static preset::Preset, s: &crate::play::SceneState) -> crate::scene::Scene {
    let factor = |v: Option<f32>, range| crate::scene::load_factor(v.map(|v| v.to_string()), range);
    crate::scene::Scene {
        look: p,
        flat_bg: choices.flat_bg,
        flat_color: preset::hex(&choices.flat_color),
        bg_brightness: factor(choices.bg_brightness, crate::scene::BG_BRIGHTNESS),
        bg_speed: factor(choices.bg_speed, crate::scene::BG_SPEED),
        anim_bg: choices.anim_bg.unwrap_or(true),
        reactive_bg: choices.reactive_bg.unwrap_or(true),
        dim_bright: choices.dim_bright.unwrap_or(true),
        art_brightness: s.art.brightness,
        art_changed: s.changed,
        accent: accent(p, &choices.accent, s.art.accent),
        playing: s.playing,
        level: s.level,
    }
}

/// The pages' background where it's one colour and nothing else (`scene::page`): the app
/// paints it itself, without a surface to draw it on. Light or dark as `theme::set_light`
/// has it.
fn plain(p: &preset::Preset, choices: &Choices) -> Option<Color32> {
    if choices.flat_bg {
        return Some(preset::hex(&choices.flat_color).unwrap_or_else(|| p.solid()));
    }
    let washed = p.app.page_wash.is_some() && !theme::light();
    (crate::scene::page_mode(p) == preset::BgMode::Solid && !washed).then(|| if theme::file_background().is_some() { theme::bg() } else { p.solid() })
}

/// The colours for light or dark pages, as `theme::set_light` has it.
fn mode(p: &preset::Preset, choices: &Choices, cover: Color32) -> Value {
    let light = theme::light();
    let accent = accent(p, &choices.accent, cover);
    json!({
        "bg": hex(theme::bg()),
        "page": hex(p.solid()),
        "plain": plain(p, choices).map(hex),
        "text": hex(theme::text()),
        "textDim": hex(theme::text_dim()),
        "textFaint": hex(theme::text_faint()),
        "onText": hex(theme::on_text()),
        "surface": hex(theme::surface_fill()),
        "menu": hex(theme::menu_fill()),
        "menuSolid": hex(theme::menu_fill_solid()),
        "accent": hex(accent),
        "onAccent": hex(theme::on_fill(accent)),
        // What glass, shade and panel tint with: white on dark pages, black on light.
        "ink": if light { "#000000" } else { "#ffffff" },
        "selection": hex(theme::with_alpha(theme::RED, if light { 0.3 } else { 0.5 })),
        "popupShadow": if light { 0.16 } else { 0.5 },
    })
}

/// `#rrggbb`, or `#rrggbbaa` when it's see-through (unmultiplied, as CSS and React Native
/// take it).
pub(crate) fn hex(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
}

/// The themes, for a theme picker: the app's own and Classic first, then by name.
pub(crate) fn list() -> Value {
    preset::all()
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "creators": p.creators,
                "blurb": p.blurb,
                "source": p.source,
                "hasCover": preset::cover(&p.id).is_some(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_look_is_the_desktops() {
        let t = tokens(&Choices::default(), theme::RED);
        assert_eq!(t["id"], preset::DEFAULT_ID);
        assert_eq!(t["dark"]["bg"], "#0c0a0e");
        assert_eq!(t["light"]["bg"], "#f6f4f8");
        assert_eq!(t["light"]["menu"], "#ffffff");
        assert_eq!(t["font"]["ui"]["faces"][2], "Inter-ExtraBold");
        // A pale accent deepens on light pages only.
        let pale = Choices { accent: "#ffe0e8".into(), ..Default::default() };
        let t = tokens(&pale, theme::RED);
        assert_eq!(t["dark"]["accent"], "#ffe0e8");
        assert_ne!(t["light"]["accent"], "#ffe0e8");
        assert!(t["preset"]["app"].is_object());
        // Pages of one colour say which; ones with the cover's art don't.
        assert!(t["dark"]["plain"].is_null());
        let flat = Choices { flat_bg: true, flat_color: "#102030".into(), ..Default::default() };
        assert_eq!(tokens(&flat, theme::RED)["dark"]["plain"], "#102030");
        assert!(!theme::light());
    }
}
