//! Up next as the desktop's queue (`shell::queue_list`, `ui::actions`): what it's playing
//! from, a queued song moved to play next or taken out, the queue cleared, and the Undo
//! that puts it back.

use serde_json::{Value, json};

use super::{Content, Undo};
use crate::lists::{LIBRARY_SONGS, LIKED_MUSIC};
use crate::model::Target;
use crate::nav::{LibTab, Page};
use crate::play::Play;
use crate::player::jam::Order;
use crate::player::queue::QueueList;

impl Content {
    /// The song list this page shows, for a tap on the song playing to pause it or play it
    /// again from here (`actions::page_queue_list`). `None`: not a list.
    pub(super) fn page_queue_list(&self) -> Option<QueueList> {
        match &self.page {
            Page::Library(LibTab::History) => Some(QueueList::History),
            Page::Library(LibTab::Uploads) => Some(QueueList::Uploads),
            Page::Library(LibTab::Downloads) => Some(self.downloads_list()),
            _ => self.page_source().as_ref().and_then(QueueList::of),
        }
    }

    /// A tap on the song playing, in this page's list, plays it again from here and the
    /// queue becomes this list, rather than pausing it: the queue plays from somewhere else
    /// (`actions::click_replays`).
    pub(super) fn tap_replays(&self, play: &Play) -> bool {
        let elsewhere = play.with(|p| p.queue.plays_elsewhere());
        !crate::player::queue::pauses_in(self.page_queue_list().as_ref(), play.list().as_ref(), elsewhere)
    }

    /// A song in the queue, `i`, to play next (`Action::QueueNext`).
    pub(super) fn queue_next(&mut self, i: usize, play: &Play) {
        if play.jam_guest() {
            return self.toast(crate::tr!("jam-host-only-queue"));
        }
        play.with_room(|p, s| {
            let next = p.queue.index.map_or(0, |c| c + 1);
            if p.queue.move_track(i, next) {
                // The host's own order, which By listener would undo.
                s.order = Order::Added;
                p.prefetch_next();
            }
        });
        self.toast(crate::tr!("status-playing-next"));
    }

    /// A queued song dragged to another place (`Action::QueueMove`): `gap` is where it
    /// goes, 0 above the first, counted in the queue as it was.
    pub(super) fn queue_move(&mut self, from: usize, gap: usize, id: &str, play: &Play) {
        if play.jam_guest() {
            return self.toast(crate::tr!("jam-host-only-queue"));
        }
        play.with_room(|p, s| {
            let same_row = p.queue.entries.get(from).is_some_and(|e| e.track.id == id);
            if same_row && p.queue.move_track(from, gap) {
                // The host's own order, which By listener would undo.
                s.order = Order::Added;
                p.prefetch_next();
            }
        });
    }

    /// A song out of the queue, `i`, with an Undo (`Action::QueueRemove`).
    pub(super) fn queue_remove(&mut self, i: usize, play: &Play) {
        if play.jam_guest() {
            return self.toast(crate::tr!("jam-host-only-queue"));
        }
        if let Some(saved) = play.with(|p| {
            let saved = p.queue.remove(i);
            p.prefetch_next();
            saved
        }) {
            self.toast_undo(crate::tr!("status-removed-queue"), Undo::Queue(saved));
        }
    }

    /// All of the queue but the song playing, with an Undo (`Action::QueueClear`).
    pub(super) fn queue_clear(&mut self, play: &Play) {
        if play.jam_guest() {
            return self.toast(crate::tr!("jam-host-only-queue"));
        }
        if let Some(saved) = play.with(|p| p.queue.clear()) {
            self.toast_undo(crate::tr!("status-cleared-queue"), Undo::Queue(saved));
        }
    }

