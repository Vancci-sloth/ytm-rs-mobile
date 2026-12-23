//! A page's songs, with what tells their list from what it was before: anything worked out
//! from all of them (a total, a count, whether they're all downloaded) is kept until the
//! list changes, instead of going through thousands of songs every frame.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

use super::Page;
use super::find::{Found, ListFind};
use crate::model::Track;

/// Something that holds lists of songs, numbered anew each time it's borrowed to be changed.
/// Borrowing it is what counts, not what's done with it: a change can't be missed, not even
/// one that leaves as many songs in the same place in memory. No two of these ever share a
/// number.
pub struct Versioned<T> {
    value: T,
    version: u64,
}

fn next_version() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl<T> Versioned<T> {
    pub fn version(&self) -> u64 {
        self.version
    }

    /// `list`, one of those kept in here.
    pub fn tracks<'a>(&'a self, list: &'a [Track]) -> Tracks<'a> {
        Tracks { list, version: self.version }
    }
}

impl<T: Default> Default for Versioned<T> {
    fn default() -> Self {
        Self { value: T::default(), version: next_version() }
    }
}

impl<T> Deref for Versioned<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Versioned<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.version = next_version();
        &mut self.value
    }
}

/// A list of songs kept in a [`Versioned`].
#[derive(Clone, Copy)]
pub struct Tracks<'a> {
    list: &'a [Track],
    version: u64,
}

impl Deref for Tracks<'_> {
    type Target = [Track];

    fn deref(&self) -> &[Track] {
        self.list
    }
}

impl Tracks<'_> {
    /// `make`'s answer about these songs, worked out again only once their list changes, or
    /// `with`: whatever else the answer depends on. The last one for each `what` is kept.
    pub fn once<T: Clone + Send + Sync + 'static>(self, ctx: &egui::Context, what: &'static str, with: impl Hash, make: impl FnOnce() -> T) -> T {
        /// The version, which of its lists, and `with`.
        type Key = (u64, usize, usize, u64);
        let id = egui::Id::unique(("tracks-once", what));
        let mut rest = DefaultHasher::new();
        with.hash(&mut rest);
        let key: Key = (self.version, self.list.as_ptr() as usize, self.list.len(), rest.finish());
        if let Some((_, kept)) = ctx.data(|d| d.get_temp::<(Key, T)>(id)).filter(|(k, _)| *k == key) {
            return kept;
        }
        let made = make();
        ctx.data_mut(|d| d.insert_temp(id, (key, made.clone())));
        made
    }

    /// [`ListFind::found`], without going through the songs to see that its last answer
    /// still holds.
    pub fn found(self, ctx: &egui::Context, find: &ListFind, page: &Page) -> Option<Found> {
        self.once(ctx, "found", (find.query(page), find.hide_explicit, find.sort(page) as u8), || find.found(page, self.list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn songs(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| Track { id: (*id).to_owned(), duration: Some(60), ..Track::default() }).collect()
    }

    fn total(list: &Versioned<Vec<Track>>, ctx: &egui::Context, runs: &std::cell::Cell<usize>) -> u32 {
        let tracks = list.tracks(list);
        tracks.once(ctx, "test-total", (), || {
            runs.set(runs.get() + 1);
            tracks.iter().filter_map(|t| t.duration).sum()
        })
    }

    #[test]
    fn an_answer_is_kept_until_the_list_changes() {
        let (ctx, runs) = (egui::Context::default(), std::cell::Cell::new(0));
        let mut list = Versioned::<Vec<Track>>::default();
        *list = songs(&["a", "b"]);
        assert_eq!((total(&list, &ctx, &runs), total(&list, &ctx, &runs)), (120, 120));
        assert_eq!(runs.get(), 1);
        // In place: as many songs, where they were.
        list[1].duration = Some(30);
        assert_eq!(total(&list, &ctx, &runs), 90);
        list.push(songs(&["c"]).remove(0));
        assert_eq!(total(&list, &ctx, &runs), 150);
        assert_eq!(runs.get(), 3);
        // Reading isn't a change.
        assert_eq!(list.first().map(|t| t.id.as_str()), Some("a"));
        assert_eq!(total(&list, &ctx, &runs), 150);
        assert_eq!(runs.get(), 3);
    }

    #[test]
    fn two_lists_are_never_taken_for_each_other() {
        let (mut a, mut b) = (Versioned::<Vec<Track>>::default(), Versioned::<Vec<Track>>::default());
        assert_ne!(a.version(), b.version());
        a.clear();
        b.clear();
        assert_ne!(a.version(), b.version());
    }

    #[test]
    fn what_else_it_depends_on_counts_too() {
        let ctx = egui::Context::default();
        let mut list = Versioned::<Vec<Track>>::default();
        *list = songs(&["a", "b"]);
        let at = |id: &str| {
            let tracks = list.tracks(&list);
            tracks.once(&ctx, "test-at", id, || tracks.iter().position(|t| t.id == id))
        };
        assert_eq!((at("b"), at("a"), at("z")), (Some(1), Some(0), None));
    }

    #[test]
    fn finding_in_a_list_follows_its_changes() {
        let ctx = egui::Context::default();
        let page = Page::Playlist("PL1".to_owned());
        let mut find = ListFind::default();
        let mut list = Versioned::<Vec<Track>>::default();
        *list = songs(&["a", "b", "c"]);
        list[1].title = "Moon".to_owned();
        let rows = |find: &ListFind, list: &Versioned<Vec<Track>>| list.tracks(list).found(&ctx, find, &page).map(|f| f.rows.to_vec());
        assert_eq!(rows(&find, &list), None);
        find.set_query(&page, "moon".to_owned());
        assert_eq!(rows(&find, &list), Some(vec![1]));
        list.extend(songs(&["d"]).into_iter().map(|t| Track { title: "Moonlight".to_owned(), ..t }));
        assert_eq!(rows(&find, &list), Some(vec![1, 3]));
        list[0].explicit = true;
        find.set_query(&page, String::new());
        assert_eq!(rows(&find, &list), None);
        find.hide_explicit = true;
        assert_eq!(rows(&find, &list), Some(vec![1, 2, 3]));
    }
}
