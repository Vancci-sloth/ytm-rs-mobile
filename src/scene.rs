//! The background behind the pages and Now playing: the theme's colour, the cover's
//! colours through the Kawarp shader (`shader.rs`) or a still copy of them, and the
//! theme's gradients and lights over them. The desktop window and the phone both draw it
//! from here, with what Settings › Appearance and the playing song make of it this frame
//! in a [`Scene`].

use std::f32::consts::TAU;

use egui::{Color32, Painter, Rect, vec2};

use crate::preset::{BgMode, Preset};
use crate::shader::{Background, Params};
use crate::theme;

/// What the background is drawn from this frame.
#[derive(Clone, Copy)]
pub struct Scene {
    pub look: &'static Preset,
    /// Settings › Appearance › Flat background, and its colour (else the theme's).
    pub flat_bg: bool,
    pub flat_color: Option<Color32>,
    /// Settings › Appearance › Background brightness and speed, as multiples of the theme's.
    pub bg_brightness: f32,
    pub bg_speed: f32,
    /// Settings › Appearance › Animated background, Reacts to music and Dim bright covers.
    pub anim_bg: bool,
    pub reactive_bg: bool,
    pub dim_bright: bool,
    /// How bright the cover is (`art::Art::brightness`), and when it last changed (on
    /// the clock `now` is on), for the crossfade to it.
    pub art_brightness: f32,
    pub art_changed: f64,
    /// The accent, as pages in this mode show it.
    pub accent: Color32,
    pub playing: bool,
    /// The music's loudness now (`audio::Status::level`).
    pub level: f32,
}

/// Range and step of Settings › Appearance › Background speed and brightness, as
/// multiples of the theme's own (1: the theme's).
pub const BG_SPEED: (f32, f32, f32) = (0.25, 3.0, 0.25);
pub const BG_BRIGHTNESS: (f32, f32, f32) = (0.5, 2.0, 0.1);

/// A saved factor: the theme's own (1) unless one in range was saved, on its steps so
/// stepping can come back to exactly 100%.
pub fn load_factor(saved: Option<String>, (min, max, step): (f32, f32, f32)) -> f32 {
    let v = saved.and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0);
    (((v / step).round() * step * 100.0).round() / 100.0).clamp(min, max)
}

/// The animated background's clocks.
#[derive(Clone, Copy, Default)]
pub struct Clock {
    /// Advances only while music plays, so pausing freezes the motion instead of jumping
    /// when resumed.
    pub bg_time: f64,
    /// A theme's turning or pulsing cover, at Background speed.
    pub layer_time: f64,
    pub last_frame: f64,
}

impl Clock {
    /// Moves the clocks on by a frame, to `now`.
    pub fn tick(&mut self, s: &Scene, now: f64) {
        let elapsed = (now - self.last_frame).max(0.0);
        let dt = elapsed.min(0.1);
        self.last_frame = now;
        // A theme's turning or pulsing cover keeps the wall clock's pace (paused too), times Background speed.
        self.layer_time += elapsed * s.bg_speed as f64;
        let b = &s.look.background;
        if s.anim_bg && animated(s.look) && s.playing {
            // `audioSpeedMultiplier`: louder music moves it faster.
            let boost = if s.reactive_bg { 1.0 + s.level.min(1.0) * b.audio_speed } else { 1.0 };
            self.bg_time += dt * (b.speed * s.bg_speed) as f64 * boost as f64;
        }
    }
}

/// The theme's background moves of itself while music plays.
pub fn animated(look: &Preset) -> bool {
    let b = &look.background;
    matches!(b.mode, BgMode::Kawarp | BgMode::CoverFullbleed) && b.speed > 0.0
}

/// The pages' background moves of itself while music plays. The pages' own: a theme may
/// give them a still one under a Now playing that moves.
#[cfg_attr(not(ytm_mobile), allow(dead_code))]
pub fn page_moves(s: &Scene) -> bool {
    !s.flat_bg && s.anim_bg && s.look.background.speed > 0.0 && matches!(page_mode(s.look), BgMode::Kawarp | BgMode::CoverFullbleed)
}

/// Now playing's background moves of itself while music plays. Behind a cover that fills
/// the screen there's only a flat colour.
#[cfg_attr(not(ytm_mobile), allow(dead_code))]
pub fn np_moves(s: &Scene) -> bool {
    !s.flat_bg && s.anim_bg && s.look.background.speed > 0.0 && s.look.background.mode == BgMode::Kawarp
}

/// The background's flat colour, under its art and gradients.
pub fn base_color(s: &Scene) -> Color32 {
    // The listener's colour, else a theme file's background, else the theme's own.
    if s.flat_bg {
        s.flat_color.unwrap_or_else(|| s.look.solid())
    } else if theme::file_background().is_some() {
        theme::bg()
    } else {
        s.look.solid()
    }
}

