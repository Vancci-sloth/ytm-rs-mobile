//! Listen together: the page (start, join, the room) and what the window does around
//! the room. Playback in it (the host sending, guests following) is the player's
//! (`crate::player::jam`), the connection `crate::jam`.

use std::time::Duration;

use egui::{Align2, RichText, Sense, Ui, pos2, vec2};

use super::pages::{divider, page_title, section_label, setting_row, setting_row_wide, settings_card, toggle};
use super::queue::Entry;
use super::widgets::{icon_at, pill};
use super::{Action, App, Page};
use crate::jam::{Cmd, GuestCap};
use crate::model::{Target, Track};
pub use crate::player::jam::{Order, Session};
use crate::player::Player;
use crate::theme::{self, icon};

impl App {
    /// Do `f` with the player and the room, then what the player asks of the window.
    fn with_room<R>(&mut self, f: impl FnOnce(&mut Player, &mut Session) -> R) -> R {
        self.sync_jam_role();
        let r = f(&mut self.player, &mut self.jam);
        self.player_effects();
        r
    }
}

fn my_name(app: &App) -> String {
    [Some(app.jam.name.clone()), app.account_name.clone()]
        .into_iter()
        .flatten()
        .map(|n| n.trim().to_owned())
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| crate::tr!("jam-guest").to_owned())
}

pub fn start(app: &mut App) {
    start_with(app, None);
}

fn start_with(app: &mut App, code: Option<String>) {
    let name = my_name(app);
    app.with_room(|p, s| p.jam_start(s, code, name));
}

pub fn join(app: &mut App, code: &str) {
    let name = my_name(app);
    app.with_room(|p, s| p.jam_join(s, code, name));
}

/// Leave the room (the host ends it for everyone). Playback carries on locally.
pub fn leave(app: &mut App) {
    app.with_room(Player::jam_leave);
}

/// Dev hooks: YTM_JAM_HOST=<code> starts a room with that code, YTM_JAM_JOIN=<code> joins one.
pub fn dev_hooks(app: &mut App) {
    if let Some(code) = super::dev_var("YTM_JAM_HOST").and_then(crate::jam::normalize_code) {
        app.go(Page::Jam);
        start_with(app, Some(code));
    } else if let Some(code) = super::dev_var("YTM_JAM_JOIN") {
        app.go(Page::Jam);
        join(app, code);
    }
}

/// Dev hook: YTM_JAM_SCRIPT="<secs>:<action>,…" presses buttons at those app times, as
/// whoever this instance is (a guest's go to the host as requests). Actions: skip, prev,
/// toggle, seek=<secs>, add=<videoId> (titled with it), control=on|off, queue=on|off, and
/// the host's order=added|listener, shuffle and cap=<songs>|unlimited.
pub fn dev_script(app: &mut App, ctx: &egui::Context, now: f64) {
    let Some(script) = super::dev_var("YTM_JAM_SCRIPT") else { return };
    for (i, step) in script.split(',').enumerate() {
        let Some((t, act)) = step.split_once(':') else { continue };
        let Ok(t) = t.parse::<f64>() else { continue };
        if i < app.jam.script_done {
            continue;
        }
        if now < t {
            // A paused app doesn't redraw on its own.
            ctx.request_repaint_after(Duration::from_secs_f64(t - now));
            break;
        }
        app.jam.script_done = i + 1;
        log::info!("jam: script {act}");
        let (control, queue) = (app.jam.control, app.jam.queue);
        match act {
            "skip" => app.next(),
            "prev" => app.prev(),
            "toggle" => app.toggle(),
            "control=on" => app.jam.set_control(true, queue),
            "control=off" => app.jam.set_control(false, queue),
            "queue=on" => app.jam.set_control(control, true),
            "queue=off" => app.jam.set_control(control, false),
            "order=added" => set_order(app, Order::Added),
            "order=listener" => set_order(app, Order::ByListener),
            "shuffle" => app.with_room(Player::jam_shuffle_once),
            "cap=unlimited" => app.jam.guest_waiting = GuestCap::UNLIMITED,
            a if a.starts_with("cap=") => {
                if let Ok(n) = a[4..].parse() {
                    app.jam.guest_waiting = GuestCap::songs(n);
                }
            }
            a if a.starts_with("add=") => {
                let track = crate::model::Track { id: a[4..].to_owned(), title: a[4..].to_owned(), artists: vec![], ..Default::default() };
                app.apply(Action::Enqueue(track));
            }
            a if a.starts_with("seek=") => {
                if let Ok(s) = a[5..].parse() {
                    app.apply(Action::Seek(s));
                }
            }
            _ => {}
        }
    }
}

