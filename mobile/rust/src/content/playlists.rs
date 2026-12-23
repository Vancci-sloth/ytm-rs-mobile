//! Your playlists as the desktop keeps them (`collections.rs`, `dialogs.rs`): Add to
//! playlist's ticks go to YouTube Music on Done, and the questions its adds raise come one
//! by one; a playlist made here is in Library and Add to playlist at once; one can be
//! hidden from Library › Playlists (the desktop hides it from its sidebar, which a phone
//! hasn't got) and shown again from there; someone else's can be saved to the library;
//! and a playlist left partway offers Resume.

use std::time::Instant;

use serde_json::{Value, json};

use super::{Content, Dialog, Undo, item, items, str_of};
use crate::backend::Req;
use crate::lists::{DoneAdds, Taken};
use crate::model::{Card, Target, Track};
use crate::nav::{LibTab, Page};
use crate::play::Play;

/// Where the playlists hidden from Library › Playlists are kept: the desktop's key for the
/// ones hidden from its sidebar.
const HIDDEN: &str = "hidden_playlists";

/// The playlists hidden from Library › Playlists, by id (`App::hidden`).
fn hidden_playlists() -> Vec<String> {
    crate::settings::get(HIDDEN).and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

#[derive(Default)]
pub(super) struct State {
    /// What Add to playlist's Done sent, and the questions its adds raised (`App::done_adds`).
    pub(super) done_adds: DoneAdds<Dialog>,
    /// Playlists made here lately, listed until the library has them (`App::made_playlists`).
    pub(super) made: Vec<(Card, Instant)>,
}

impl Content {
    /// This file's acts; false when `kind` isn't one of them.
    pub(super) fn playlists_act(&mut self, kind: &str, v: &Value, play: &Play) -> anyhow::Result<bool> {
        match kind {
            // Add to playlist's Done: what was ticked and unticked goes (`dialogs::Ticks`).
            "PickPlaylistDone" => {
                let Some(Dialog::PickPlaylist { tracks, ticks }) = self.dialog.take() else { return Ok(true) };
                let (added, removed) = ticks.diff();
                self.commit_playlist_picks(&tracks, added, removed, play);
            }
            // A playlist's menu: out of Library › Playlists, or back in it.
            "HidePlaylist" => {
                let id = str_of(v, "id")?.to_owned();
                let hide = v.get("hide").and_then(Value::as_bool).unwrap_or(true);
                let mut hidden = hidden_playlists();
                hidden.retain(|h| *h != id);
                if hide {
                    hidden.push(id);
                }
                crate::settings::put(HIDDEN, serde_json::to_string(&hidden).unwrap_or_default());
                if hide {
                    self.toast(crate::tr!("status-hidden-from-library-android"));
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Done's changes to YouTube Music: the playlists ticked get the songs, and with one song,
    /// those unticked lose it (`collections::commit_playlist_picks`).
    fn commit_playlist_picks(&mut self, tracks: &[Track], added: Vec<String>, removed: Vec<String>, play: &Play) {
        if added.is_empty() && removed.is_empty() {
            return;
        }
        // A single removal with no additions keeps its Undo toast.
        if added.is_empty() && removed.len() == 1 {
            if let Some(id) = removed.into_iter().next() {
                self.untick(id, &tracks[0]);
            }
            return;
        }
        for id in &added {
            if tracks.len() == 1 && self.removal_pending(id, &tracks[0].id) {
                self.undo(play);
            } else {
                self.mine.done_adds.sent(id, tracks);
                self.add_to_playlist(id.clone(), tracks, crate::ytm::Duplicates::Ask, true);
            }
        }
        for id in &removed {
            let taken = self.take_track_from_playlist(id, &tracks[0]);
            self.backend.request(Req::RemoveFromPlaylist { items: items(&taken), playlist_id: id.clone() });
        }
        self.toast(match (added.len(), removed.len()) {
            (a, 0) => crate::tr!("status-added-playlists", count = a),
            (0, r) => crate::tr!("status-removed-playlists", count = r),
            _ => crate::tr!("status-playlists-updated").to_owned(),
        });
    }

    /// `track` out of playlist `id` here, shown removed until YouTube Music lists it gone:
    /// the rows taken (one standing for it when the playlist isn't kept whole).
    pub(super) fn take_track_from_playlist(&mut self, id: &str, track: &Track) -> Vec<Taken> {
        let whole = self.lists.get(id).is_some_and(|o| o.complete);
        let taken = match self.lists.collection_mut(id).filter(|_| whole) {
            Some(c) => {
                let rows: Vec<usize> = (0..c.tracks.len()).filter(|&i| c.tracks[i].id == track.id).collect();
                let taken = crate::lists::taken(c, &rows);
                c.remove_rows(&rows);
                taken
            }
            None => Vec::new(),
        };
        let taken = if taken.is_empty() { vec![Taken::song(track.clone())] } else { taken };
        // Picks are rows: the playlist's go with them.
        if self.page_list() == Some(id) {
            self.sel = super::select::Selection::default();
        }
        self.lists.edits.remove(id, &items(&taken));
        taken
    }

    /// Song `video_id` coming out of playlist `id` waits on its Undo (`undo::removal_pending`).
    pub(super) fn removal_pending(&self, id: &str, video_id: &str) -> bool {
        matches!(&self.undo, Some(Undo::Removal { id: p, rows }) if p == id && rows.iter().any(|r| r.track.id == video_id))
    }

    /// A playlist made here, in Library › Playlists and Add to playlist at once: the library
    /// asked for after can come back without it (`Resp::PlaylistCreated`).
    pub(super) fn playlist_made(&mut self, id: &str, title: String) {
        let card = Card { title, subtitle: String::new(), thumbs: Vec::new(), target: Target::Playlist(id.to_owned()), round: false, links: Vec::new(), album: None };
        self.mine.made.push((card, Instant::now()));
        if let Some(l) = self.library.as_mut() {
            crate::lists::keep_made(&mut l.playlists, &mut self.mine.made);
        }
    }

    /// Hide from Library, or Show in Library, for a playlist in it (`widgets::card_menu`).
    pub(super) fn hide_item(&self, id: &str) -> Option<Value> {
        let hidden = hidden_playlists().iter().any(|h| h == id);
        let listed = self.library.as_ref().is_some_and(|l| l.playlists.iter().any(|c| matches!(&c.target, Target::Playlist(p) if p == id)));
        (listed || hidden).then(|| {
            let label = if hidden { crate::tr!("widget-show-in-library-android") } else { crate::tr!("widget-hide-from-library-android") };
            item(None, label, json!({ "type": "HidePlaylist", "id": id, "hide": !hidden }))
        })
    }

    /// What the pages show of this file: Library › Playlists without the ones hidden from
    /// it, which follow in a list of their own to show again; a playlist's Resume, and
    /// whether it's hidden, for its More menu.
    pub(super) fn playlists_view(&self, page: &Page, body: &mut Value, play: &Play) {
        // Nothing shown yet: it stays nothing.
        if !body.is_object() {
            return;
        }
        match page {
            Page::Library(LibTab::Playlists) => {
                let hidden = hidden_playlists();
                if hidden.is_empty() {
                    return;
                }
                let Some(cards) = body.get_mut("cards").and_then(Value::as_array_mut) else { return };
                let is_hidden = |c: &Value| c["target"]["Playlist"].as_str().is_some_and(|id| hidden.iter().any(|h| h == id));
                let (out, shown): (Vec<Value>, Vec<Value>) = std::mem::take(cards).into_iter().partition(is_hidden);
                *cards = shown;
                if !out.is_empty() {
                    body["hidden"] = json!({ "label": crate::tr!("nav-hidden-playlists-android", count = out.len()), "cards": out });
                }
            }
            Page::Playlist(id) => {
                let Some(o) = self.lists.get(id).filter(|o| !o.c.is_album) else { return };
                // Played partway and left for something else: on from the song it got to,
                // not from its first, which is Play's (`pages::collection`). Not while it's
                // what plays.
                let playing = play.source().is_some_and(|s| s == Target::Playlist(id.clone())) && !play.read(|p| p.queue.plays_elsewhere());
                if !playing
                    && let Some(at) = play.left_at(id)
                    && let Some(i) = o.c.tracks.iter().position(|t| t.id == at).filter(|&i| i > 0)
                {
                    body["resume"] = json!({ "label": crate::tr!("ui-resume"), "from": crate::tr!("ui-resume-from", title = o.c.tracks[i].title.as_str()), "index": i });
                }
                if let Some(hide) = self.hide_item(id) {
                    body["hide"] = hide;
                }
                // Someone else's playlist, signed in: Save to library, or Remove from library
                // (`pages::collection`). Liked Music and Episodes for later are the account's own.
                if self.logged_in && !o.c.owned && !matches!(id.as_str(), "LM" | "SE") {
                    let saved = self.library.as_ref().is_some_and(|l| l.playlists.iter().any(|c| matches!(&c.target, Target::Playlist(p) if p == id)));
                    body["save"] = json!({
                        "saved": saved,
                        "label": if saved { crate::tr!("ui-remove-library") } else { crate::tr!("ui-save-library") },
                        "act": { "type": "SaveToLibrary", "target": Target::Playlist(id.clone()), "save": !saved },
                    });
                }
            }
            _ => {}
        }
    }
}
