//! The find box above a song list (`crate::find` is what it finds and how lists sort).

use egui::{Rect, Sense, Ui, Vec2, pos2, vec2};

pub use crate::find::*;
use super::Page;
use super::tracks::Tracks;
use super::widgets::{icon_at, named};
use crate::theme::{self, icon};

pub const BOX_W: f32 = 260.0;
const BOX_H: f32 = 38.0;

impl ListFind {
    /// The box, for a list of `tracks`, with how many match inside it: true when what's
    /// looked for changed.
    pub fn show(&mut self, ui: &mut Ui, page: &Page, tracks: Tracks) -> bool {
        let Some(total) = self.shown(page, &tracks) else { return false };
        let w = ui.available_width().min(BOX_W);
        let (rect, field) = ui.allocate_exact_size(vec2(w, BOX_H), Sense::click());
        let field = field.on_hover_cursor(egui::CursorIcon::Text);
        ui.painter().rect_filled(rect, BOX_H / 2.0, theme::glass(0.09));
        icon_at(ui, pos2(rect.left() + 18.0, rect.center().y), icon::SEARCH, 15.0, theme::text_dim());
        let clearable = !self.query.is_empty();
        let end = rect.right() - if clearable { 36.0 } else { 12.0 };
        let count = self.searching(page).then(|| tracks.found(ui.ctx(), self, page)).flatten().map(|f| ui.painter().layout_no_wrap(crate::tr!("ui-find-count", found = f.rows.len(), total = total), theme::regular(12.5), theme::text_faint()));
        let count_w = count.as_ref().map_or(0.0, |g| g.size().x + 8.0);
        let inner = Rect::from_min_max(pos2(rect.left() + 34.0, rect.top() + 3.0), pos2((end - count_w).max(rect.left() + 60.0), rect.bottom() - 3.0));
        if let Some(g) = count {
            let at = pos2(end - g.size().x, rect.center().y - g.size().y / 2.0);
            ui.painter().galley(at, g, theme::text_faint());
        }
        // In a child, so what comes after the box (the Sort button) isn't drawn over it.
        let edit = ui.new_child(egui::UiBuilder::new().id_salt("find-field").max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center))).add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(egui::RichText::new(crate::tr!("ui-find-list")).color(theme::text_faint()))
                .font(theme::regular(14.0))
                .frame(egui::Frame::NONE)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(inner.width()),
        );
        let mut changed = edit.changed();
        if clearable {
            let x = Rect::from_center_size(pos2(rect.right() - 19.0, rect.center().y), Vec2::splat(26.0));
            let resp = named(ui.interact(x, ui.scope_id().with("find-clear"), Sense::click()), crate::tr!("settings-clear")).on_hover_cursor(egui::CursorIcon::PointingHand);
            let h = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
            if h > 0.0 {
                ui.painter().circle_filled(x.center(), 13.0, theme::glass(0.10 * h));
            }
            icon_at(ui, x.center(), icon::X, 14.0, theme::lerp_color(theme::text_dim(), theme::text(), h));
            if resp.clicked() {
                self.query.clear();
                changed = true;
                edit.request_focus();
            }
        }
        if field.clicked() || ui.input(|i| i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::F)) {
            edit.request_focus();
        }
        changed
    }
}
