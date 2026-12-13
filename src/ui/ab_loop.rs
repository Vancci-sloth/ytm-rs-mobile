//! A-B repeat (#370) on the desktop's seek bars: the right-click menu that sets it, and its
//! stretch drawn on the line. The loop itself is the player's (`player::ab_loop`), shared
//! with the phone.

use egui::{Color32, Rect, Response, Ui, pos2, vec2};

use super::{Action, App, widgets};
use crate::player::Player;
use crate::player::ab_loop::AbLoop;
use crate::theme::{self, icon};

impl App {
    /// The loop of the song playing now, if it has one.
    pub(super) fn ab_loop(&self) -> Option<&AbLoop> {
        self.player.ab_loop()
    }

    /// The playing song's loop as it plays now, start and end (`Player::ab_stretch`).
    pub(super) fn ab_stretch(&self) -> Option<(f64, f64)> {
        self.player.ab_stretch()
    }

    /// Back to the start at the end, as `skip_segments` skips: checked each frame, and
    /// woken for the end when nothing else draws.
    pub(super) fn keep_looping(&mut self, ctx: &egui::Context) {
        if let Some(wait) = self.with_player(Player::keep_looping) {
            ctx.request_repaint_after(wait);
        }
    }

    pub(super) fn loop_back(&mut self, start: f64) {
        self.with_player(|p| p.loop_back(start));
    }
}

/// A seek bar's right-click menu: a loop from or to the point clicked on `line`. Not for a
/// jam's guests, whose playback is the host's.
pub(super) fn loop_menu(app: &mut App, ui: &Ui, resp: &Response, line: Rect, total: f32, pos: f32) {
    if total <= 0.0 || app.jam.guest() {
        return;
    }
    // The point clicked, kept for the song it was clicked on.
    let at_id = resp.id.with(("loop-at", app.player.playing_id()));
    if resp.secondary_clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let t = ((p.x - line.left()) / line.width()).clamp(0.0, 1.0) * total;
        ui.ctx().data_mut(|d| d.insert_temp(at_id, t));
    }
    let looping = app.ab_loop().is_some();
    widgets::right_click_menu(resp).show(|ui| {
        // Its own width: a menu is otherwise as wide as what it's on, here the whole bar.
        widgets::menu_body(ui, 190.0);
        let t = ui.ctx().data(|d| d.get_temp::<f32>(at_id)).unwrap_or(pos);
        if widgets::menu_action(ui, Some(icon::REPEAT), crate::tr!("ui-loop-start")) {
            app.actions.push(Action::LoopStart(t));
        }
        if widgets::menu_action(ui, Some(icon::REPEAT), crate::tr!("ui-loop-end")) {
            app.actions.push(Action::LoopEnd(t));
        }
        if looping && widgets::menu_action(ui, Some(icon::X), crate::tr!("ui-loop-stop")) {
            app.actions.push(Action::LoopClear);
        }
    });
}

/// The loop's stretch on a seek bar's `line`: lit along it in `mark`, with a tick at each
/// end it has. The ticks have a dark edge, to show on a played part filled in `mark` too.
/// While it loops, the part played before its start (at `pos`) is dimmed: not the loop's.
pub(super) fn paint_loop(app: &App, ui: &Ui, line: Rect, total: f32, pos: f32, radius: f32, mark: Color32) {
    let Some(l) = app.ab_loop().filter(|_| total > 0.0) else { return };
    let x = |s: f64| line.left() + line.width() * (s as f32 / total).clamp(0.0, 1.0);
    let tick = |at: f32| {
        let r = Rect::from_center_size(pos2(at, line.center().y), vec2(2.0, line.height() + 8.0));
        ui.painter().rect_filled(r, 1.0, theme::with_alpha(mark, 0.9));
        ui.painter().rect_stroke(r, 1.0, egui::Stroke::new(1.0, theme::shade(0.35)), egui::StrokeKind::Outside);
    };
    // Looping: to the end it goes back from, kept clear of a crossfade.
    if let Some((_, end)) = app.ab_stretch() {
        let before = Rect::from_min_max(line.min, pos2(x(l.start).min(x(pos as f64)), line.bottom()));
        if before.width() > 0.0 {
            ui.painter().rect_filled(before, radius, theme::shade(0.55));
        }
        let band = Rect::from_min_max(pos2(x(l.start), line.top()), pos2(x(end), line.bottom()));
        ui.painter().rect_filled(band, radius, theme::with_alpha(mark, 0.35));
        tick(x(end));
    }
    tick(x(l.start));
}
