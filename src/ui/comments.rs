//! Now playing's Comments panel, drawn (`crate::comments` keeps it).

use egui::{Color32, Rect, RichText, Sense, Ui, pos2, vec2};

use super::App;
use super::widgets::{self, icon_at, text_at};
use crate::comments::{Act, Comment, Load, Node, STATE, State};
use crate::theme;

const THUMBS_UP: char = '\u{e18a}';
const INDENT: f32 = 44.0;

/// The panel: the count and Top / Newest, the comment box, then the comments.
pub fn panel(app: &mut App, ui: &mut Ui) {
    let Some(video) = app.player.playing_id().map(str::to_owned) else { return };
    // Another song: its own comments, asked for only now that the panel shows.
    crate::comments::show(&video, &app.backend);
    let mut guard = STATE.lock().unwrap();
    let st = &mut *guard;
    let mut acts = Vec::new();
    match st.load {
        Load::Loading => {
            ui.label(RichText::new(crate::tr!("comment-loading")).color(theme::text_dim()));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        Load::Off => {
            ui.label(RichText::new(crate::tr!("comment-disabled")).color(theme::text_dim()));
        }
        Load::Failed => {
            ui.label(RichText::new(crate::tr!("comment-load-failed")).color(theme::text_dim()));
            ui.add_space(4.0);
            if link(ui, ui.cursor().min + vec2(6.0, 4.0), crate::tr!("ui-try-again"), None, "comments-retry") {
                acts.push(Act::Retry);
            }
        }
        Load::Ready => list(app, ui, st, &mut acts),
    }
    for a in acts {
        if crate::comments::apply(st, &app.backend, app.logged_in, a) {
            app.start_sign_in(ui.ctx());
        }
    }
}

/// The loaded list: header, comment box, comments and their open replies.
fn list(app: &App, ui: &mut Ui, st: &mut State, acts: &mut Vec<Act>) {
    let signed_in = app.logged_in;
    let look = app.look();
    let row = look.app.row_look.clone();
    let accent = app.accent_color();
    ui.horizontal(|ui| {
        ui.label(RichText::new(&st.count).font(theme::semibold(15.0)).color(theme::text()));
        if st.sort.iter().all(Option::is_some) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::default_chip(ui, crate::tr!("comment-newest"), st.newest).clicked() {
                    acts.push(Act::Sort(true));
                }
                if widgets::default_chip(ui, crate::tr!("comment-top"), !st.newest).clicked() {
                    acts.push(Act::Sort(false));
                }
            });
        }
    });
    ui.add_space(10.0);
    egui::ScrollArea::vertical().id_salt(("np-comments", st.video.clone(), st.newest)).auto_shrink(false).show(ui, |ui| {
        composer(ui, st, signed_in, app.account_avatar.as_deref(), &row, acts);
        if st.sorting.is_some() {
            text_at(ui, ui.cursor().min + vec2(row.pad.max(8.0), 4.0), crate::tr!("comment-loading"), theme::regular(13.0), theme::text_dim(), 240.0);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        if st.root.is_empty() {
            text_at(ui, ui.cursor().min + vec2(row.pad.max(8.0), 4.0), crate::tr!("comment-empty"), theme::regular(13.0), theme::text_dim(), 240.0);
        }
        let root = st.root.clone();
        for (i, n) in root.iter().enumerate() {
            match n {
                Node::Comment(c, d) => {
                    comment_row(ui, st, c, &c.id, *d, i > 0, signed_in, &row, accent, acts);
                    if st.open.contains(&c.id) {
                        for n in st.threads.get(&c.id).cloned().unwrap_or_default() {
                            match &n {
                                Node::Comment(r, d) => comment_row(ui, st, r, &c.id, *d, false, signed_in, &row, accent, acts),
                                Node::More { token, label, depth } => more_row(ui, st, token, label, *depth, &row, acts),
                            }
                        }
                    }
                }
                Node::More { token, label, depth } => more_row(ui, st, token, label, *depth, &row, acts),
            }
        }
        ui.add_space(24.0);
    });
}

