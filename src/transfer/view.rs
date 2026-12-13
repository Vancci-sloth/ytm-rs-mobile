//! What the transfer's page shows that isn't drawing, for the desktop window
//! (`ui::transfer`) and the phone (`transfer_view.rs`) alike: counts in words, several
//! library playlists transferred one after another and what each one done left to show,
//! and a synced playlist's row (how it stands, what it needs, its menu).

use std::collections::VecDeque;

use super::spotify::{Entry, Source, Track};
use super::sync::{Problem, Row};
use super::{Dest, Job, Search, Summary};
use crate::model::Thumb;

// ------------------------------------------------------------------- in words

/// `n` with its thousands apart (`12,345`).
pub fn fmt_n(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn numbered(label: &str, count: usize) -> String {
    crate::tr!("transfer-numbered-label", label = label, count = fmt_n(count))
}

pub fn progress_of(count: usize, state: &str) -> String {
    crate::tr!("transfer-progress-of", count = fmt_n(count), state = state)
}

pub fn fmt_secs(s: u64) -> String {
    match s {
        0..60 => crate::tr!("transfer-seconds", count = s),
        _ if s.is_multiple_of(60) || s >= 600 => crate::tr!("transfer-minutes", count = (s + 30) / 60),
        _ => crate::tr!("transfer-minutes-seconds", minutes = s / 60, seconds = s % 60),
    }
}

/// A Spotify cover, as a thumbnail.
pub fn spotify_thumbs(art: &Option<String>) -> Vec<Thumb> {
    art.iter().map(|u| Thumb { url: u.clone(), width: 64, height: 64 }).collect()
}

// ------------------------------------------------------------- several at once

/// A library entry picked, or picked again to leave it out: the others keep their order.
pub fn toggle_source(selection: &mut Vec<Source>, source: &Source) {
    if let Some(index) = selection.iter().position(|entry| entry == source) {
        selection.remove(index);
    } else {
        selection.push(source.clone());
    }
}

/// Where one of several goes: each playlist to a private playlist of its own, Liked
/// Songs to Liked Music.
pub fn batch_transfer(entry: &Entry) -> (Source, Dest) {
    let dest = if entry.source == Source::Liked { Dest::Liked } else { Dest::Playlist(crate::tr!("transfer-from-spotify", name = entry.name.as_str())) };
    (entry.source.clone(), dest)
}

/// Several library playlists transferred one after another (#758): the ones still to
/// start, and what each one done left. The interface keeps one beside its page.
pub struct Batch {
    pending: VecDeque<(Source, Dest)>,
    /// The YouTube Music sign-in and channel they started with (`Api::epoch`): the rest
    /// don't start under another.
    epoch: u64,
    /// The transfers done since the last start, in order.
    pub completed: Vec<Completed>,
}

impl Default for Batch {
    fn default() -> Self {
        Self::new()
    }
}

impl Batch {
    pub const fn new() -> Self {
        Self { pending: VecDeque::new(), epoch: 0, completed: Vec::new() }
    }

    /// Start `entries` one after another, under the sign-in at `epoch`: the first to start.
    pub fn start<'a>(&mut self, entries: impl IntoIterator<Item = &'a Entry>, epoch: u64) -> Option<(Source, Dest)> {
        self.completed.clear();
        self.pending = entries.into_iter().map(batch_transfer).collect();
        self.epoch = epoch;
        self.pending.pop_front()
    }

    /// Transfers still to start.
    pub fn waiting(&self) -> usize {
        self.pending.len()
    }

    /// The ones waiting won't start (cancelled, signed out of Spotify, a synced
    /// playlist's review in their place).
    pub fn clear(&mut self) {
        self.pending.clear();
    }

    /// Back to the start screen: nothing waits, nothing done is shown.
    pub fn reset(&mut self) {
        self.pending.clear();
        self.completed.clear();
    }

    /// One transfer finished: the next to start, while the same YouTube Music sign-in is
    /// in; under another, or signed out, the rest are dropped.
    pub fn next(&mut self, logged_in: bool, epoch: u64) -> Option<(Source, Dest)> {
        if logged_in && epoch == self.epoch {
            return self.pending.pop_front();
        }
        self.pending.clear();
        None
    }
}

/// What a finished transfer left, kept before the next one replaces its job.
pub struct Completed {
    pub name: String,
    pub dest: Dest,
    pub summary: Summary,
    pub cover: Vec<Thumb>,
    pub matched: usize,
    pub missed: Vec<(Track, NotAdded)>,
}

/// Why a song wasn't added.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotAdded {
    Missing,
    Skipped,
}

impl NotAdded {
    pub fn label(self) -> &'static str {
        match self {
            Self::Missing => crate::tr!("transfer-not-on-youtube"),
            Self::Skipped => crate::tr!("transfer-skipped-review"),
        }
    }
}

