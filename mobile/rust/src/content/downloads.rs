//! Downloads, as the desktop's pages show them: Library › Downloads with the runs under
//! way and the kept playlists to play offline (`pages.rs`, `offline_playlists.rs`), an
//! album's or playlist's Download and Keep downloaded (`collections.rs`), the question
//! before a large download (`dialogs.rs`), and the toasts as songs land
//! (`responses.rs`). The downloading itself is the desktop's (`backend.rs`,
//! `downloads.rs`).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crossbeam_channel::{Receiver, TryRecvError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Content, item, row};
use crate::backend::{DownloadRun, KeptDownload, Req};
use crate::lists::LIKED_MUSIC;
use crate::model::{Target, Thumb, Track};
use crate::nav::{LibTab, Page};
use crate::play::Play;

/// Where the kept playlists' last copies are (`offline_playlists::FILE`).
const FILE: &str = "offline-playlists.json";

/// The last complete copies of the playlists kept downloaded, by sign-in and channel
/// (`offline_playlists::Snapshots`).
#[derive(Clone, Default, Serialize, Deserialize)]
struct Snapshots {
    login: String,
    channels: BTreeMap<String, BTreeMap<String, Playlist>>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Playlist {
    title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    author: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    thumbs: Vec<Thumb>,
    tracks: Vec<Track>,
}

impl Snapshots {
    fn load(dir: &Path, scope: Option<&(String, String)>) -> Self {
        let Some((login, _)) = scope else { return Self::default() };
        std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .filter(|s| &s.login == login)
            .unwrap_or_else(|| Self { login: login.clone(), ..Self::default() })
    }

    /// The whole file replaced off this thread; a write started later always wins.
    fn store(&self, dir: &Path) {
        static STARTED: AtomicU64 = AtomicU64::new(0);
        static WRITTEN: Mutex<u64> = Mutex::new(0);
        let path = dir.join(FILE);
        let copy = self.clone();
        let serial = STARTED.fetch_add(1, Ordering::Relaxed) + 1;
        std::thread::spawn(move || {
            let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
            if *written > serial {
                return;
            }
            *written = serial;
            if copy.channels.is_empty() {
                if let Err(e) = std::fs::remove_file(&path)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    log::warn!("couldn't remove offline playlist snapshots: {e}");
                }
                return;
            }
            let tmp = path.with_extension("json.tmp");
            let result = serde_json::to_vec(&copy).map_err(std::io::Error::other).and_then(|bytes| std::fs::write(&tmp, bytes)).and_then(|()| std::fs::rename(&tmp, &path));
            if let Err(e) = result {
                log::warn!("couldn't save offline playlist snapshots: {e}");
            }
        });
    }

    fn for_scope(&self, scope: &(String, String)) -> Option<&BTreeMap<String, Playlist>> {
        (self.login == scope.0).then(|| self.channels.get(&scope.1)).flatten()
    }
}

/// A large download asked about first (`dialogs::DownloadConfirmation`).
struct Confirmation {
    target: Option<Target>,
    title: String,
    tracks: Vec<Track>,
    count: usize,
    kept: bool,
    /// A download asked for by hand waits on this answer too, whatever Keep downloaded says.
    manual: bool,
}

impl Confirmation {
    fn kept_id(&self) -> Option<&str> {
        match &self.target {
            Some(Target::Playlist(id)) if self.kept => Some(id),
            _ => None,
        }
    }
}

/// Library › Downloads' own playlist, made of every song downloaded, as the list open
/// there (`Downloads::open`): no playlist of the account has this id.
pub(super) const ALL_DOWNLOADS: &str = "downloads";

/// A kept playlist's Play, waiting for its files to be looked at (`PendingPlay`).
struct PendingPlay {
    generation: u64,
    allow_song: bool,
    clean: bool,
    ready: Receiver<crate::downloads::CheckedPlaylist>,
}

#[derive(Default)]
pub(super) struct Downloads {
    /// The runs under way (`App::download_runs`).
    runs: Vec<DownloadRun>,
    /// Library › Downloads as last read, and how many saves it has seen (`downloads_seen`).
    list: Option<Vec<Track>>,
    seen: usize,
    /// Settings › Downloads › Download liked songs.
    liked: bool,
    /// The other playlists kept downloaded, turned on and not checked yet, their checks
    /// under way, songs that came meanwhile, and the songs that failed this session.
    kept: Vec<String>,
    asking: HashSet<String>,
    pending: HashMap<String, KeptDownload>,
    followup: HashMap<String, Vec<Track>>,
    failed: HashSet<String>,
    confirmations: VecDeque<Confirmation>,
    snapshots: Snapshots,
    scope: Option<(String, String)>,
    /// The list open in Library › Downloads (a kept playlist, or `ALL_DOWNLOADS`), and a
    /// kept playlist's Play waiting.
    open: Option<String>,
    play_pending: Option<PendingPlay>,
}