/// A rounded text field in `rect`.
fn field(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str, salt: &str) -> egui::Response {
    let inner = rect.shrink2(vec2(16.0, 0.0));
    // The fill goes under the text, but how bright it is depends on the field's focus.
    let bg = ui.painter().add(egui::Shape::Noop);
    let edit = ui.put(
        inner,
        egui::TextEdit::singleline(text)
            .id_salt(salt)
            .hint_text(RichText::new(hint).color(theme::text_faint()))
            .font(theme::regular(14.0))
            .text_color(theme::text())
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    );
    let k = theme::anim_bool(ui.ctx(), edit.id.with("f"), edit.has_focus(), 0.15);
    ui.painter().set(bg, egui::Shape::rect_filled(rect, rect.height() / 2.0, theme::glass(0.10 + 0.04 * k)));
    ui.painter().rect_stroke(rect, rect.height() / 2.0, egui::Stroke::new(1.0, theme::glass(0.10 + 0.30 * k)), egui::StrokeKind::Inside);
    edit
}

/// Pills in a row, right-aligned in `rect`: (label, primary, enabled). Which were clicked.
fn pills(ui: &mut Ui, rect: Rect, list: &[(&str, bool, bool)]) -> Vec<bool> {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = 8.0;
    let mut clicked: Vec<bool> = list.iter().rev().map(|&(label, primary, on)| child.add_enabled_ui(on, |ui| widgets::pill(ui, label, None, primary)).inner.clicked()).collect();
    clicked.reverse();
    clicked
}