/// The background mode browse pages use: the theme's own choice, else whatever now
/// playing uses.
pub fn page_mode(look: &Preset) -> BgMode {
    use crate::preset::PageBg;
    // A theme file's background is the page. A flat colour returns before this.
    if theme::file_background().is_some() {
        return BgMode::Solid;
    }
    match look.app.page_bg {
        PageBg::Same => look.background.mode,
        PageBg::Static => BgMode::CoverStatic,
        PageBg::Accent => BgMode::AccentGradient,
        PageBg::Solid => BgMode::Solid,
    }
}

/// How far the crossfade to the cover's new colours has come.
fn blend(s: &Scene, now: f64) -> f32 {
    let b = &s.look.background;
    theme::ease_in_out(((now - s.art_changed - b.crossfade_delay as f64) / b.crossfade_secs.max(0.05) as f64) as f32)
}

/// The pages' background over `screen`. True while it's crossfading to new art: it's
/// drawn again in about 33 ms, as it is while paused too.
pub fn page(painter: &Painter, screen: Rect, now: f64, s: &Scene, clock: &Clock, bg: Option<&Background>) -> bool {
    let look = s.look;
    let b = &look.background;
    // One colour, even where Windows' material would otherwise show through.
    if s.flat_bg {
        painter.rect_filled(screen, 0.0, base_color(s));
        return false;
    }
    let mode = page_mode(look);
    // Light pages are the art at full strength under a white wash, a pale tint of the cover.
    let light = theme::light();
    let dim = if light { 1.0 } else { (look.app.page_dim.unwrap_or(b.page_dim) * s.bg_brightness).clamp(0.02, 1.0) };
    // Darker still where bright art would show through too bright for white text (the
    // shade drawn over it below takes about a third off).
    let dim = if light || !s.dim_bright { dim } else { dim * crate::art::readable_dim(s.art_brightness * dim * (1.0 - 0.335)) };
    painter.rect_filled(screen, 0.0, base_color(s));
    let art = matches!(mode, BgMode::Kawarp | BgMode::CoverStatic | BgMode::CoverFullbleed);
    let mut fading = false;
    if let Some(bg) = bg.filter(|_| art) {
        let blend = blend(s, now);
        // The crossfade to new art finishes even while paused.
        fading = blend < 1.0;
        let level = if s.reactive_bg && s.playing { (s.level - b.beat_threshold).max(0.0) * b.reactive } else { 0.0 };
        let still = mode == BgMode::CoverStatic;
        bg.paint(
            painter,
            screen,
            Params {
                time: clock.bg_time as f32,
                blend,
                intensity: if still { 0.0 } else { b.intensity * 0.9 },
                saturation: look.app.page_saturation.unwrap_or(b.saturation * 0.9),
                dim,
                scale: look.app.page_scale.unwrap_or((b.scale - 0.08).max(1.0)) + if still { 0.0 } else { level.min(0.5) * 0.08 },
                contrast: look.app.page_contrast,
                dither: b.dither,
                rotate: 0.0,
                alpha: 1.0,
            },
        );
    } else if mode == BgMode::Solid {
        // Plain colour: nothing over it.
    } else {
        vgradient(painter, screen, theme::with_alpha(s.accent, 0.18 * dim / 0.5), look.solid());
    }
    if light {
        // A solid theme's light colour needs no wash.
        if mode != BgMode::Solid {
            // Background brightness thins or thickens it (212 at 100%).
            let wash = 1.0 - (1.0 - 212.0 / 255.0) / s.bg_brightness;
            painter.rect_filled(screen, 0.0, Color32::from_white_alpha((wash * 255.0).round() as u8));
        }
    } else if mode != BgMode::Solid {
        // Keep text readable: darken toward the bottom and under the sidebar.
        vgradient(painter, screen, theme::shade(0.12), theme::shade(0.55));
    }
    // A theme's own gradients over the pages.
    // A wash meant for dark pages would only dirty light ones.
    if let Some([a, px]) = look.app.page_wash.filter(|_| !light) {
        let c = crate::preset::paint(&look.app.page_wash_color, s.accent);
        vgradient(painter, Rect::from_min_size(screen.min, vec2(screen.width(), px)), theme::with_alpha(c, a), Color32::TRANSPARENT);
    }
    fading
}

/// How dark Now playing's background is drawn, worked out once for its layers.
#[derive(Clone, Copy)]
pub struct NpDim {
    /// A video has the background (the theme's `video` settings apply).
    pub on_video: bool,
    pub auto_dim: f32,
    /// The full-screen cover's brightness, where the theme has one.
    pub fullbleed_level: f32,
    /// Darker still where the art would show too bright for the white text over it.
    pub readable: f32,
}