impl Downloads {
    /// As last launch left them (`mod.rs`, `download_liked`, `kept_downloaded`).
    pub(super) fn new(backend: &crate::backend::Backend) -> Self {
        let scope = backend.playlist_cache_scope();
        Self {
            liked: crate::settings::flag("download_liked", false),
            kept: crate::settings::get("kept_downloaded").and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default(),
            snapshots: Snapshots::load(backend.data_dir(), scope.as_ref()),
            scope,
            ..Self::default()
        }
    }

    fn store(&self) {
        crate::settings::put_flag("download_liked", self.liked);
        crate::settings::put("kept_downloaded", serde_json::to_string(&self.kept).unwrap_or_default());
    }

    fn push(&mut self, prompt: Confirmation) {
        if matches!(prompt.target, Some(Target::Playlist(_)))
            && let Some(queued) = self.confirmations.iter_mut().find(|p| p.target == prompt.target)
        {
            // A download by hand covers the whole playlist; a kept check can be for new songs only.
            if !queued.manual && prompt.manual {
                *queued = Confirmation { kept: queued.kept || prompt.kept, ..prompt };
            } else {
                queued.kept |= prompt.kept;
            }
        } else {
            self.confirmations.push_back(prompt);
        }
    }

    fn confirming_kept(&self, id: &str) -> bool {
        self.confirmations.iter().any(|p| p.kept_id() == Some(id))
    }

    fn cancel_kept_confirmation(&mut self, id: &str) {
        self.confirmations.retain_mut(|p| {
            if p.kept_id() == Some(id) {
                p.kept = false;
            }
            p.kept || p.manual
        });
    }
}

/// What a finished download of many songs did (`download_summary`). A selection has no title.
fn summary(r: &DownloadRun, title: &str) -> String {
    let name = if title.is_empty() { String::new() } else { format!(" {}", crate::tr!("status-download-quoted-title", title = title)) };
    let songs = crate::tr!("status-songs", count = r.saved);
    let mut msg = if r.cancelled {
        crate::tr!("status-download-stopped", name = name.as_str(), songs = songs.as_str())
    } else if r.saved == 0 && r.failed.is_empty() {
        return if title.is_empty() { crate::tr!("status-download-already").to_owned() } else { crate::tr!("status-download-name-already", title = title) };
    } else {
        crate::tr!("status-download-done", name = name.as_str(), songs = songs.as_str())
    };
    if r.skipped > 0 && !r.cancelled {
        msg += &format!(", {}", crate::tr!("status-download-already-count", count = r.skipped));
    }
    if !r.failed.is_empty() {
        let few: Vec<&str> = r.failed.iter().take(3).map(String::as_str).collect();
        let more = if r.failed.len() > 3 { ", …" } else { "" };
        let details = format!("{}{more}", few.join(", "));
        msg += &format!("; {}", crate::tr!("status-download-fail-count", count = r.failed.len(), details = details));
    }
    msg
}

impl Content {
    // ------------------------------------------------------------------ answers

    /// A song saved (`Resp::Downloaded`).
    pub(super) fn on_downloaded(&mut self, title: &str) {
        self.toast(crate::tr!("status-downloaded", title = title));
        // Read once, it's kept up to date: the Downloads playlist's card counts them too.
        if self.page == Page::Library(LibTab::Downloads) || self.dl.list.is_some() {
            self.reload_downloads();
        }
    }

    /// A song taken out of the downloads folder (`Resp::Deleted`): `path` None, it was gone.
    pub(super) fn on_deleted(&mut self, id: &str, title: &str, path: bool) {
        if path {
            self.toast(crate::tr!("status-deleted", title = title));
        }
        if let Some(list) = &mut self.dl.list {
            list.retain(|t| t.id != id);
        }
    }

    /// Library › Downloads read whole: every file looked at, on a visit.
    pub(super) fn read_downloads(&mut self) {
        self.dl.seen = crate::downloads::saves();
        self.dl.list = Some(crate::downloads::all());
    }

