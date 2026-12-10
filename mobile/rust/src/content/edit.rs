//! A playlist of your own changed from its More menu, as the desktop does it
//! (`ui::dialogs`, `Action::EditPlaylist` and `Action::Collaborate`): Edit playlist with
//! its name, description, visibility and picture, and Collaborate with its switches, its
//! invite link and who has joined; and a row dragged to another place in it
//! (`Action::PlaylistMove`).

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Content, Dialog, Outcome, str_of};
use crate::backend::{CoverChange, Req};
use crate::nav::Page;
use crate::ytm::{CollabChange, Collaboration};

/// What Save does to Edit playlist's picture: a picture picked (as YouTube Music takes it,
/// a square JPEG, and the same in a file the app shows), or back to YouTube Music's own.
pub(super) enum NewCover {
    Picked { jpeg: Vec<u8>, file: PathBuf },
    Removed,
}

impl Drop for NewCover {
    fn drop(&mut self) {
        if let NewCover::Picked { file, .. } = self {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// Pictures picked so far: each gets a file of its own, so the one shown is never a
/// picture picked before it (the desktop's `PICKS`).
static PICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Content {
    /// The playlist on the page, if it's one of yours that can change (`pages.rs`, `own`).
    fn own_playlist(&self) -> Option<&crate::backend::Collection> {
        let Page::Playlist(id) = &self.page else { return None };
        let o = self.lists.get(id)?;
        (self.logged_in && !matches!(id.as_str(), "LM" | "SE") && o.c.owned && !o.c.is_album).then_some(&o.c)
    }

    /// A row of your own playlist moved, here at once and then on YouTube Music.
    fn playlist_move(&mut self, from: usize, gap: usize, id: &str) {
        let Some(list) = self.own_playlist().map(|c| c.id.clone()) else { return };
        // A load that started during the drag would answer with the old order.
        if self.lists.loading(&list) {
            return self.toast(crate::tr!("status-playlist-loading"));
        }
        // A removal waiting on its Undo goes first: the row numbers are of the list without it.
        if matches!(&self.undo, Some(super::Undo::Removal { id, .. }) if *id == list) {
            self.settle();
        }
        let Some(c) = self.lists.collection_mut(&list).filter(|c| c.tracks.get(from).is_some_and(|t| t.id == id)) else { return };
        match c.move_row(from, gap) {
            Some((set_id, before)) => {
                // Picked rows go by number.
                self.sel = Default::default();
                let move_id = self.lists.move_sent(&list);
                self.backend.request(Req::MoveInPlaylist { playlist_id: list, move_id, set_id, before });
            }
            None => self.toast(crate::tr!("status-playlist-reload")),
        }
    }

    /// YouTube Music's answer to a move: refused, the list loads again as it has it.
    pub(super) fn playlist_moved(&mut self, id: &str, move_id: u64, ok: bool) {
        // Not for moves of an account or channel left since.
        if !ok && self.lists.awaiting_move(id, move_id) {
            self.toast(crate::tr!("status-playlist-move-failed"));
        }
        if let Some(s) = self.lists.move_answered(id, move_id, ok) {
            self.start_load(s);
        }
        self.changed();
    }

    /// The playlist's More menu: Edit and Collaborate open their dialogs.
    pub(super) fn edit_act(&mut self, kind: &str, v: &Value, out: &mut Outcome) -> anyhow::Result<bool> {
        match kind {
            // A row let go at `gap` (0 is above the first), counted in the list as it was.
            "PlaylistMove" => {
                let n = |k: &str| v.get(k).and_then(Value::as_u64).map(|n| n as usize);
                let (Some(from), Some(gap)) = (n("from"), n("gap")) else { return Ok(true) };
                self.playlist_move(from, gap, str_of(v, "id")?);
            }
            "EditPlaylist" => {
                if let Some(c) = self.own_playlist() {
                    self.dialog = Some(Dialog::EditPlaylist {
                        id: c.id.clone(),
                        title: c.title.clone(),
                        description: c.description.clone().unwrap_or_default(),
                        thumbs: c.thumbs.clone(),
                        cover: None,
                    });
                }
            }
            // A picture from the system's picker: made into YouTube Music's square JPEG.
            "CoverPicked" => {
                let path = file_path(str_of(v, "uri")?);
                let made = std::fs::read(&path).map_err(anyhow::Error::from).and_then(|b| crate::art::playlist_cover(&b));
                // The picker's copy of it, which nothing else needs.
                let _ = std::fs::remove_file(&path);
                match made {
                    Ok(jpeg) => {
                        let n = PICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let file = crate::data_dir().join(format!("playlist-cover-{n}.jpg"));
                        std::fs::write(&file, &jpeg)?;
                        match &mut self.dialog {
                            Some(Dialog::EditPlaylist { cover, .. }) => *cover = Some(NewCover::Picked { jpeg, file }),
                            _ => {
                                let _ = std::fs::remove_file(&file);
                            }
                        }
                    }
                    Err(e) => {
                        log::warn!("playlist picture: {e:#}");
                        self.toast(crate::tr!("status-picture-unreadable"));
                    }
                }
            }
            "RemoveCover" => {
                if let Some(Dialog::EditPlaylist { cover, .. }) = &mut self.dialog {
                    *cover = Some(NewCover::Removed);
                }
            }
            // Save: the name (never empty), the description, the visibility if one was
            // picked, and the picture if it changed.
            "SaveEdit" => {
                let title = str_of(v, "title")?.trim().to_owned();
                if title.is_empty() {
                    return Ok(true);
                }
                let description = str_of(v, "description")?.to_owned();
                let privacy = v.get("privacy").and_then(Value::as_str).filter(|p| ["PRIVATE", "UNLISTED", "PUBLIC"].contains(p)).map(str::to_owned);
                if let Some(Dialog::EditPlaylist { id, cover, .. }) = self.dialog.take() {
                    let cover = cover.as_ref().map(|c| match c {
                        NewCover::Picked { jpeg, .. } => CoverChange::Set(jpeg.clone()),
                        NewCover::Removed => CoverChange::Remove,
                    });
                    self.backend.request(Req::EditPlaylist { id, title, description, privacy, cover });
                }
            }
            "Collaborate" => {
                if let Some(id) = self.own_playlist().map(|c| c.id.clone()) {
                    self.backend.request(Req::Collaboration(id.clone()));
                    self.dialog = Some(Dialog::Collaborate { id, info: None, busy: true, confirm_off: false });
                }
            }
            // A switch: Collaborate off is asked first (it removes the collaborators).
            "CollabSet" | "CollabAllowNew" | "CollabTurnOff" => {
                let on = v.get("on").and_then(Value::as_bool).unwrap_or(false);
                let Some(Dialog::Collaborate { info: Some(c), busy, confirm_off, .. }) = &mut self.dialog else { return Ok(true) };
                if *busy {
                    return Ok(true);
                }
                let change = match kind {
                    "CollabSet" if !on => {
                        *confirm_off = true;
                        None
                    }
                    "CollabSet" => Some(CollabChange::Collaborate(true)),
                    "CollabAllowNew" => Some(CollabChange::AllowNew(on)),
                    _ => {
                        *confirm_off = false;
                        on.then_some(CollabChange::Collaborate(false))
                    }
                };
                if let Some(change) = change {
                    *busy = true;
                    self.backend.request(Req::SetCollaboration { info: c.clone(), change });
                }
            }
            "CopyInvite" => {
                if let Some(Dialog::Collaborate { info: Some(c), .. }) = &self.dialog
                    && let Some(link) = c.invite_link.clone().filter(|_| c.allow_new)
                {
                    out.copy = Some(link);
                    self.toast(crate::tr!("dialog-invite-copied"));
                }
            }
            _ => return Ok(false),
        }
        self.changed();
        Ok(true)
    }

    /// A playlist's collaboration, as it loaded or changed.
    pub(super) fn on_collaboration(&mut self, c: Collaboration) {
        if let Some(Dialog::Collaborate { id, info, busy, .. }) = &mut self.dialog
            && *id == c.playlist_id
        {
            *info = Some(c);
            *busy = false;
            self.changed();
        }
    }

    /// A request failed: Collaborate stops waiting for it, and closes if it never loaded.
    pub(super) fn collaboration_failed(&mut self) {
        if let Some(Dialog::Collaborate { info, busy, .. }) = &mut self.dialog {
            *busy = false;
            if info.is_none() {
                self.dialog = None;
            }
        }
    }
}

/// Edit playlist as JSON for the app: `{kind: "EditPlaylist", title, description, thumbs,
/// picked, removed}`; `picked` is the picture picked, a `file://` URL.
pub(super) fn edit_view(title: &str, description: &str, thumbs: &[crate::model::Thumb], cover: Option<&NewCover>) -> Value {
    let picked = match cover {
        Some(NewCover::Picked { file, .. }) => url::Url::from_file_path(file).ok().map(String::from),
        _ => None,
    };
    json!({
        "kind": "EditPlaylist",
        "title": title,
        "description": description,
        "thumbs": thumbs,
        "picked": picked,
        "removed": matches!(cover, Some(NewCover::Removed)),
    })
}

/// Collaborate as JSON for the app: `{kind: "Collaborate", loading}` until it loads, then
/// `{busy, confirmOff, on, allowNew, allowDesc, invite, collaborators}`.
pub(super) fn collaborate_view(info: Option<&Collaboration>, busy: bool, confirm_off: bool) -> Value {
    let Some(c) = info else { return json!({ "kind": "Collaborate", "loading": true }) };
    let allow_desc = if c.private && !c.on { crate::tr!("dialog-collaboration-allow-private") } else { crate::tr!("dialog-collaboration-allow") };
    json!({
        "kind": "Collaborate",
        "loading": false,
        "busy": busy,
        "confirmOff": confirm_off,
        "on": c.on,
        "allowNew": c.allow_new,
        "allowDesc": allow_desc,
        "invite": c.invite_link.is_some() && c.allow_new,
        "collaborators": c.collaborators,
    })
}

/// The picker's `file://` URL as a path (a plain path stays as it is).
pub(super) fn file_path(uri: &str) -> PathBuf {
    url::Url::parse(uri).ok().filter(|u| u.scheme() == "file").and_then(|u| u.to_file_path().ok()).unwrap_or_else(|| PathBuf::from(uri))
}