    /// Picking songs out of Up next to act on together (`shell::pick_bar`): Select and
    /// Done, a row picked, all or none, and what the picks are for. False when `kind`
    /// isn't one of them.
    pub(super) fn queue_pick_act(&mut self, kind: &str, v: &Value, play: &Play) -> anyhow::Result<bool> {
        match kind {
            "QueueSelect" => {
                let on = v.get("on").and_then(Value::as_bool).unwrap_or(true);
                play.with(|p| if on { p.queue.sel.start() } else { p.queue.sel.clear() });
            }
            // A tap while picking: the playing row picks like the rest.
            "QueuePick" => {
                let row = v.get("row").and_then(Value::as_u64).unwrap_or(0) as usize;
                play.with(|p| {
                    if row < p.queue.entries.len() {
                        p.queue.sel.pick(row, false);
                    }
                });
            }
            "QueuePickAll" => play.with(|p| {
                let n = p.queue.entries.len();
                p.queue.sel.pick_all(n);
            }),
            "QueuePicksDo" => {
                let (rows, tracks) = play.with(|p| {
                    let rows: Vec<usize> = p.queue.sel.rows.iter().copied().collect();
                    let tracks: Vec<crate::model::Track> = rows.iter().filter_map(|&i| p.queue.entries.get(i)).map(|e| e.track.clone()).collect();
                    (rows, tracks)
                });
                if rows.is_empty() {
                    return Ok(true);
                }
                match super::str_of(v, "what")? {
                    // The picks in queue order, into a playlist of yours. Signed out, that
                    // only asks to sign in, so they stay picked.
                    "add" => {
                        if self.logged_in {
                            play.with(|p| p.queue.sel.clear());
                        }
                        self.act(&json!({ "type": "AddToPlaylist", "tracks": tracks }).to_string(), play)?;
                    }
                    "remove" => {
                        if play.jam_guest() {
                            self.toast(crate::tr!("jam-host-only-queue"));
                            return Ok(true);
                        }
                        let saved = play.with(|p| {
                            p.queue.sel.clear();
                            let saved = p.queue.remove_many(&rows);
                            p.prefetch_next();
                            saved
                        });
                        if let Some(saved) = saved {
                            self.toast_undo(crate::tr!("status-removed-queue"), Undo::Queue(saved));
                        }
                    }
                    _ => {}
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The Undo of either: the queue as it was, unless it changed meanwhile.
    pub(super) fn queue_back(&mut self, saved: crate::player::queue::Saved, play: &Play) {
        if play.jam_guest() {
            return self.toast(crate::tr!("jam-host-only-queue"));
        }
        let source = play.source();
        let lists = &self.lists;
        let back = play.with_room(|p, s| {
            let go_on = p.queue.restore(saved, |id| matches!(&source, Some(Target::Playlist(l)) if l == id))?;
            // Its load ended meanwhile: nothing more comes.
            if p.queue.fill.as_ref().is_some_and(|f| !lists.loading(&f.id)) {
                p.queue.fill = None;
            }
            p.jam_queue_came_back(s);
            if go_on {
                p.next();
            } else {
                p.prefetch_next();
            }
            Some(())
        });
        if back.is_none() {
            self.toast(crate::tr!("status-queue-changed"));
        }
    }

    /// "Playing from playlist" and its name, which opens it (`App::playing_from`), as JSON
    /// `{label, name, target}`, or null.
    pub(crate) fn playing_from(&self, play: &Play) -> Value {
        let Some(source) = play.source() else { return Value::Null };
        let (elsewhere, current) = play.with(|p| (p.queue.plays_elsewhere(), p.current().cloned()));
        if elsewhere {
            return Value::Null;
        }
        let opened = |id: &str| self.lists.get(id).map(|o| o.c.title.clone());
        let (label, name) = match &source {
            Target::Playlist(id) if id == LIKED_MUSIC => (crate::tr!("player-playing-playlist"), Some(crate::tr!("nav-liked-songs").to_owned())),
            Target::Playlist(id) if id == LIBRARY_SONGS => (crate::tr!("player-playing-playlist"), Some(crate::tr!("nav-songs").to_owned())),
            Target::Playlist(id) => {
                // Kept while it plays; the library's list has the name if it went anyway.
                let library = || {
                    let list = self.library.as_ref().map(|l| l.playlists.as_slice()).or(self.playlists_cache.as_deref()).unwrap_or_default();
                    list.iter().find(|c| matches!(&c.target, Target::Playlist(p) if p == id)).map(|c| c.title.clone())
                };
                let show = self.lists.get(id).is_some_and(|o| o.c.is_show());
                (if show { crate::tr!("player-playing-podcast") } else { crate::tr!("player-playing-playlist") }, opened(id).or_else(library))
            }
            Target::Album(id) => {
                let from_song = || current.as_ref()?.album.as_ref().filter(|a| a.id.as_deref() == Some(id.as_str())).map(|a| a.name.clone());
                (crate::tr!("player-playing-album"), opened(id).or_else(from_song))
            }
            Target::Artist(id) => {
                let from_song = || current.as_ref()?.artists.iter().find(|a| a.id.as_deref() == Some(id.as_str())).map(|a| a.name.clone());
                (crate::tr!("player-playing-artist"), self.artist.as_ref().filter(|a| &a.id == id).map(|a| a.name.clone()).or_else(from_song))
            }
            Target::Song(_) => return Value::Null,
        };
        match name.filter(|n| !n.trim().is_empty()) {
            // Liked Music is Library › Songs, where it was played from.
            Some(name) => json!({ "label": label, "name": name, "target": source, "liked": matches!(&source, Target::Playlist(id) if id == LIKED_MUSIC) }),
            None => Value::Null,
        }
    }
}
