//! What YouTube Music said of songs' ratings, kept from one launch to the next: each is a
//! request of its own, and Home alone shows a hundred songs, mostly the ones it showed
//! before. Likes aren't kept, as Liked Music has them, read again at every launch.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::song_ratings::{Entry, KEEP, Ratings};
use crate::ytm::SongRating;

/// How long one is believed: after it, a dislike given or taken away elsewhere shows.
const BELIEVED: u64 = 24 * 60 * 60;
/// How long after an answer they're written: the ones coming with it go along.
const SETTLED: Duration = Duration::from_secs(5);

/// Whose they are: the account and its channel (`Backend::playlist_cache_scope`).
type Scope = (String, String);

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct File {
    scope: Scope,
    /// By song: whether it's disliked, and when that was read (Unix seconds).
    songs: HashMap<String, (bool, u64)>,
}

pub(super) struct Kept {
    path: PathBuf,
    file: File,
    /// The first answer not written yet.
    changed: Option<Instant>,
}

impl Kept {
    pub(super) fn new() -> Self {
        Self { path: crate::data_dir().join("ratings.json"), file: File::default(), changed: None }
    }

    /// `scope` signed in: what was read for it lately isn't asked for again.
    pub(super) fn recall(&mut self, scope: Option<Scope>, ratings: &mut Ratings) {
        self.changed = None;
        self.file = File::default();
        let Some(scope) = scope else { return };
        let read: File = std::fs::read(&self.path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        self.file.scope = scope;
        if read.scope != self.file.scope {
            return;
        }
        let now = crate::unix_secs();
        self.file.songs = read.songs.into_iter().filter(|(_, (_, at))| now.saturating_sub(*at) < BELIEVED).collect();
        for (id, (disliked, _)) in &self.file.songs {
            ratings.entries.insert(id.clone(), Entry::Ready(Some(if *disliked { SongRating::Dislike } else { SongRating::Indifferent })));
        }
    }

    /// A rating was read or changed.
    pub(super) fn changed(&mut self) {
        self.changed.get_or_insert_with(Instant::now);
    }

    /// Writes them once they've settled.
    pub(super) fn tick(&mut self, ratings: &Ratings) {
        if self.changed.is_none_or(|at| at.elapsed() < SETTLED) {
            return;
        }
        self.changed = None;
        let now = crate::unix_secs();
        let mut songs: HashMap<String, (bool, u64)> = HashMap::new();
        for (id, entry) in &ratings.entries {
            let (Entry::Ready(Some(rating)) | Entry::Confirmed(rating)) = entry else { continue };
            let disliked = match rating {
                SongRating::Like => continue,
                SongRating::Dislike => true,
                SongRating::Indifferent => false,
            };
            // As it was: since when it was. (Read again only once it's not believed.)
            let at = self.file.songs.get(id).filter(|(was, _)| *was == disliked).map_or(now, |(_, at)| *at);
            songs.insert(id.clone(), (disliked, at));
        }
        if songs.len() > KEEP {
            let mut times: Vec<u64> = songs.values().map(|(_, at)| *at).collect();
            times.sort_unstable_by(|a, b| b.cmp(a));
            let oldest = times[KEEP];
            songs.retain(|_, (_, at)| *at > oldest);
        }
        self.file.songs = songs;
        let Ok(json) = serde_json::to_vec(&self.file) else { return };
        let tmp = self.path.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, &self.path)) {
            log::warn!("couldn't keep the ratings: {e}");
        }
    }
}