    /// The songs saved since it was read, at the top (`reload_downloads`).
    fn reload_downloads(&mut self) {
        let Some(old) = self.dl.list.take() else { return self.read_downloads() };
        let (seen, mut new) = crate::downloads::saved_since(self.dl.seen);
        self.dl.seen = seen;
        let fresh: HashSet<String> = new.iter().map(|t| t.id.clone()).collect();
        new.extend(old.into_iter().filter(|t| !fresh.contains(&t.id)));
        self.dl.list = Some(new);
    }

    /// Downloads of many songs moved on: a toast as each starts and as it ends
    /// (`on_download_runs`).
    pub(super) fn on_download_runs(&mut self, runs: Vec<DownloadRun>) {
        let mut notes = Vec::new();
        for r in &runs {
            if r.finished() {
                // A kept playlist catching up says so when it saved songs, or one failed
                // for the first time.
                if r.quiet {
                    let mut news = r.saved > 0;
                    for id in &r.failed_ids {
                        news |= self.dl.failed.insert(id.clone());
                    }
                    if !news {
                        continue;
                    }
                }
                notes.push(summary(r, &r.title));
            } else if !r.quiet && !self.dl.runs.iter().any(|o| o.key == r.key) {
                let count = r.total - r.done;
                notes.push(if r.title.is_empty() {
                    crate::tr!("status-download-batch", count = count)
                } else {
                    crate::tr!("status-download-collection", title = r.title.as_str(), count = count)
                });
            }
        }
        let saved = |rs: &[DownloadRun], key: &str| rs.iter().find(|r| r.key == key).map_or(0, |r| r.saved);
        let more = runs.iter().any(|r| r.saved > saved(&self.dl.runs, &r.key));
        self.dl.runs = runs.into_iter().filter(|r| !r.finished()).collect();
        if !notes.is_empty() {
            self.toast(notes.join(" \u{b7} "));
        }
        if more && self.page == Page::Library(LibTab::Downloads) {
            self.reload_downloads();
        }
    }

    /// More than a hundred songs to download: asked first (`Resp::ConfirmDownload`). A
    /// kept check that isn't the one waiting is stale.
    pub(super) fn confirm_download(&mut self, target: Option<Target>, title: String, tracks: Vec<Track>, count: usize, kept: Option<KeptDownload>) {
        if kept.as_ref().is_some_and(|k| !self.dl.pending.get(&k.id).is_some_and(|p| p.same(k))) {
            return;
        }
        self.dl.push(Confirmation { target, title, tracks, count, kept: kept.is_some(), manual: kept.is_none() });
    }

    /// The question on top answered (`dialogs.rs`, the download's answer).
    pub(super) fn download_answered(&mut self, accepted: bool) {
        let Some(prompt) = self.dl.confirmations.pop_front() else { return };
        match (prompt.kept_id().map(str::to_owned), accepted) {
            (Some(id), true) => self.request_kept_download(&id, prompt.title, prompt.tracks, true),
            (Some(id), false) => self.keep_downloaded(&id, false),
            (None, true) => self.backend.request(Req::DownloadMany { target: prompt.target, title: prompt.title, tracks: Some(prompt.tracks), confirmed: true, kept: None }),
            (None, false) => {}
        }
    }

    /// The question before a large download, when no other dialog is open.
    pub(super) fn download_dialog(&self) -> Option<Value> {
        let p = self.dl.confirmations.front()?;
        let body = match p.target {
            Some(_) => crate::tr!("dialog-download-collection-body", title = p.title.as_str(), count = p.count),
            None => crate::tr!("dialog-download-body", count = p.count),
        };
        Some(json!({
            "kind": "Confirm", "title": crate::tr!("settings-download"), "body": body, "danger": false,
            "ok": crate::tr!("dialog-download-count", count = p.count), "name": crate::tr!("settings-download"), "act": { "type": "DownloadConfirmed" },
        }))
    }

    // ------------------------------------------------------------------ kept downloaded

    /// Settings › Downloads › Download liked songs.
    pub(crate) fn download_liked(&self) -> bool {
        self.dl.liked
    }

    /// Liked Music by Settings › Downloads, any other playlist by its More › Keep downloaded.
    pub(super) fn keeps_downloaded(&self, id: &str) -> bool {
        self.logged_in && if id == LIKED_MUSIC { self.dl.liked } else { self.dl.kept.iter().any(|k| k == id) }
    }

