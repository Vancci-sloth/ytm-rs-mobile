//! Up next as the desktop's queue (`shell::queue_list`, `ui::actions`): what it's playing
//! from, a queued song moved to play next or taken out, the queue cleared, and the Undo
//! that puts it back.

use serde_json::{Value, json};

use super::{Content, Undo};
use crate::lists::{LIBRARY_SONGS, LIKED_MUSIC};
use crate::model::Target;
use crate::play::Play;
use crate::player::jam::Order;

impl Content {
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
