//! The first songs of the playlists Home shows as panels, kept from one launch to the next:
//! the feed doesn't send them, and each takes the whole playlist's first page to read.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::model::Track;

/// How long they're shown before they're read again: the mixes among them change daily.
const FRESH: u64 = 6 * 60 * 60;

/// Whose they are: the account and its channel (`Backend::playlist_cache_scope`).
type Scope = Option<(String, String)>;

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct File {
    scope: Scope,
    /// By playlist: its first songs, and when they were read (Unix seconds).
    lists: HashMap<String, (Vec<Track>, u64)>,
}

pub(super) struct Previews {
    path: PathBuf,
    file: File,
}

impl Previews {
    pub(super) fn new() -> Self {
        Self { path: crate::data_dir().join("previews.json"), file: File::default() }
    }

    /// `scope` signed in (or no one): what was read for it lately isn't asked for again.
    pub(super) fn recall(&mut self, scope: Scope) {
        let read: File = std::fs::read(&self.path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        self.file.lists = if read.scope == scope { read.lists } else { HashMap::new() };
        self.file.scope = scope;
        let now = crate::unix_secs();
        self.file.lists.retain(|_, (_, at)| now.saturating_sub(*at) < FRESH);
    }

    pub(super) fn get(&self, id: &str) -> Option<&[Track]> {
        self.file.lists.get(id).map(|(tracks, _)| tracks.as_slice())
    }

    /// `id`'s first songs came (none: they couldn't be had, which isn't kept).
    pub(super) fn insert(&mut self, id: String, tracks: Vec<Track>) {
        self.file.lists.insert(id, (tracks, crate::unix_secs()));
    }

    /// Writes them, once the last one asked for came.
    pub(super) fn save(&self) {
        let lists = self.file.lists.iter().filter(|(_, (tracks, _))| !tracks.is_empty()).map(|(id, l)| (id.clone(), l.clone())).collect();
        let Ok(json) = serde_json::to_vec(&File { scope: self.file.scope.clone(), lists }) else { return };
        let tmp = self.path.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, &self.path)) {
            log::warn!("couldn't keep Home's previews: {e}");
        }
    }
}
