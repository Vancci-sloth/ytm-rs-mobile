//! Song ratings as YouTube Music has them, asked for a few at a time for what's on show
//! (the rows, the song playing) and kept: the player's dislike button, and the hearts
//! and dislikes on song rows (`ui::ratings`, and the phone's).

use std::collections::{HashMap, HashSet};

use crate::backend::{Backend, Req};
use crate::ytm::SongRating;

pub(crate) const MAX_READS: usize = 3;
pub(crate) const READ_GAP: f64 = 0.2;
pub(crate) const RETRY_DELAY: f64 = 2.0;
/// Ratings kept for rows that have scrolled away.
pub(crate) const KEEP: usize = 2000;
/// Seconds before coming back to the window asks for the ratings on show again.
pub(crate) const REFRESH_AFTER: f64 = 600.0;

pub(crate) enum Entry {
    Reading { round: u64, retry_on_failure: bool },
    RetryAt(f64),
    Ready(Option<SongRating>),
    Confirmed(SongRating),
}

/// Answers are kept after their rows scroll away, so scrolling back doesn't ask again,
/// up to [`KEEP`] of them. Requests for scrolled-away tracks still count toward the limit
/// until they finish.
#[derive(Default)]
pub struct Ratings {
    pub(crate) entries: HashMap<String, Entry>,
    pub(crate) in_flight: HashSet<u64>,
    round: u64,
    next_read: f64,
    /// The song playing and its generation, whose rating is always wanted.
    pub playing: Option<(String, u64)>,
    refreshed_at: f64,
}

impl Ratings {
    pub fn reset(&mut self) {
        self.entries.clear();
        self.in_flight.clear();
        self.next_read = 0.0;
        self.playing = None;
    }

    /// When the window regains focus, refresh both rating sources at most every
    /// [`REFRESH_AFTER`]. The caller reloads Liked Music when this returns true.
    pub fn refresh_if_stale(&mut self, now: f64) -> bool {
        if now - self.refreshed_at >= REFRESH_AFTER {
            self.refresh();
            self.refreshed_at = now;
            return true;
        }
        false
    }

    pub fn invalidate(&mut self, id: &str) {
        self.entries.remove(id);
    }

    pub fn confirm(&mut self, id: &str, rating: SongRating) {
        // An older read can still finish, but its round no longer matches this entry.
        self.entries.insert(id.to_owned(), Entry::Confirmed(rating));
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
    }

    /// `id`'s rating, read back after a change shown for it didn't go (a music video left
    /// as it was by an unlike of both versions): over what was shown. No rating read: read
    /// again when shown.
    pub fn read_back(&mut self, id: &str, rating: Option<SongRating>) {
        match rating {
            Some(rating) => self.confirm(id, rating),
            None => self.invalidate(id),
        }
    }

    /// Whether `id` should show as liked. A rating changed here, or a like or dislike read
    /// back, overrides the Liked Music cache, which may not have finished loading. A read
    /// with no rating doesn't: Liked Music lists a liked music video under its song
    /// version, which itself reads as unrated.
    pub fn is_liked(&self, id: &str, liked: &HashSet<String>) -> bool {
        match self.entries.get(id) {
            Some(Entry::Confirmed(rating) | Entry::Ready(Some(rating @ (SongRating::Like | SongRating::Dislike)))) => *rating == SongRating::Like,
            _ => liked.contains(id),
        }
    }

    /// What a song row shows for `id`. As with [`Self::is_liked`], a read with no rating
    /// leaves Liked Music's heart showing.
    pub fn shown(&self, id: &str, liked: &HashSet<String>) -> Option<SongRating> {
        match self.entries.get(id) {
            Some(Entry::Ready(Some(SongRating::Indifferent))) if liked.contains(id) => None,
            _ => self.get(id),
        }
    }

    pub fn get(&self, id: &str) -> Option<SongRating> {
        match self.entries.get(id) {
            Some(Entry::Ready(rating)) => *rating,
            Some(Entry::Confirmed(rating)) => Some(*rating),
            _ => None,
        }
    }

    pub fn finish(&mut self, video_id: String, round: u64, rating: Option<SongRating>, now: f64) {
        self.in_flight.remove(&round);
        if let Some(&Entry::Reading { round: current, retry_on_failure }) = self.entries.get(&video_id)
            && round == current
        {
            let entry = if rating.is_none() && retry_on_failure {
                Entry::RetryAt(now + RETRY_DELAY)
            } else {
                Entry::Ready(rating)
            };
            self.entries.insert(video_id, entry);
        }
    }

    fn request(&mut self, backend: &Backend, video_id: String, now: f64, retry_on_failure: bool) {
        self.round += 1;
        self.in_flight.insert(self.round);
        self.entries.insert(video_id.clone(), Entry::Reading { round: self.round, retry_on_failure });
        self.next_read = now + READ_GAP;
        backend.request(Req::SongRating { video_id, round: self.round });
    }

    /// Ask for the next of `wanted` without a rating yet, a few at a time and spaced out.
    /// When to look again, in seconds, if there's more to ask for.
    pub fn sync(&mut self, backend: &Backend, now: f64, wanted: &[String]) -> Option<f64> {
        if self.entries.len() > KEEP {
            self.entries.retain(|id, entry| matches!(entry, Entry::Reading { .. }) || wanted.contains(id));
        }
        if self.in_flight.len() >= MAX_READS {
            return None;
        }
        // The overlay reports one upload at a time. The player goes first and large
        // lists only ask for rows on screen, spaced out even when scrolling.
        let mut next_retry = f64::INFINITY;
        let next = wanted.iter().find_map(|id| match self.entries.get(id) {
            None => Some((id, true)),
            Some(Entry::RetryAt(at)) if *at <= now => Some((id, false)),
            Some(Entry::RetryAt(at)) => {
                next_retry = next_retry.min(*at);
                None
            }
            _ => None,
        });
        if let Some((id, retry_on_failure)) = next {
            if now >= self.next_read {
                self.request(backend, id.clone(), now, retry_on_failure);
                Some(READ_GAP)
            } else {
                Some(self.next_read - now)
            }
        } else if next_retry.is_finite() {
            Some(next_retry.max(self.next_read) - now)
        } else {
            None
        }
    }
}

