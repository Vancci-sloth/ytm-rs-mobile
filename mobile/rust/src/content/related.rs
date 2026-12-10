//! Now playing's Related panel (the desktop's `ui/related.rs`): similar songs, playlists
//! and artists for the song playing, from its Related tab (`MPTR…`), asked for when the
//! panel shows another song than last time.

use serde_json::{Value, json};

use super::Content;
use crate::backend::Req;
use crate::model::{Card, Shelf, Target, Track};

#[derive(Debug, Default, PartialEq)]
pub(super) enum Load {
    #[default]
    Loading,
    Ready,
    Empty,
    Failed,
}

#[derive(Default)]
pub(super) struct State {
    video: Option<String>,
    generation: u64,
    epoch: u64,
    load: Load,
    shelves: Vec<Shelf>,
}

impl State {
    fn sync_account(&mut self, epoch: u64) {
        if self.epoch != epoch {
            *self = Self { generation: self.generation, epoch, ..Default::default() };
        }
    }

    fn request(&mut self, video_id: String) -> Req {
        self.video = Some(video_id.clone());
        self.generation += 1;
        self.load = Load::Loading;
        self.shelves.clear();
        Req::Related { video_id, generation: self.generation, epoch: self.epoch }
    }

    fn on_page(&mut self, generation: u64, epoch: u64, current_epoch: u64, shelves: Option<Vec<Shelf>>) {
        self.sync_account(current_epoch);
        if generation != self.generation || epoch != self.epoch {
            return;
        }
        match shelves {
            None => self.load = Load::Failed,
            Some(s) if s.is_empty() => self.load = Load::Empty,
            Some(s) => {
                self.shelves = s;
                self.load = Load::Ready;
            }
        }
    }
}

impl Content {
    /// The panel for `video`, the song playing: asked for when it's another song.
    /// `{load, text, retry, shelves}`, the shelves as a mood page's.
    pub(crate) fn related(&mut self, video: &str, hide_explicit: bool) -> Value {
        self.related.sync_account(self.backend.api().epoch());
        if self.related.video.as_deref() != Some(video) {
            let req = self.related.request(video.to_owned());
            self.backend.request(req);
        }
        let shows = |t: &Track| !(hide_explicit && t.explicit);
        let cards = |cards: &[Card]| -> Vec<Card> { cards.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !shows(t))).cloned().collect() };
        let (load, text) = match self.related.load {
            Load::Loading => ("loading", Some(crate::tr!("player-loading-related"))),
            Load::Empty => ("empty", Some(crate::tr!("player-no-related"))),
            Load::Failed => ("failed", Some(crate::tr!("player-related-load-failed"))),
            Load::Ready => ("ready", None),
        };
        let shelves = if self.related.load == Load::Ready { self.shelves(&self.related.shelves, None, false, &shows, &cards) } else { Vec::new() };
        json!({ "load": load, "text": text, "retry": crate::tr!("ui-try-again"), "shelves": shelves })
    }

    /// Try again, after the panel failed.
    pub(crate) fn related_retry(&mut self) {
        if let Some(video) = self.related.video.clone() {
            let req = self.related.request(video);
            self.backend.request(req);
            self.changed();
        }
    }

    pub(super) fn on_related(&mut self, generation: u64, epoch: u64, shelves: Option<Vec<Shelf>>) {
        let current = self.backend.api().epoch();
        self.related.on_page(generation, epoch, current, shelves);
        self.changed();
    }
}