/// Songs not added, one a line ("Song - Artist"), to copy.
pub fn missed_list(missed: &[(Track, NotAdded)]) -> String {
    missed.iter().map(|(t, _)| format!("{} - {}", t.name, t.artist_line())).collect::<Vec<_>>().join("\n")
}

impl Completed {
    pub fn from_job(job: &Job) -> Option<Self> {
        Some(Self::new(&job.name, &job.dest, job.summary.as_ref()?, &job.tracks, &job.results))
    }

    pub fn new(name: &str, dest: &Dest, summary: &Summary, tracks: &[Track], results: &[Search]) -> Self {
        Self {
            name: name.to_owned(),
            dest: dest.clone(),
            summary: summary.clone(),
            cover: results.iter().find_map(|r| r.track().map(|t| t.thumbs.clone())).unwrap_or_default(),
            matched: results.iter().filter(|r| r.track().is_some()).count(),
            missed: tracks
                .iter()
                .zip(results)
                .filter_map(|(track, result)| match result {
                    Search::Missing => Some((track.clone(), NotAdded::Missing)),
                    Search::Skipped => Some((track.clone(), NotAdded::Skipped)),
                    _ => None,
                })
                .collect(),
        }
    }

    pub fn missing(&self) -> usize {
        self.missed.iter().filter(|(_, reason)| *reason == NotAdded::Missing).count()
    }

    /// What its done page's line says: how many were added and how long it took.
    pub fn line(&self) -> String {
        let sum = &self.summary;
        let time = crate::tr!("transfer-finished-time", time = fmt_secs(sum.elapsed.as_secs()));
        match &self.dest {
            Dest::Liked if sum.already > 0 => format!("{} · {} · {time}", numbered(crate::tr!("transfer-liked"), sum.added), numbered(crate::tr!("transfer-already-liked"), sum.already)),
            Dest::Liked => format!("{} · {time}", numbered(crate::tr!("transfer-liked"), sum.added)),
            Dest::Playlist(_) => format!("{} · {} · {time}", numbered(crate::tr!("transfer-private-playlists"), sum.playlists.len()), numbered(crate::tr!("nav-songs"), sum.added)),
        }
    }

    /// Its Open buttons: Liked Music's, its playlist's, or each part's when it took more
    /// than one; with the playlist each opens (None: Liked Music).
    pub fn links(&self) -> Vec<(String, Option<String>)> {
        if self.dest == Dest::Liked {
            return vec![(crate::tr!("transfer-open-liked").to_owned(), None)];
        }
        let parts = &self.summary.playlists;
        parts
            .iter()
            .enumerate()
            .map(|(i, id)| (if parts.len() > 1 { crate::tr!("transfer-open-playlist-part", part = i + 1) } else { crate::tr!("transfer-open-playlist").to_owned() }, Some(id.clone())))
            .collect()
    }
}

// ---------------------------------------------------------- a synced playlist

/// What can be done with a synced playlist, from its row or its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkAct {
    Check,
    Review,
    Adopt,
    Stop,
    Open,
    SignIn,
    /// Whether songs removed on Spotify are removed here too.
    Remove(bool),
}

/// How a synced playlist's status line reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// It needs the user: songs to review, a sign-in.
    NeedsYou,
    /// Something's wrong: gone on either side, or its checks keep failing.
    Wrong,
}

/// A row of a synced playlist's menu.
pub enum MenuItem {
    Act(LinkAct, String),
    /// A switch: its label, and whether it's on.
    Choice(LinkAct, String, bool),
    Divider,
}

/// How long ago a check was, in words.
pub fn checked_ago(at: Option<u64>) -> String {
    let Some(at) = at else { return crate::tr!("sync-never-checked").to_owned() };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mins = now.saturating_sub(at) / 60;
    match mins {
        0..=1 => crate::tr!("sync-checked-now").to_owned(),
        2..=59 => crate::tr!("sync-checked-minutes", count = mins),
        60..=1439 => crate::tr!("sync-checked-hours", count = mins / 60),
        _ => crate::tr!("sync-checked-days", count = mins / 1440),
    }
}

/// Gone on either side: there's nothing left to sync.
fn gone(link: &Row) -> bool {
    matches!(link.problem, Some(Problem::Unreadable | Problem::PlaylistGone))
}