    /// Kept downloaded, or turned on and waiting for its first check.
    pub(super) fn wants_downloaded(&self, id: &str) -> bool {
        self.keeps_downloaded(id) || (self.logged_in && self.dl.asking.contains(id))
    }

    /// Keep playlist `id` downloaded, or stop (`keep_downloaded`): its songs not downloaded
    /// yet go now, and each time it loads, those that joined it since. Stopping keeps what's
    /// downloaded.
    pub(crate) fn keep_downloaded(&mut self, id: &str, on: bool) {
        let was = self.keeps_downloaded(id);
        self.cancel_kept_request(id);
        self.dl.asking.remove(id);
        if id == LIKED_MUSIC {
            self.dl.liked = on;
        } else {
            self.dl.kept.retain(|k| k != id);
            if on {
                self.dl.asking.insert(id.to_owned());
            }
        }
        self.dl.store();
        if on {
            if id == LIKED_MUSIC {
                self.toast(crate::tr!("status-kept-downloaded"));
            }
            self.download_all_kept(id);
        } else {
            self.forget_offline_playlist(id);
            self.relist_kept();
            if was {
                self.toast(crate::tr!("status-not-kept-downloaded"));
            }
        }
        self.changed();
    }

    /// Tell the downloads which playlists are kept downloaded and, once every one is loaded
    /// whole with no edit of it still on its way, the songs each lists: those downloaded
    /// for them alone go once none lists them (with Settings › Downloads › Delete songs
    /// that leave kept playlists on; see `downloads::relist`). One left out holds them all
    /// back, as a song may have moved to it (the desktop's `relist_kept`).
    pub(crate) fn relist_kept(&self) {
        let liked = self.dl.liked.then(|| LIKED_MUSIC.to_owned());
        let kept: Vec<String> = self.dl.kept.iter().chain(&self.dl.asking).cloned().chain(liked).collect();
        let edits = &self.lists.edits;
        let settled = |id: &String| {
            let o = self.lists.get(id).filter(|o| o.complete && !self.lists.receiving(id) && !edits.pending(id))?;
            (id != LIKED_MUSIC || !edits.likes_pending()).then(|| (id.clone(), o.c.tracks.iter().map(|t| t.id.clone()).collect()))
        };
        // A removal that can still be undone isn't one yet.
        let lists: Option<Vec<(String, Vec<String>)>> = if self.undo.is_none() && crate::downloads::cleanup() { kept.iter().map(settled).collect() } else { None };
        self.backend.request(Req::KeptListed { kept, lists: lists.unwrap_or_default() });
    }

    /// Songs deleted as no playlist kept downloaded lists them any more (`Resp::KeptDeleted`).
    pub(super) fn on_kept_deleted(&mut self, ids: &[String]) {
        self.toast(crate::tr!("status-kept-cleaned-up", count = ids.len()));
        if let Some(list) = &mut self.dl.list {
            list.retain(|t| !ids.contains(&t.id));
        }
    }

    fn kept_now(&mut self, id: &str) {
        if !self.dl.asking.remove(id) {
            return;
        }
        self.dl.kept.push(id.to_owned());
        self.dl.store();
        if self.lists.get(id).is_some_and(|o| o.complete) {
            self.remember_offline_playlist(id);
        }
        self.toast(crate::tr!("status-kept-downloaded"));
    }

    /// The playlists kept downloaded other than Liked Music, loaded at launch for the songs
    /// that joined them elsewhere.
    pub(crate) fn load_kept_downloaded(&mut self) {
        if !self.logged_in {
            return;
        }
        for id in self.dl.kept.clone() {
            self.load_list(&id, false, false);
        }
    }

    /// Its songs not downloaded yet, once all of it is in (asked for when it isn't).
    pub(super) fn download_all_kept(&mut self, id: &str) {
        if !self.wants_downloaded(id) {
            return;
        }
        match self.lists.get(id).filter(|o| o.complete && !self.lists.receiving(id)) {
            Some(o) => {
                let tracks = o.c.tracks.clone();
                if self.keeps_downloaded(id) {
                    self.remember_offline_playlist(id);
                }
                self.relist_kept();
                self.download_kept(id, &tracks);
            }
            None if id == LIKED_MUSIC => self.request_liked(false),
            None => self.load_list(id, false, false),
        }
    }