/// The box at the top: signed in, a field to comment in; signed out, a prompt to sign in.
fn composer(ui: &mut Ui, st: &mut State, signed_in: bool, photo: Option<&str>, row: &crate::preset::RowLook, acts: &mut Vec<Act>) {
    let pad = row.pad.max(8.0);
    let left = ui.max_rect().left() + pad;
    let right = ui.max_rect().right() - pad;
    let top = ui.cursor().top();
    let avatar = Rect::from_min_size(pos2(left, top + 4.0), vec2(32.0, 32.0));
    ui.painter().circle_filled(avatar.center(), 16.0, theme::glass(0.14));
    // Signed in: the account's own picture, as beside YouTube's box.
    if let Some(url) = photo.filter(|_| signed_in) {
        widgets::paint_remote(ui, url, avatar, 16.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    let x = avatar.right() + 12.0;
    let mut h = 40.0;
    if !signed_in {
        text_at(ui, pos2(x, top + 11.0), crate::tr!("comment-sign-in"), theme::regular(14.0), theme::text(), right - x - 120.0);
        let r = Rect::from_min_max(pos2(x, top + 1.0), pos2(right, top + 39.0));
        if pills(ui, r, &[(crate::tr!("nav-sign-in"), true, true)])[0] {
            acts.push(Act::SignIn);
        }
    } else if st.create_params.is_some() {
        let f = Rect::from_min_max(pos2(x, top), pos2(right, top + 40.0));
        let edit = field(ui, f, &mut st.draft, crate::tr!("comment-new"), "comment-box");
        if edit.has_focus() || !st.draft.trim().is_empty() {
            let r = Rect::from_min_max(pos2(x, f.bottom() + 8.0), pos2(right, f.bottom() + 46.0));
            let c = pills(ui, r, &[(crate::tr!("ui-cancel"), false, true), (crate::tr!("comment-post"), true, !st.draft.trim().is_empty() && !st.sending)]);
            if c[0] {
                acts.push(Act::CancelComment);
            }
            if c[1] {
                acts.push(Act::SendComment);
            }
            h += 46.0;
        }
    } else {
        text_at(ui, pos2(x, top + 11.0), crate::tr!("comment-compose-disabled"), theme::regular(14.0), theme::text_dim(), right - x);
    }
    if let Some(note) = &st.note {
        text_at(ui, pos2(x, top + h + 8.0), note, theme::regular(12.5), theme::text_dim(), right - x);
        h += 26.0;
    }
    ui.allocate_rect(Rect::from_min_max(pos2(ui.max_rect().left(), top), pos2(ui.max_rect().right(), top + h + 14.0)), Sense::hover());
}

#[allow(clippy::too_many_arguments)]
fn comment_row(ui: &mut Ui, st: &mut State, c: &Comment, thread: &str, depth: u8, separator: bool, signed_in: bool, row: &crate::preset::RowLook, accent: Color32, acts: &mut Vec<Act>) {
    let w = ui.available_width();
    let top = ui.cursor().top();
    let pad = row.pad.max(8.0);
    let indent = INDENT * f32::from(depth.min(2));
    let size = if depth == 0 { 32.0 } else { 24.0 };
    let left = ui.max_rect().left() + indent;
    let avatar = Rect::from_min_size(pos2(left + pad, top + pad), vec2(size, size));
    let x = avatar.right() + 12.0;
    let tw = (ui.max_rect().right() - pad - x).max(60.0);
    let fmt = |font| egui::TextFormat { font_id: font, color: theme::text(), line_height: Some(20.0), ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    job.append(&c.text[..c.mention], 0.0, fmt(theme::semibold(14.0)));
    job.append(&c.text[c.mention..], 0.0, fmt(theme::regular(14.0)));
    job.wrap.max_width = tw;
    job.wrap.max_rows = 6;
    let body = ui.fonts_mut(|f| f.layout_job(job));
    let toggle = depth == 0 && c.replies_token.is_some() && !c.replies.is_empty() && c.replies != "0";
    let h = pad + 18.0 + 4.0 + body.size().y + 8.0 + 18.0 + if toggle { 30.0 } else { 0.0 } + pad;
    let rect = Rect::from_min_size(pos2(left, top), vec2(w - indent, h));
    let resp = ui.allocate_rect(rect, Sense::hover());
    let hk = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if hk > 0.0 {
        ui.painter().rect_filled(rect, row.radius, theme::glass(row.hover * hk));
    }
    if row.separator > 0.0 && separator {
        ui.painter().hline(rect.x_range(), rect.top(), egui::Stroke::new(1.0, theme::glass(row.separator)));
    }
    ui.painter().circle_filled(avatar.center(), size / 2.0, theme::glass(0.12));
    if !c.avatar.is_empty() {
        widgets::paint_remote(ui, &c.avatar, avatar, size / 2.0, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    // @handle · time; the uploader's own handle on a pill, as YouTube marks it.
    let y = top + pad;
    let name_font = theme::semibold(13.0);
    let name_r = if c.creator {
        let g = widgets::galley(ui, &c.author, name_font.clone(), theme::on_fill(theme::text_dim()), tw);
        let pill = Rect::from_min_size(pos2(x, y - 1.0), vec2(g.size().x + 12.0, 20.0));
        ui.painter().rect_filled(pill, 10.0, theme::text_dim());
        ui.painter().galley(pill.min + vec2(6.0, (20.0 - g.size().y) / 2.0), g.clone(), Color32::BLACK);
        widgets::tip_if_elided(ui, pill, &g, &c.author);
        pill
    } else {
        text_at(ui, pos2(x, y), &c.author, name_font, theme::text(), tw * 0.7)
    };
    text_at(ui, pos2(name_r.right() + 6.0, y + 1.0), &c.published, theme::regular(12.0), theme::text_dim(), tw * 0.3);
    ui.painter().galley(pos2(x, y + 22.0), body.clone(), theme::text());
    // The like: the thumb and count are a button. Liked, the thumb is filled and white;
    // hover only brightens it.
    let ty = y + 22.0 + body.size().y + 8.0;
    let liked = st.liked.get(&c.id).copied().unwrap_or(c.liked);
    let count = if liked && !c.likes_liked.is_empty() { &c.likes_liked } else { &c.likes };
    let cw = widgets::galley(ui, count, theme::regular(12.5), Color32::PLACEHOLDER, 80.0).size().x;
    let hit = Rect::from_min_max(pos2(x - 4.0, ty - 4.0), pos2(x + 22.0 + cw + 8.0, ty + 22.0));
    let like = widgets::named(ui.interact(hit, ui.scope_id().with(("like", &c.id)), Sense::click()), if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like") }).on_hover_cursor(egui::CursorIcon::PointingHand);
    let lk = theme::anim_bool(ui.ctx(), like.id.with("h"), like.hovered(), 0.15);
    let col = if liked { theme::text() } else { theme::lerp_color(theme::text_dim(), theme::text(), lk) };
    if like.clicked() {
        acts.push(Act::Like(c.id.clone(), if liked { c.unlike_action.clone() } else { c.like_action.clone() }, !liked));
    }
    if liked {
        thumb_fill(ui, pos2(x + 8.0, ty + 9.0), 15.0, col);
    }
    icon_at(ui, pos2(x + 8.0, ty + 9.0), THUMBS_UP, 15.0, col);
    let lr = text_at(ui, pos2(x + 22.0, ty + 1.0), count, theme::regular(12.5), col, 80.0);
    let mut rx = lr.right() + 16.0;
    if c.hearted {
        icon_at(ui, pos2(rx + 7.0, ty + 9.0), theme::icon::HEART, 14.0, accent);
        rx += 26.0;
    }
    if link(ui, pos2(rx, ty + 1.0), crate::tr!("comment-reply"), None, &format!("reply-{}", c.id)) {
        let prefill = if depth > 0 { format!("{} ", c.author) } else { String::new() };
        acts.push(Act::Reply(c.id.clone(), prefill));
    }
    // "▾ 11 replies" / "▴ Hide replies", white: a cover-sampled accent can be the backdrop's own colour.
    if toggle {
        let open = st.open.contains(&c.id);
        let label = if open {
            crate::tr!("comment-hide-replies").to_owned()
        } else {
            crate::tr!("comment-reply-count", count = c.replies.as_str())
        };
        let glyph = if open { theme::icon::CHEVRON_UP } else { theme::icon::CHEVRON_DOWN };
        if link(ui, pos2(x, ty + 30.0), &label, Some(glyph), &format!("replies-{}", c.id)) {
            acts.push(Act::Toggle(c.id.clone(), c.replies_token.clone()));
        }
    }
    if st.reply_to.as_deref() == Some(&c.id) {
        reply_box(ui, st, c, thread, x, signed_in, row, acts);
    }
}

/// The inside of Lucide's thumbs-up, to fill under its outline glyph (the icon font has
/// outlines only). Convex pieces of its 24-unit path: the cuff, the hand, the thumb.
fn thumb_fill(ui: &Ui, center: egui::Pos2, size: f32, color: Color32) {
    // Map the path's units the way `icon_at` places the glyph: its ink centred on `center`.
    let g = ui.painter().layout_no_wrap(THUMBS_UP.to_string(), theme::icon_font(size), color);
    let ink = g.mesh_bounds;
    // The stroked path spans x 1..22.75 and y 1..23 (2..21.75 and 2..22, plus a 1-unit stroke).
    let k = if ink.is_positive() { ink.height() / 22.0 } else { size / 24.0 };
    let p = |x: f32, y: f32| center + vec2((x - 11.875) * k, (y - 12.0) * k);
    let pieces: [&[(f32, f32)]; 3] = [
        &[(2.5, 10.5), (7.0, 10.5), (7.0, 21.5), (2.5, 21.5)],
        &[(7.0, 10.0), (19.83, 10.0), (21.4, 11.0), (21.75, 12.56), (19.42, 20.56), (17.5, 22.0), (7.0, 22.0)],
        &[(7.0, 10.0), (12.0, 2.0), (13.5, 2.3), (14.8, 3.5), (15.0, 5.88), (14.0, 10.0)],
    ];
    for piece in pieces {
        let pts = piece.iter().map(|&(x, y)| p(x, y)).collect();
        ui.painter().add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    }
}

/// A clickable bit of text, white and semibold, on a soft pill when hovered. `true`: clicked.
fn link(ui: &mut Ui, at: egui::Pos2, label: &str, glyph: Option<char>, salt: &str) -> bool {
    let gw = if glyph.is_some() { 20.0 } else { 0.0 };
    let g = widgets::galley(ui, label, theme::semibold(12.5), Color32::PLACEHOLDER, 240.0);
    let r = Rect::from_min_size(at - vec2(6.0, 4.0), vec2(g.size().x + gw + 12.0, g.size().y + 8.0));
    let resp = widgets::named(ui.interact(r, ui.scope_id().with(salt), Sense::click()), label).on_hover_cursor(egui::CursorIcon::PointingHand);
    let k = theme::anim_bool(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.15);
    if k > 0.0 {
        ui.painter().rect_filled(r, r.height() / 2.0, theme::glass(0.10 * k));
    }
    if let Some(gl) = glyph {
        icon_at(ui, pos2(at.x + 7.0, at.y + g.size().y / 2.0), gl, 14.0, theme::text());
    }
    ui.painter().galley(pos2(at.x + gw, at.y), g, theme::text());
    resp.clicked()
}

/// Under the comment being answered: signed in, a field and Cancel / Reply; signed out, a
/// prompt to sign in.
#[allow(clippy::too_many_arguments)]
fn reply_box(ui: &mut Ui, st: &mut State, c: &Comment, thread: &str, x: f32, signed_in: bool, row: &crate::preset::RowLook, acts: &mut Vec<Act>) {
    let right = ui.max_rect().right() - row.pad.max(8.0);
    let top = ui.cursor().top();
    let h = if signed_in {
        let f = Rect::from_min_max(pos2(x, top), pos2(right, top + 38.0));
        field(ui, f, &mut st.reply_draft, crate::tr!("comment-new-reply"), &format!("reply-box-{}", c.id));
        let r = Rect::from_min_max(pos2(x, f.bottom() + 8.0), pos2(right, f.bottom() + 46.0));
        let b = pills(ui, r, &[(crate::tr!("ui-cancel"), false, true), (crate::tr!("comment-reply"), true, !st.reply_draft.trim().is_empty() && !st.sending)]);
        if b[0] {
            acts.push(Act::CancelReply);
        }
        if b[1] {
            acts.push(Act::SendReply(c.reply_params.clone(), thread.to_owned()));
        }
        38.0 + 46.0
    } else {
        text_at(ui, pos2(x, top + 11.0), crate::tr!("comment-sign-in-reply"), theme::regular(14.0), theme::text(), right - x - 200.0);
        let r = Rect::from_min_max(pos2(x, top + 1.0), pos2(right, top + 39.0));
        let b = pills(ui, r, &[(crate::tr!("ui-cancel"), false, true), (crate::tr!("nav-sign-in"), true, true)]);
        if b[0] {
            acts.push(Act::CancelReply);
        }
        if b[1] {
            acts.push(Act::SignIn);
        }
        40.0
    };
    ui.allocate_rect(Rect::from_min_max(pos2(x, top), pos2(right, top + h + 12.0)), Sense::hover());
}

/// "Show more replies", "Loading replies…", or a retry when it failed.
fn more_row(ui: &mut Ui, st: &State, token: &str, label: &str, depth: u8, row: &crate::preset::RowLook, acts: &mut Vec<Act>) {
    let pad = row.pad.max(8.0);
    let x = ui.max_rect().left() + INDENT * f32::from(depth.min(2)) + pad;
    let top = ui.cursor().top();
    if st.pending.contains(token) {
        let what = if depth == 0 { crate::tr!("comment-loading") } else { crate::tr!("comment-loading-replies") };
        text_at(ui, pos2(x, top + 8.0), what, theme::regular(12.5), theme::text_dim(), 240.0);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    } else if st.failed.contains(token) {
        if link(ui, pos2(x, top + 8.0), crate::tr!("comment-retry"), None, &format!("retry-{token}")) {
            acts.push(Act::Fetch(token.to_owned()));
        }
    } else if link(ui, pos2(x, top + 8.0), if label.is_empty() { crate::tr!("comment-more-replies") } else { label }, Some(theme::icon::CHEVRON_DOWN), &format!("more-{token}")) {
        acts.push(Act::Fetch(token.to_owned()));
    }
    ui.allocate_rect(Rect::from_min_size(pos2(x, top), vec2(200.0, 34.0)), Sense::hover());
}