/// A synced playlist's status line. `own`: it's this YouTube Music sign-in's; `busy`:
/// it's being checked now.
pub fn status(link: &Row, own: bool, busy: bool) -> (String, Tone) {
    if busy {
        (crate::tr!("sync-checking").to_owned(), Tone::Plain)
    } else if !own {
        (crate::tr!("sync-other-sign-in").to_owned(), Tone::NeedsYou)
    } else if let Some(p) = link.problem {
        match p {
            Problem::SpotifySignIn => (crate::tr!("sync-paused-sign-in").to_owned(), Tone::NeedsYou),
            Problem::Unreadable => (crate::tr!("sync-unreadable").to_owned(), Tone::Wrong),
            Problem::PlaylistGone => (crate::tr!("sync-playlist-gone").to_owned(), Tone::Wrong),
        }
    } else if let Some(e) = &link.error {
        (e.clone(), Tone::Wrong)
    } else if link.to_review > 0 {
        (crate::tr!("sync-to-review", count = link.to_review), Tone::NeedsYou)
    } else {
        let state = match (link.last_added, link.last_removed) {
            (0, 0) => crate::tr!("sync-up-to-date").to_owned(),
            (added, 0) => crate::tr!("sync-added", count = added),
            (0, removed) => crate::tr!("sync-removed", count = removed),
            (added, removed) => format!("{} · {}", crate::tr!("sync-added", count = added), crate::tr!("sync-removed", count = removed)),
        };
        (format!("{state} · {} · {}", checked_ago(link.last_checked), numbered(crate::tr!("nav-songs"), link.songs)), Tone::Plain)
    }
}

/// The one thing a synced playlist's row needs done, beside its menu: the button's label,
/// what it does, and whether it's the main one.
pub fn need(link: &Row, own: bool, busy: bool) -> Option<(&'static str, LinkAct, bool)> {
    if busy {
        None
    } else if !own {
        Some((crate::tr!("sync-use-sign-in"), LinkAct::Adopt, false))
    } else if gone(link) {
        Some((crate::tr!("sync-stop"), LinkAct::Stop, false))
    } else if link.problem == Some(Problem::SpotifySignIn) {
        Some((crate::tr!("transfer-sign-in-spotify"), LinkAct::SignIn, true))
    } else if link.to_review > 0 {
        Some((crate::tr!("sync-review"), LinkAct::Review, true))
    } else {
        None
    }
}

/// A synced playlist's menu. `here`: on the playlist's own page, where there's nothing to
/// open and its review is offered.
pub fn menu(link: &Row, own: bool, here: bool) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if own {
        items.push(MenuItem::Act(LinkAct::Check, crate::tr!("sync-check-now").to_owned()));
    }
    if here && link.to_review > 0 {
        items.push(MenuItem::Act(LinkAct::Review, crate::tr!("sync-to-review", count = link.to_review)));
    }
    if !here && link.playlist.is_some() && link.problem != Some(Problem::PlaylistGone) {
        items.push(MenuItem::Act(LinkAct::Open, crate::tr!("sync-open-playlist").to_owned()));
    }
    if link.liked {
        items.push(MenuItem::Act(LinkAct::Open, crate::tr!("transfer-open-liked").to_owned()));
    }
    // Liked Music only ever gains songs.
    if own && !link.liked {
        items.push(MenuItem::Divider);
        items.push(MenuItem::Choice(LinkAct::Remove(!link.remove), crate::tr!("sync-remove").to_owned(), link.remove));
    }
    items.push(MenuItem::Divider);
    items.push(MenuItem::Act(LinkAct::Stop, crate::tr!("sync-stop").to_owned()));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selecting_again_removes_a_playlist_without_reordering_the_rest() {
        let first = Source::Playlist("first".into());
        let second = Source::Playlist("second".into());
        let mut selection = Vec::new();
        toggle_source(&mut selection, &second);
        toggle_source(&mut selection, &first);
        toggle_source(&mut selection, &Source::Liked);
        toggle_source(&mut selection, &first);
        toggle_source(&mut selection, &first);
        assert_eq!(selection, vec![second, Source::Liked, first]);
    }

    #[test]
    fn only_spotify_liked_songs_go_to_liked_music_in_a_batch() {
        let entry = Entry { source: Source::Liked, name: "Liked Songs".into(), owner: String::new(), count: None, art: None };
        assert_eq!(batch_transfer(&entry), (Source::Liked, Dest::Liked));
        let playlist = Entry { source: Source::Playlist("playlist".into()), ..entry };
        assert!(matches!(batch_transfer(&playlist), (Source::Playlist(_), Dest::Playlist(_))));
    }

    #[test]
    fn a_batch_goes_on_only_under_the_sign_in_it_started_with() {
        let entry = |id: &str| Entry { source: Source::Playlist(id.into()), name: id.into(), owner: String::new(), count: None, art: None };
        let (a, b, c) = (entry("a"), entry("b"), entry("c"));
        let mut batch = Batch::new();
        assert_eq!(batch.start([&a, &b, &c], 7).map(|(s, _)| s), Some(a.source.clone()));
        assert_eq!(batch.waiting(), 2);
        assert_eq!(batch.next(true, 7).map(|(s, _)| s), Some(b.source.clone()));
        // Another channel: the rest are dropped.
        assert_eq!(batch.next(true, 8), None);
        assert_eq!(batch.waiting(), 0);
        batch.start([&a, &b], 9);
        assert_eq!(batch.next(false, 9), None);
        assert_eq!(batch.waiting(), 0);
    }
}