    fn cancel_kept_request(&mut self, id: &str) {
        if let Some(pending) = self.dl.pending.remove(id) {
            pending.cancel();
        }
        self.dl.cancel_kept_confirmation(id);
        self.dl.followup.remove(id);
    }

    pub(super) fn kept_download_checked(&mut self, kept: KeptDownload) {
        let id = kept.id.clone();
        if self.dl.pending.get(&id).is_some_and(|p| p.same(&kept)) && !self.dl.confirming_kept(&id) {
            self.dl.pending.remove(&id);
            self.kept_now(&id);
            if let Some(tracks) = self.dl.followup.remove(&id) {
                self.download_kept(&id, &tracks);
            }
        }
    }

    /// The backend checks its queue and the files before deciding what still goes.
    pub(super) fn download_kept(&mut self, id: &str, tracks: &[Track]) {
        if !self.wants_downloaded(id) {
            return;
        }
        if tracks.is_empty() {
            self.kept_now(id);
            return;
        }
        if self.dl.pending.contains_key(id) {
            self.dl.followup.entry(id.to_owned()).or_default().extend_from_slice(tracks);
            return;
        }
        let mut check = self.dl.followup.remove(id).unwrap_or_default();
        check.extend_from_slice(tracks);
        let mut seen = HashSet::new();
        check.retain(|t| seen.insert(t.id.clone()));
        let title = match self.lists.get(id) {
            Some(o) => o.c.title.clone(),
            None if id == LIKED_MUSIC => crate::tr!("nav-liked-songs").to_owned(),
            None => String::new(),
        };
        // Liked Music's setting is the asking; another playlist asks when it's large.
        self.request_kept_download(id, title, check, id == LIKED_MUSIC);
    }

    fn request_kept_download(&mut self, id: &str, title: String, tracks: Vec<Track>, confirmed: bool) {
        let kept = KeptDownload::new(id);
        self.dl.pending.insert(id.to_owned(), kept.clone());
        self.backend.request(Req::DownloadMany { target: Some(Target::Playlist(id.to_owned())), title, tracks: Some(tracks), confirmed, kept: Some(kept) });
    }

    /// Songs added to playlist `id` here (`add_to_playlist`): kept downloaded, they go too.
    pub(super) fn added_to_kept(&mut self, id: &str, tracks: &[Track]) {
        if self.dl.asking.contains(id) && !self.dl.pending.contains_key(id) {
            self.dl.followup.entry(id.to_owned()).or_default().extend_from_slice(tracks);
        } else {
            self.download_kept(id, tracks);
        }
    }

    /// A playlist deleted: kept, it would load at every launch and fail.
    pub(super) fn kept_deleted(&mut self, id: &str) {
        self.cancel_kept_request(id);
        self.dl.kept.retain(|k| k != id);
        self.dl.asking.remove(id);
        self.dl.store();
        self.forget_offline_playlist(id);
    }

    /// Signed in or out: the kept playlists were the last account's. What's downloaded stays.
    pub(super) fn downloads_signed(&mut self) {
        self.dl.kept.clear();
        for (_, pending) in self.dl.pending.drain() {
            pending.cancel();
        }
        self.dl.asking.clear();
        self.dl.followup.clear();
        self.dl.confirmations.retain_mut(|p| {
            p.kept = false;
            p.manual
        });
        self.dl.store();
        // `switch_offline_playlists`.
        self.dl.open = None;
        self.dl.play_pending = None;
        let scope = self.backend.playlist_cache_scope();
        let login = scope.as_ref().map_or("", |(login, _)| login.as_str());
        if self.dl.snapshots.login != login {
            self.dl.snapshots = Snapshots { login: login.to_owned(), ..Snapshots::default() };
            self.dl.snapshots.store(self.backend.data_dir());
        }
        self.dl.scope = scope;
    }

    // ------------------------------------------------------------------ kept playlists offline

    fn remember_offline_playlist(&mut self, id: &str) {
        let Some(scope) = self.dl.scope.clone().filter(|s| Some(s) == self.backend.playlist_cache_scope().as_ref()) else { return };
        let Some(c) = self.lists.get(id).map(|o| &o.c) else { return };
        let names: Vec<&str> = c.artists.iter().map(|a| a.name.as_str()).collect();
        let author = if names.is_empty() { c.subtitle.clone() } else { names.join(", ") };
        let playlist = Playlist { title: c.title.clone(), author, thumbs: c.thumbs.clone(), tracks: c.tracks.clone() };
        let playlists = self.dl.snapshots.channels.entry(scope.1).or_default();
        if playlists.get(id) == Some(&playlist) {
            return;
        }
        playlists.insert(id.to_owned(), playlist);
        self.dl.snapshots.store(self.backend.data_dir());
    }