/// A link (or a code from another launch) asked to join a room: its code is filled in on
/// the page, and joining waits for Join, so a web page can't put anyone in a room.
pub fn open_link(app: &mut App, code: String) {
    app.go(Page::Jam);
    let normalized = crate::jam::normalize_code(&code);
    if normalized.is_some() && app.jam.conn.as_ref().map(|c| Some(&c.code)) == Some(normalized.as_ref()) {
        return;
    }
    app.jam.code_input = normalized.unwrap_or(code);
    app.jam.error = None;
    if app.jam.conn.is_some() {
        app.toast(crate::tr!("jam-leave-before-joining"));
    }
}

/// Every frame: handle what arrived, then (host) send changes or (guest) catch up.
pub fn tick(app: &mut App) {
    app.with_room(Player::jam_tick);
}

/// Songs the host adds have their own turn even if a guest queued the same song.
pub fn host_entry(app: &mut App, track: Track, next: bool) -> Entry {
    app.jam.host_entry(track, next)
}

/// Host: keep the queue in `order` from now on (`Player::jam_set_order`).
pub fn set_order(app: &mut App, order: Order) {
    app.with_room(|p, s| p.jam_set_order(s, order));
}

/// By listener: the queue after the current song put in turns (`Player::jam_reorder`).
pub fn reorder(app: &mut App) {
    app.with_room(Player::jam_reorder);
}

/// Host: the queue came back shuffled or not (`Player::jam_queue_came_back`).
pub fn queue_came_back(app: &mut App) {
    app.with_room(Player::jam_queue_came_back);
}

/// Room for the cap's four chips; a longer "Unlimited" in some language widens the row itself.
const CAP_CHIPS_W: f32 = 300.0;

/// Host: how many songs each guest may have waiting (#775). The next state sent carries it.
fn guest_waiting_row(app: &mut App, ui: &mut Ui) {
    let unlimited = crate::tr!("jam-guest-waiting-unlimited");
    setting_row_wide(ui, crate::tr!("jam-guest-waiting"), Some(crate::tr!("jam-guest-waiting-desc")), CAP_CHIPS_W, |ui| {
        // Right to left: the row reads 5, 10, 20, Unlimited.
        for cap in [GuestCap::UNLIMITED, GuestCap::songs(20), GuestCap::songs(10), GuestCap::songs(5)] {
            let label = cap.limit().map_or_else(|| unlimited.to_owned(), |n| n.to_string());
            if super::widgets::chip(ui, &label, app.jam.guest_waiting == cap).clicked() {
                app.jam.guest_waiting = cap;
            }
        }
    });
}

/// Host, above the queue: how it's kept in order, and Shuffle once.
pub fn order_row(app: &mut App, ui: &mut Ui, pad: f32) {
    ui.horizontal(|ui| {
        ui.add_space(pad);
        let modes = [
            (Order::Added, crate::tr!("jam-order-added"), crate::tr!("jam-order-added-desc")),
            (Order::ByListener, crate::tr!("jam-order-by-listener"), crate::tr!("jam-order-by-listener-desc")),
        ];
        for (order, label, desc) in modes {
            if super::widgets::chip(ui, label, app.jam.order == order).on_hover_text(desc).clicked() {
                set_order(app, order);
            }
        }
        if super::widgets::icon_button(ui, icon::SHUFFLE, 14.0, crate::tr!("jam-shuffle-once"), false).clicked() {
            app.with_room(Player::jam_shuffle_once);
        }
    });
}

/// Ask the host to do something (as a guest).
fn request(app: &mut App, cmd: Cmd) {
    app.with_room(|p, s| p.jam_request(s, cmd));
}

