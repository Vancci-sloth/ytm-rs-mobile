//! The desktop's look, for the app to draw with: a theme preset and the listener's
//! choices (accent, font, animation speed) resolved by the desktop's own `theme.rs` into
//! the colours, corners, faces and timings its widgets use, for dark and light pages both
//! (Now playing draws dark whatever the pages are). See docs/mobile/ui-spec.md §7.

use std::sync::Mutex;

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
}

/// The desktop's colours are global, so one look is worked out at a time.
static LOOK: Mutex<()> = Mutex::new(());

/// The listener's choices, once read.
static CHOSEN: Mutex<Option<Choices>> = Mutex::new(None);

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
    Ok(())
}

/// The look for these choices and the playing song's cover colour (`cover`: its accent,
/// as `art.rs` samples it; `theme::RED` before there's one).
pub(crate) fn tokens(choices: &Choices, cover: Color32) -> Value {
    let _one = LOOK.lock().unwrap();
    preset::set_active(&choices.theme);
    let p = preset::active();
    theme::set_chrome(p);
    theme::set_font_choice(&choices.font);
    theme::set_anim_factor(choices.anim_speed.unwrap_or(1.0));
    let was = theme::light();
    let modes = [false, true].map(|light| {
        theme::set_light(light);
        mode(p, &choices.accent, cover)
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
            "icons": "lucide",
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

/// The colours for light or dark pages, as `theme::set_light` has it.
fn mode(p: &preset::Preset, accent: &str, cover: Color32) -> Value {
    // As the desktop's `base_accent` and `accent_color` (ui/mod.rs).
    let base = match accent {
        "system" => theme::system_accent().unwrap_or_else(|| p.accent(cover)),
        c => preset::hex(c).unwrap_or_else(|| p.accent(cover)),
    };
    let light = theme::light();
    let accent = if light { theme::deepen(base, theme::bg(), 3.0) } else { base };
    json!({
        "bg": hex(theme::bg()),
        "page": hex(p.solid()),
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
        assert!(!theme::light());
    }
}