    fn forget_offline_playlist(&mut self, id: &str) {
        if let Some(scope) = &self.dl.scope
            && let Some(playlists) = self.dl.snapshots.channels.get_mut(&scope.1)
            && playlists.remove(id).is_some()
        {
            if playlists.is_empty() {
                self.dl.snapshots.channels.remove(&scope.1);
            }
            if self.dl.open.as_deref() == Some(id) {
                self.dl.open = None;
                self.dl.play_pending = None;
            }
            self.dl.snapshots.store(self.backend.data_dir());
        }
    }

    /// The song list Library › Downloads shows, for a tap on the song playing (`page_queue_list`):
    /// a kept playlist, or all the downloads.
    pub(super) fn downloads_list(&self) -> crate::player::queue::QueueList {
        use crate::player::queue::QueueList;
        match self.dl.open.as_deref() {
            Some(id) if id != ALL_DOWNLOADS => QueueList::Offline(id.to_owned()),
            _ => QueueList::Downloads,
        }
    }

    fn open_kept(&self) -> Option<&Playlist> {
        let scope = self.backend.playlist_cache_scope()?;
        self.dl.snapshots.for_scope(&scope)?.get(self.dl.open.as_ref()?)
    }

    /// A kept playlist's Play, its files looked at (`poll_offline_play`).
    pub(crate) fn tick_downloads(&mut self, play: &Play) {
        let Some(pending) = &self.dl.play_pending else { return };
        let (generation, allow_song, clean) = play.read(|p| (p.generation, p.allows_song_versions(), p.settings.hide_explicit));
        if self.page != Page::Library(LibTab::Downloads)
            || self.dl.scope != self.backend.playlist_cache_scope()
            || pending.generation != generation
            || pending.allow_song != allow_song
            || pending.clean != clean
        {
            self.dl.play_pending = None;
            self.changed();
            return;
        }
        let checked = match pending.ready.try_recv() {
            Ok(checked) => checked,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Default::default(),
        };
        self.dl.play_pending = None;
        if !checked.missing.is_empty()
            && let Some(list) = &mut self.dl.list
        {
            list.retain(|t| !checked.missing.contains(&t.id) || crate::downloads::can_play(t, false, false));
        }
        match checked.queue {
            Some((queue, start)) => {
                play.set_source(None);
                play.set_list(Some(self.downloads_list()));
                play.with(|p| p.play_offline_list(queue, start));
            }
            None => self.toast(crate::tr!("nav-offline-track-missing")),
        }
        self.changed();
    }

    // ------------------------------------------------------------------ acts