/// A guest's action: things that would change the room's playback go to the host
/// instead. Returns the action if it should run locally.
pub fn guest_action(app: &mut App, a: Action) -> Option<Action> {
    match a {
        Action::Play(tracks, i) | Action::PlayFound(tracks, i) | Action::PlayOffline(tracks, i) => app.with_room(|p, s| p.jam_guest_play(s, tracks, i)),
        Action::Open(Target::Song(t)) | Action::Radio(t) | Action::Mix(t, _) | Action::Enqueue(t) => request(app, Cmd::Add { track: t }),
        Action::PlayNext(t) => request(app, Cmd::Next { track: t }),
        Action::PlayCollection(..) | Action::QueueCollection(..) | Action::Shuffle(_) => app.toast(crate::tr!("jam-add-one")),
        Action::QueueJump(i) => request(app, Cmd::Jump { index: i }),
        Action::QueueRemove(_) | Action::QueueNext(_) => app.toast(crate::tr!("jam-host-only-queue")),
        Action::QueueClear => app.toast(crate::tr!("jam-host-only-queue")),
        Action::QueueMove { .. } => app.toast(crate::tr!("jam-host-only-queue")),
        Action::Seek(secs) => request(app, Cmd::Seek { pos: (secs.max(0.0) * 1000.0) as u64 }),
        Action::TogglePlay => request(app, Cmd::Toggle),
        a => return Some(a),
    }
    None
}

// ------------------------------------------------------------------------ page

pub fn page(app: &mut App, ui: &mut Ui) {
    let avail = ui.available_width();
    let w = avail.min(720.0);
    ui.horizontal(|ui| {
        ui.add_space(((avail - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            page_title(ui, crate::tr!("nav-listen-together"));
            if app.jam.active() {
                room(app, ui);
            } else {
                lobby(app, ui);
            }
        });
    });
}

fn dim(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::regular(13.5)).color(theme::text_dim()));
}

fn lobby(app: &mut App, ui: &mut Ui) {
    dim(ui, crate::tr!("jam-intro"));
    section_label(ui, crate::tr!("jam-start"), None);
    settings_card(ui, |ui| {
        let hint = app.account_name.clone().unwrap_or_else(|| crate::tr!("jam-guest").to_owned());
        setting_row(ui, crate::tr!("jam-name"), Some(crate::tr!("jam-name-desc")), |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(200.0, 36.0), Sense::hover());
            ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
            let inner = rect.shrink2(vec2(12.0, 4.0));
            ui.put(
                inner,
                egui::TextEdit::singleline(&mut app.jam.name)
                    .hint_text(RichText::new(hint).color(theme::text_faint()))
                    .font(theme::regular(14.0))
                    .char_limit(32)
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(inner.width()),
            );
        });
        divider(ui);
        setting_row(ui, crate::tr!("jam-host-session"), Some(crate::tr!("jam-host-desc")), |ui| {
            if pill(ui, crate::tr!("jam-start-button"), Some(icon::USERS), true).clicked() {
                start(app);
            }
        });
    });
    section_label(ui, crate::tr!("jam-join-session"), None);
    settings_card(ui, |ui| {
        ui.add_space(12.0);
        dim(ui, crate::tr!("jam-join-desc"));
        ui.add_space(10.0);
        let mut join_now = false;
        // Button on the right edge, the field filling the rest, both one height.
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 42.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            join_now |= pill(ui, crate::tr!("jam-join-button"), None, true).clicked();
            ui.add_space(10.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
            let inner = rect.shrink2(vec2(14.0, 4.0));
            let edit = ui.put(
                inner,
                egui::TextEdit::singleline(&mut app.jam.code_input)
                    .hint_text(RichText::new("ABC234").color(theme::text_faint()))
                    .font(theme::semibold(16.0))
                    .frame(egui::Frame::NONE)
                    .align(egui::Align2::LEFT_CENTER)
                    .desired_width(inner.width()),
            );
            if edit.changed() {
                app.jam.error = None;
            }
            join_now |= edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
        if join_now {
            let code = app.jam.code_input.clone();
            join(app, &code);
        }
        if let Some(e) = &app.jam.error {
            ui.add_space(8.0);
            ui.label(RichText::new(e).font(theme::regular(13.0)).color(theme::RED));
        }
        ui.add_space(14.0);
    });
}

