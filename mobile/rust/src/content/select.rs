//! Songs of a list picked to act on together: Select, a tap picks a row, and a bar with what
//! to do with the picks (`ui::Selection`, `pages::selection_bar`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{Content, LIBRARY_SONGS, LIKED_MUSIC, Outcome, queue_tracks};
use crate::backend::{Req, UnlikeVersions};
use crate::model::Track;
use crate::nav::{LibTab, Page};
use crate::play::Play;

#[derive(Default)]
pub(super) struct Selection {
    /// The page the picks belong to; on any other page there are none.
    page: Option<Page>,
    /// Row indices into that page's list.
    rows: BTreeSet<usize>,
}

/// What a selection's bar knows of it.
struct Picks {
    /// In the order on screen.
    tracks: Vec<Track>,
    /// Their rows in the page's list.
    rows: Vec<usize>,
    /// The rows on show, all of them when it isn't narrowed by find.
    shown: Vec<usize>,
    own: bool,
}

impl Content {
    /// The songs a page lists, and whether they're your own playlist's (`pages::selectable`).
    fn selectable(&self, page: &Page) -> Option<(&[Track], bool)> {
        match page {
            Page::Album(id) | Page::Playlist(id) => self.lists.get(id).map(|o| (o.c.tracks.as_slice(), self.logged_in && o.c.owned && !o.c.is_album)),
            Page::Library(LibTab::Songs) => self.lists.get(LIKED_MUSIC).map(|o| (o.c.tracks.as_slice(), false)),
            Page::Library(LibTab::Saved) => self.lists.get(LIBRARY_SONGS).map(|o| (o.c.tracks.as_slice(), false)),
            Page::Library(LibTab::History) => self.history.as_deref().map(|h| (h, false)),
            Page::Library(LibTab::Uploads) => self.uploads.as_deref().map(|u| (u, false)),
            Page::Library(LibTab::Downloads) => self.downloaded().map(|d| (d, false)),
            _ => None,
        }
    }

    fn picks(&self, page: &Page) -> Option<Picks> {
        let (tracks, own) = self.selectable(page)?;
        // With a list narrowed by find, "all" is what's on show.
        let shown = self.find.rows(page, tracks).unwrap_or_else(|| (0..tracks.len()).collect());
        let rows: Vec<usize> = shown.iter().copied().filter(|i| self.sel.rows.contains(i)).collect();
        Some(Picks { tracks: rows.iter().map(|&i| tracks[i].clone()).collect(), rows, shown, own })
    }

    fn selecting(&self, page: &Page) -> bool {
        self.sel.page.as_ref() == Some(page)
    }

    /// A new Uploads list. Picks are row numbers, so they go when the rows change
    /// (`App::set_uploads`).
    pub(super) fn set_uploads(&mut self, t: Vec<Track>) {
        let ids = |t: &[Track]| t.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        if self.selecting(&Page::Library(LibTab::Uploads)) && self.uploads.as_deref().map(ids) != Some(ids(&t)) {
            self.sel = Selection::default();
        }
        self.uploads = Some(t);
    }

    /// The list's Select, and while selecting, its picks and the bar's state; null where
    /// nothing can be picked.
    pub(super) fn select_view(&self, page: &Page) -> Value {
        if !self.selectable(page).is_some_and(|(t, _)| !t.is_empty()) {
            return Value::Null;
        }
        if !self.selecting(page) {
            return json!({ "on": false });
        }
        let Some(p) = self.picks(page) else { return Value::Null };
        let any = !p.tracks.is_empty();
        json!({
            "on": true,
            "rows": p.rows,
            "label": if any { crate::tr!("ui-selected-count", count = p.tracks.len()) } else { crate::tr!("ui-select-songs").to_owned() },
            "any": any,
            "all": any && p.tracks.len() == p.shown.len(),
            "allLiked": any && p.tracks.iter().all(|t| self.liked.contains(&t.id)),
            "own": p.own,
            "download": *page != Page::Library(LibTab::Downloads),
        })
    }

    /// The selection's acts; false when `kind` isn't one of them.
    pub(super) fn select_act(&mut self, kind: &str, v: &Value, play: &Play, out: &mut Outcome) -> anyhow::Result<bool> {
        let page = self.page.clone();
        match kind {
            // Select, and Done (`pages::select_pill`).
            "Select" => {
                let on = v.get("on").and_then(Value::as_bool).unwrap_or(true);
                self.sel = Selection { page: on.then_some(page), ..Selection::default() };
            }
            // A row tapped while selecting.
            "SelectRow" => {
                let row = v.get("row").and_then(Value::as_u64).unwrap_or(0) as usize;
                if !self.selecting(&page) {
                    self.sel = Selection { page: Some(page), ..Selection::default() };
                }
                if !self.sel.rows.remove(&row) {
                    self.sel.rows.insert(row);
                }
            }
            // Select all of what's on show, or none once it's all picked.
            "SelectAll" => {
                let Some(p) = self.picks(&page) else { return Ok(true) };
                let all = !p.tracks.is_empty() && p.tracks.len() == p.shown.len();
                self.sel = Selection { page: Some(page), rows: if all { BTreeSet::new() } else { p.shown.into_iter().collect() } };
            }
            // One of the bar's: the selection goes once it's done.
            "SelectionDo" => {
                let Some(p) = self.picks(&page).filter(|p| !p.tracks.is_empty()) else { return Ok(true) };
                self.sel = Selection::default();
                match super::str_of(v, "what")? {
                    "add" => *out = self.act(&json!({ "type": "AddToPlaylist", "tracks": p.tracks }).to_string(), play)?,
                    "remove" => {
                        if let Page::Playlist(id) = &page
                            && p.own
                        {
                            *out = self.act(&json!({ "type": "RemoveFromPlaylist", "playlist": id, "rows": p.rows }).to_string(), play)?;
                        }
                    }
                    "like" => {
                        let like = !p.tracks.iter().all(|t| self.liked.contains(&t.id));
                        self.set_many_likes(p.tracks, like, play);
                    }
                    "queue" => queue_tracks(play, p.tracks, false),
                    "download" => self.backend.request(Req::DownloadMany { target: None, title: String::new(), tracks: Some(p.tracks), confirmed: false, kept: None }),
                    _ => {}
                }
            }
            _ => return Ok(false),
        }
        self.changed();
        Ok(true)
    }

    /// Like or unlike the songs picked, those not that way already (`actions::set_many_likes`).
    fn set_many_likes(&mut self, tracks: Vec<Track>, like: bool, play: &Play) {
        if !self.logged_in {
            self.toast(crate::tr!("status-sign-in-like"));
            return;
        }
        // Liking songs whose unlike waits: those stay liked, so it doesn't go.
        if like && tracks.iter().any(|t| self.unliking_soon(&t.id)) {
            self.undo(play);
        }
        let tracks: Vec<Track> = tracks.into_iter().filter(|t| self.liked.contains(&t.id) != like).collect();
        if tracks.is_empty() {
            return;
        }
        let stand_ins = tracks.iter().filter(|_| !like).filter_map(|t| Some((t.id.clone(), t.stands_for.clone()?))).collect();
        let versions = UnlikeVersions { stand_ins, ..Default::default() };
        let send = Req::LikeMany { video_ids: tracks.iter().map(|t| t.id.clone()).collect(), like, versions };
        if !like {
            return self.unlike_soon(tracks, send);
        }
        self.set_liked(&tracks, true);
        if tracks.len() > 10 {
            self.toast(crate::tr!("status-liking", count = tracks.len()));
        }
        self.backend.request(send);
    }
}