impl NpDim {
    pub fn new(s: &Scene, fullscreen: bool, on_video: bool) -> Self {
        let b = &s.look.background;
        let art = matches!(b.mode, BgMode::Kawarp | BgMode::CoverStatic);
        let over = ((s.art_brightness - b.auto_dim_from) / (1.0 - b.auto_dim_from).max(0.01)).max(0.0);
        // Settings › Appearance › Background brightness goes on top of the theme's dimming.
        let auto_dim = (1.0 - on_video.then_some(()).and(b.video.auto_dim).unwrap_or(b.auto_dim) * over) * s.bg_brightness;
        let theme_fullscreen = b.fullscreen_fullbleed.filter(|_| fullscreen);
        let fullbleed_level = (theme_fullscreen.unwrap_or(b.np_dim) * s.bg_brightness).clamp(0.0, 1.0);
        // Unless the theme sets how bright its full-screen cover is (reCover: at full).
        let readable = if s.dim_bright && theme_fullscreen.is_none() { crate::art::readable_dim(s.art_brightness * shown_level(b, art, fullbleed_level, fullscreen, auto_dim)) } else { 1.0 };
        NpDim { on_video, auto_dim, fullbleed_level, readable }
    }
}

/// About how much of the art's own brightness now playing's background shows, after the
/// theme's dimming (`auto_dim` included) and scrim: `art`, the theme's background is
/// the art; `fullbleed_level`, the full-screen cover's brightness where there is one.
fn shown_level(b: &crate::preset::Background, art: bool, fullbleed_level: f32, fullscreen: bool, auto_dim: f32) -> f32 {
    // Without the art, what's under it is a flat colour (which covers any layer too).
    let mut level = match b.layer {
        _ if !art => 0.0,
        // Each as painted: no brighter than the art itself.
        None => (b.np_dim * auto_dim).min(1.0),
        // The art at `np_dim` over the layer.
        Some(l) => b.np_dim * auto_dim.min(1.0) + (1.0 - b.np_dim) * (l.opacity * l.brightness.unwrap_or(1.0) * auto_dim).min(1.0),
    };
    if b.fullbleed(fullscreen) {
        level = level.max(fullbleed_level);
    }
    // The scrim's darkening, on average across the screen.
    let k = b.scrim / 0.3;
    let scrim = match b.scrim_gradient {
        Some([from, to]) => (from + to) / 2.0,
        None if k > 0.0 => ((0.18 * k).min(0.95) + (0.42 * k).min(0.95)) / 2.0,
        None => 0.0,
    };
    level * (1.0 - scrim.clamp(0.0, 1.0))
}

/// Now playing's background under its full-screen cover (where the theme has one):
/// the theme's still layer, then the cover's colours or the theme's colour. True when
/// it moves of itself (a turning or pulsing layer, a crossfade), to be drawn again in
/// about 33 ms.
pub fn np_under(painter: &Painter, rect: Rect, now: f64, s: &Scene, clock: &Clock, bg: Option<&Background>, d: NpDim) -> bool {
    let look = s.look;
    let b = &look.background;
    let art = matches!(b.mode, BgMode::Kawarp | BgMode::CoverStatic);
    // One colour: no cover, no gradient, no scrim. The visualizer still draws below.
    if s.flat_bg {
        painter.rect_filled(rect, 0.0, base_color(s));
        return false;
    }
    let on_video = d.on_video.then_some(());
    let mut moves = false;
    if let (Some(layer), Some(bg)) = (b.layer, bg) {
        // The theme's still cover under everything, pulsing if it does.
        // On the background's clock, so Settings › Appearance › Background speed moves it too.
        let t = clock.layer_time;
        let pulse = if layer.pulse_secs > 0.0 { (t as f32 * TAU / layer.pulse_secs).sin() * layer.pulse } else { 0.0 };
        let rotate = if layer.rotate_secs > 0.0 { (t / layer.rotate_secs as f64 % 1.0) as f32 * TAU } else { 0.0 };
        // Turning, it needs room for its corners.
        let room = if layer.rotate_secs > 0.0 { 1.45 } else { 1.0 };
        bg.paint(painter, rect, Params { time: 0.0, blend: 1.0, intensity: 0.0, saturation: layer.saturate.unwrap_or(b.saturation), dim: (layer.opacity * layer.brightness.unwrap_or(1.0) * d.auto_dim).min(1.0) * d.readable, scale: (b.scale * room) + pulse, contrast: 1.0, dither: b.dither, rotate, alpha: 1.0 });
        moves |= (layer.pulse_secs > 0.0 || layer.rotate_secs > 0.0) && s.playing;
    }
    if b.mode == BgMode::CoverFullbleed {
        painter.rect_filled(rect, 0.0, look.solid());
    } else if let Some(bg) = bg.filter(|_| art) {
        let blend = blend(s, now);
        moves |= blend < 1.0;
        let level = if s.reactive_bg && s.playing && b.mode != BgMode::CoverStatic { (s.level - b.beat_threshold).max(0.0) * b.reactive } else { 0.0 };
        // Over a layer the dim is the canvas's opacity (the theme's `opacity`): the
        // layer shows through instead of black, so only `auto_dim` darkens it.
        let (dim, alpha) = if b.layer.is_some() { (d.auto_dim.min(1.0) * d.readable, b.np_dim) } else { ((b.np_dim * d.auto_dim).min(1.0) * d.readable, 1.0) };
        bg.paint(
            painter,
            rect,
            Params {
                time: clock.bg_time as f32,
                blend,
                intensity: if b.mode == BgMode::CoverStatic { 0.0 } else { b.intensity },
                saturation: on_video.and(b.video.saturation).unwrap_or(b.saturation),
                dim,
                scale: b.scale + level.min(0.5) * 0.12,
                contrast: b.np_contrast,
                dither: on_video.and(b.video.dither).unwrap_or(b.dither),
                rotate: 0.0,
                alpha,
            },
        );
    } else if b.mode == BgMode::Solid {
        painter.rect_filled(rect, 0.0, crate::preset::hex(&look.app.np_solid).unwrap_or(look.solid()));
    } else {
        painter.rect_filled(rect, 0.0, theme::lerp_color(theme::bg(), s.accent, 0.25));
    }
    moves
}