    /// The downloads' acts; false when `kind` isn't one of them.
    pub(super) fn download_act(&mut self, kind: &str, v: &Value, play: &Play) -> anyhow::Result<bool> {
        match kind {
            // An album's or playlist's Download, or a selection's (`Action::DownloadMany`):
            // `tracks` null, the backend loads all of it, unless it's here whole (`list`).
            "DownloadMany" => {
                let target: Option<Target> = v.get("target").filter(|t| !t.is_null()).map(|t| serde_json::from_value(t.clone())).transpose()?;
                let title = v.get("title").and_then(Value::as_str).unwrap_or_default().to_owned();
                let tracks: Option<Vec<Track>> = match v.get("list").and_then(Value::as_str) {
                    Some(id) => self.lists.get(id).filter(|o| o.complete).map(|o| o.c.tracks.clone()),
                    None => v.get("tracks").filter(|t| !t.is_null()).map(|t| serde_json::from_value(t.clone())).transpose()?,
                };
                self.backend.request(Req::DownloadMany { target, title, tracks, confirmed: false, kept: None });
            }
            // Its Downloading's X (`Action::CancelDownload`): kept, it stops being.
            "CancelDownload" => {
                let key = super::str_of(v, "key")?.to_owned();
                if self.wants_downloaded(&key) {
                    self.keep_downloaded(&key, false);
                }
                self.backend.cancel_downloads(&key);
            }
            "KeepDownloaded" => {
                let id = super::str_of(v, "id")?.to_owned();
                let on = v.get("on").and_then(Value::as_bool).unwrap_or(true);
                self.keep_downloaded(&id, on);
            }
            "DeleteDownload" => {
                let track: Track = super::of(v, "track")?;
                self.backend.request(Req::Delete { track });
            }
            "DownloadConfirmed" => self.download_answered(true),
            // Library › Downloads: a kept playlist picked, the Downloads playlist
            // (`ALL_DOWNLOADS`), or neither (null): the lists to pick from.
            "OpenKept" => {
                self.dl.open = v.get("id").and_then(Value::as_str).map(str::to_owned);
                self.dl.play_pending = None;
            }
            // Its Play (`index` null) or a row: the files looked at first.
            "PlayKept" => {
                let Some(p) = self.open_kept() else { return Ok(true) };
                let hide = play.hide_explicit();
                let tracks: Vec<Track> = p.tracks.iter().filter(|t| !(hide && t.explicit)).cloned().collect();
                let picked = v.get("index").and_then(Value::as_u64).map(|i| i as usize);
                // The song playing, tapped in the list the queue plays from: it pauses or
                // goes on (`offline_playlists::draw`).
                let current = play.read(|p| p.current_id().filter(|_| p.resume_at.is_none()).map(str::to_owned));
                if picked.and_then(|i| tracks.get(i)).is_some_and(|t| current.as_deref() == Some(t.id.as_str())) && !self.tap_replays(play) {
                    play.with(|p| p.toggle());
                    return Ok(true);
                }
                let (generation, allow_song, clean) = play.read(|p| (p.generation, p.allows_song_versions(), p.settings.hide_explicit));
                let ready = self.backend.check_offline_playlist(tracks, picked, allow_song, clean);
                self.dl.play_pending = Some(PendingPlay { generation, allow_song, clean, ready });
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    // ------------------------------------------------------------------ views

    /// An album's or playlist's header pill (`pages.rs`, its Download): stopping, its
    /// progress with a cancel, Downloaded, or Download.
    pub(super) fn download_pill(&self, id: &str, target: &Value, title: &str, tracks: &[Track], complete: bool) -> Value {
        if let Some(r) = self.dl.runs.iter().find(|r| r.key == id) {
            return if r.cancelled {
                json!({ "label": crate::tr!("ui-stopping"), "glyph": "DOWNLOAD", "act": null })
            } else {
                json!({ "label": crate::tr!("ui-download-progress", done = r.done, total = r.total), "glyph": "X", "act": { "type": "CancelDownload", "key": id } })
            };
        }
        if complete && !tracks.is_empty() && crate::downloads::all_listed(tracks) {
            return json!({ "label": crate::tr!("ui-downloaded"), "glyph": "CHECK", "act": null });
        }
        if tracks.is_empty() {
            return Value::Null;
        }
        json!({
            "label": crate::tr!("settings-download"), "glyph": "DOWNLOAD",
            "act": { "type": "DownloadMany", "target": target, "title": title, "list": complete.then_some(id) },
        })
    }

    /// More › Keep downloaded, for a playlist signed in (null otherwise).
    pub(super) fn keep_item(&self, id: &str, is_album: bool) -> Value {
        if !self.logged_in || is_album || self.lists.get(id).is_none() {
            return Value::Null;
        }
        let on = self.wants_downloaded(id);
        item(Some(if on { "CHECK" } else { "DOWNLOAD" }), crate::tr!("ui-keep-downloaded"), json!({ "type": "KeepDownloaded", "id": id, "on": !on }))
    }

    /// A song's Download, or its Delete from downloads folder (`song_actions`).
    pub(super) fn download_items(&self, t: &Track) -> Vec<Value> {
        if crate::downloads::file_for(t).is_none() {
            return vec![item(Some("DOWNLOAD"), crate::tr!("settings-download"), json!({ "type": "Download", "track": t }))];
        }
        // A music video whose file is its song version's has no Delete of its own.
        if crate::downloads::path(&t.id).is_some() {
            return vec![item(Some("TRASH_2"), crate::tr!("widget-delete-download"), json!({ "type": "DeleteDownload", "track": t }))];
        }
        Vec::new()
    }

    /// A card's Download (`widgets.rs`, the card menu).
    pub(super) fn card_download_item(&self, target: &Target, title: &str) -> Value {
        item(Some("DOWNLOAD"), crate::tr!("settings-download"), json!({ "type": "DownloadMany", "target": target, "title": title, "tracks": null }))
    }

    /// Library › Downloads (`pages.rs`, `LibTab::Downloads`).
    /// Library › Downloads' songs as last read.
    pub(super) fn downloaded(&self) -> Option<&[Track]> {
        self.dl.list.as_deref()
    }

    /// The Downloads playlist's card (Library › Playlists and › Downloads): its name, how
    /// many songs, and the covers of its first four albums; null with nothing downloaded.
    pub(super) fn downloads_entry(&mut self, hide: bool) -> Value {
        if self.dl.list.is_none() {
            self.read_downloads();
        }
        let shown: Vec<&Track> = self.dl.list.iter().flatten().filter(|t| !(hide && t.explicit)).collect();
        if shown.is_empty() {
            return Value::Null;
        }
        let mut covers: Vec<&[Thumb]> = Vec::new();
        for t in &shown {
            let Some(first) = t.thumbs.first() else { continue };
            if covers.len() < 4 && !covers.iter().any(|c| c.first().is_some_and(|f| f.url == first.url)) {
                covers.push(&t.thumbs);
            }
        }
        json!({
            "title": crate::tr!("settings-downloads"),
            "line": format!("{} • {}", crate::tr!("nav-auto-playlist"), crate::tr!("status-songs", count = shown.len())),
            "covers": covers,
        })
    }

    pub(super) fn downloads_view(&mut self, page: &Page, hide: bool, allow_song: bool) -> Value {
        let auto = self.downloads_entry(hide);
        let runs: Vec<Value> = self
            .dl
            .runs
            .iter()
            .map(|r| {
                json!({
                    "key": r.key,
                    "title": if r.title.is_empty() { crate::tr!("ui-selected-songs") } else { r.title.as_str() },
                    "selection": r.title.is_empty(),
                    "thumbs": self.run_thumbs(&r.key),
                    "line": if r.cancelled { crate::tr!("ui-stopping").to_owned() } else { crate::tr!("ui-download-count-progress", done = r.done, total = r.total) },
                    "frac": if r.total == 0 { 0.0 } else { r.done as f32 / r.total as f32 },
                    "cancelled": r.cancelled,
                })
            })
            .collect();
        let kept: Vec<Value> = match self.backend.playlist_cache_scope().and_then(|s| self.dl.snapshots.for_scope(&s).cloned()) {
            Some(ps) => ps.iter().map(|(id, p)| json!({ "id": id, "title": p.title, "author": p.author, "thumbs": p.thumbs })).collect(),
            None => Vec::new(),
        };
        let open = self.open_kept().map(|p| {
            let tracks: Vec<Value> = p
                .tracks
                .iter()
                .filter(|t| !(hide && t.explicit))
                .map(|t| {
                    let mut v = row(t);
                    if let Some(o) = v.as_object_mut() {
                        o.insert("available".into(), json!(crate::downloads::can_play(t, allow_song, hide)));
                    }
                    v
                })
                .collect();
            json!({ "id": self.dl.open, "title": p.title, "tracks": tracks, "checking": self.dl.play_pending.is_some() })
        });
        let list = self.dl.list.clone().unwrap_or_default();
        let mut v = self.songs_view(page, &list, hide);
        if let Some(o) = v.as_object_mut() {
            o.insert("runs".into(), json!(runs));
            o.insert("kept".into(), json!(kept));
            o.insert("open".into(), open.unwrap_or(Value::Null));
            o.insert("auto".into(), auto);
            o.insert("songsOpen".into(), json!(self.dl.open.as_deref() == Some(ALL_DOWNLOADS)));
            o.insert("note".into(), json!(crate::tr!("nav-offline-downloads-android")));
            o.insert("empty".into(), json!(crate::tr!("nav-no-downloads")));
        }
        v
    }

    fn run_thumbs(&self, key: &str) -> Vec<Thumb> {
        if let Some(o) = self.lists.get(key) {
            return o.c.thumbs.clone();
        }
        let lib = self.library.iter().flat_map(|l| l.playlists.iter().chain(&l.albums));
        lib.chain(self.playlists_cache.iter().flatten())
            .find(|c| matches!(&c.target, Target::Album(id) | Target::Playlist(id) if id == key))
            .map_or_else(Vec::new, |c| c.thumbs.clone())
    }
}