fn room(app: &mut App, ui: &mut Ui) {
    let code = app.jam.conn.as_ref().map(|c| c.code.clone()).unwrap_or_default();
    let host = app.jam.is_host();
    let status = if !app.jam.welcomed {
        Some(crate::tr!("jam-connecting"))
    } else if app.jam.reconnecting {
        Some(crate::tr!("jam-reconnecting"))
    } else {
        None
    };
    settings_card(ui, |ui| {
        ui.add_space(16.0);
        dim(ui, if host { crate::tr!("jam-share-code") } else { crate::tr!("jam-you-joined") });
        ui.add_space(6.0);
        let spaced: String = code.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
        ui.label(RichText::new(spaced).font(theme::bold(40.0)).color(theme::text()));
        if let Some(s) = status {
            ui.horizontal(|ui| {
                super::widgets::loader(ui);
                dim(ui, s);
            });
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if pill(ui, crate::tr!("ui-copy-link"), Some(icon::LINK), true).clicked() {
                app.share_pending = Some(crate::jam::share_link(&code));
                app.toast(crate::tr!("status-link-copied"));
            }
            ui.add_space(8.0);
            if pill(ui, crate::tr!("jam-copy-code"), Some(icon::COPY), false).clicked() {
                app.share_pending = Some(code.clone());
                app.toast(crate::tr!("jam-code-copied"));
            }
        });
        ui.add_space(16.0);
    });

    section_label(ui, crate::tr!("settings-playback"), None);
    settings_card(ui, |ui| {
        if host {
            let (mut queue, mut on) = (app.jam.queue, app.jam.control);
            setting_row(ui, crate::tr!("jam-allow-add"), Some(crate::tr!("jam-allow-add-desc")), |ui| {
                if toggle(ui, &mut queue, crate::tr!("jam-allow-add")).changed() {
                    app.jam.set_control(on, queue);
                }
            });
            divider(ui);
            if app.jam.queue {
                guest_waiting_row(app, ui);
                divider(ui);
            }
            setting_row(ui, crate::tr!("jam-allow-control"), Some(crate::tr!("jam-allow-control-desc")), |ui| {
                if toggle(ui, &mut on, crate::tr!("jam-allow-control")).changed() {
                    app.jam.set_control(on, queue);
                }
            });
        } else {
            let desc = match (app.jam.queue, app.jam.control) {
                (true, true) => crate::tr!("jam-guest-can-do-both"),
                (true, false) => crate::tr!("jam-guest-can-add"),
                (false, true) => crate::tr!("jam-guest-can-control"),
                (false, false) => crate::tr!("jam-host-controls"),
            };
            setting_row(ui, crate::tr!("jam-follow-host"), Some(desc), |_| {});
        }
        divider(ui);
        let (title, desc, label) = if host {
            (crate::tr!("jam-end"), crate::tr!("jam-end-desc"), crate::tr!("jam-end-button"))
        } else {
            (crate::tr!("jam-leave"), crate::tr!("jam-leave-desc"), crate::tr!("jam-leave-button"))
        };
        setting_row(ui, title, Some(desc), |ui| {
            if pill(ui, label, Some(icon::LOG_OUT), false).clicked() {
                leave(app);
            }
        });
    });

    let n = app.jam.members.len();
    section_label(ui, crate::tr!("jam-people"), Some(&crate::tr!("jam-listening-count", count = n)));
    settings_card(ui, |ui| {
        ui.add_space(6.0);
        for m in &app.jam.members {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            let is_host = m.id == app.jam.host;
            icon_at(ui, pos2(rect.left() + 12.0, rect.center().y), if is_host { icon::CROWN } else { icon::HEADPHONES }, 17.0, if is_host { app.accent } else { theme::text_dim() });
            let you = if m.id == app.jam.you { " (you)" } else { "" };
            ui.painter().text(pos2(rect.left() + 34.0, rect.center().y), Align2::LEFT_CENTER, format!("{}{you}", m.name), theme::semibold(14.5), theme::text());
            if is_host {
                ui.painter().text(pos2(rect.right() - 4.0, rect.center().y), Align2::RIGHT_CENTER, crate::tr!("jam-host"), theme::regular(12.5), theme::text_dim());
            }
        }
        ui.add_space(6.0);
    });
}