/// Now playing's background over its full-screen cover: the theme's scrim, to keep text
/// readable, and its soft lights.
pub fn np_over(painter: &Painter, rect: Rect, s: &Scene) {
    if s.flat_bg {
        return;
    }
    let b = &s.look.background;
    let k = b.scrim / 0.3;
    if let Some([from, to]) = b.scrim_gradient {
        if b.scrim_across {
            hgradient(painter, rect, theme::shade(from), theme::shade(to));
        } else {
            vgradient(painter, rect, theme::shade(from), theme::shade(to));
        }
    } else if k > 0.0 {
        vgradient(painter, rect, theme::shade((0.18 * k).min(0.95)), theme::shade((0.42 * k).min(0.95)));
    }
    for o in &b.overlays {
        overlay_light(painter, rect, o, s.accent);
    }
}

/// Vertical gradient (top colour → bottom colour) over `rect`.
pub fn vgradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    gradient(painter, rect, [top, top, bottom, bottom]);
}

/// Horizontal gradient (left colour → right colour) over `rect`.
pub fn hgradient(painter: &Painter, rect: Rect, left: Color32, right: Color32) {
    gradient(painter, rect, [left, right, left, right]);
}

/// Corner colours: left top, right top, left bottom, right bottom.
fn gradient(painter: &Painter, rect: Rect, c: [Color32; 4]) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), c[0]);
    mesh.colored_vertex(rect.right_top(), c[1]);
    mesh.colored_vertex(rect.left_bottom(), c[2]);
    mesh.colored_vertex(rect.right_bottom(), c[3]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

/// A theme's soft light: an ellipse of colour fading out. Six triangles' worth of rings,
/// so it costs next to nothing to draw.
pub fn overlay_light(painter: &Painter, area: Rect, o: &crate::preset::Overlay, accent: Color32) {
    const STEPS: usize = 40;
    const RINGS: [(f32, f32); 4] = [(0.0, 1.0), (0.4, 0.55), (0.72, 0.18), (1.0, 0.0)];
    let color = theme::with_alpha(crate::preset::paint(&o.color, accent), o.alpha);
    let c = area.min + vec2(area.width() * o.x, area.height() * o.y);
    let (rx, ry) = (area.width() * o.rx, area.height() * o.ry);
    let mut m = egui::Mesh::default();
    for &(t, a) in &RINGS {
        for i in 0..STEPS {
            let (sin, cos) = (i as f32 / STEPS as f32 * TAU).sin_cos();
            m.colored_vertex(c + vec2(cos * rx, sin * ry) * t, color.gamma_multiply(a));
        }
    }
    let at = |ring: usize, i: usize| (ring * STEPS + i % STEPS) as u32;
    for ring in 0..RINGS.len() - 1 {
        for i in 0..STEPS {
            m.add_triangle(at(ring, i), at(ring, i + 1), at(ring + 1, i));
            m.add_triangle(at(ring, i + 1), at(ring + 1, i + 1), at(ring + 1, i));
        }
    }
    painter.add(m);
}
