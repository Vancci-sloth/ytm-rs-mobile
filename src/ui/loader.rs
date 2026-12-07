//! The app's loading indicator, on the desktop and on the phone's lyrics.

use egui::{Color32, Pos2, Sense, Ui, Vec2, vec2};

use crate::theme;

/// What shows something's on its way: a spinner, or in some themes a shape morphing.
pub fn loader(ui: &mut Ui) {
    if !crate::preset::active().app.morph_loader {
        ui.spinner();
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(ui.spacing().interact_size.y), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center();
    let r = rect.width() * 0.46;
    // Lobes coming and going as it turns: 3, 5, 8, ...
    const SHAPES: [f32; 4] = [3.0, 5.0, 8.0, 12.0];
    let phase = t * 0.8;
    let (a, b) = (SHAPES[phase as usize % 4], SHAPES[(phase as usize + 1) % 4]);
    let k = theme::ease_in_out(phase.fract());
    let color = ui.ctx().data(|d| d.get_temp::<Color32>(egui::Id::unique("accent"))).unwrap_or(theme::RED);
    let pts: Vec<Pos2> = (0..64).map(|i| {
        let ang = i as f32 / 64.0 * std::f32::consts::TAU;
        let wave = |n: f32| (ang * n + t).cos() * 0.14;
        let rr = r * (0.82 + wave(a) * (1.0 - k) + wave(b) * k);
        c + vec2((ang + t * 0.5).cos(), (ang + t * 0.5).sin()) * rr
    }).collect();
    ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}
