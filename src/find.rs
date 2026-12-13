//! Find in a song list: what the box above a list narrows it to (the songs that match), and
//! the order it's sorted in. Rows keep their numbers in the whole list, for selecting and
//! removing. Explicit songs, when hidden, are left out here too.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::model::{Card, Track};
use crate::nav::{LibTab, Page};

/// Lists shorter than this are easy enough to look through: no box.
const MIN_SONGS: usize = 12;
/// How many lists' sorts are remembered; the ones sorted longest ago are forgotten first.
const KEEP_SORTS: usize = 100;

/// The order a list is shown in. `Default` is the list's own: a playlist's, or most
/// recent first in History, Liked songs, Downloads and the Library grids.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum Sort {
    #[default]
    Default,
    /// A to Z.
    Title,
    /// Z to A (the Library grids).
    TitleDesc,
    Artist,
    Album,
    /// Shortest first.
    Duration,
    /// The list's own order turned around: oldest first, where it comes newest first.
    Reversed,
}

/// What's being looked for, in one list at a time: another list starts empty. Sorts
/// are each list's own, and remembered.
#[derive(Default)]
pub struct ListFind {
    pub(crate) page: Option<Page>,
    pub(crate) query: String,
    pub hide_explicit: bool,
    /// Each list's sort but the default, by [`list_id`]; the most recently sorted first.
    pub sorts: Vec<(String, Sort)>,
    /// A list whose sort waits until all of it is in.
    held: Option<Page>,
    /// The last answer: looking through thousands of songs every frame shows.
    memo: RefCell<Option<Memo>>,
    /// The Library grid's last order, the same way: its sort, its cards and their order.
    card_memo: RefCell<Option<(Sort, CardsKey, Vec<usize>)>>,
}

/// Which cards, in which order: where they're kept, how many, and their titles' hash.
type CardsKey = (usize, usize, u64);

struct Memo {
    query: String,
    hide_explicit: bool,
    sort: Sort,
    list: ListKey,
    found: Found,
}

/// The rows a narrowed or sorted list shows, in the order shown. Shared rather than
/// copied: the list, its find box and the selection bar can each ask for them every frame.
#[derive(Clone)]
pub struct Found {
    pub rows: Arc<[usize]>,
    /// Tells these rows from others (their hash, made once with them): a drag among them
    /// goes by it, and ends when they change.
    pub key: u64,
}

/// Which songs, in which order: where they're kept, and every id, one after another with
/// their lengths. Checked id by id, so a song moved, removed or put in another's place is
/// never missed, and no two lists are taken for each other. Several times quicker than
/// hashing them all.
struct ListKey {
    at: usize,
    ids: Vec<u8>,
    lens: Vec<u32>,
}

impl ListKey {
    fn of(tracks: &[Track]) -> Self {
        let mut ids = Vec::with_capacity(tracks.iter().map(|t| t.id.len()).sum());
        for t in tracks {
            ids.extend_from_slice(t.id.as_bytes());
        }
        Self { at: tracks.as_ptr() as usize, ids, lens: tracks.iter().map(|t| t.id.len() as u32).collect() }
    }

    /// `tracks` are still these songs, in this order, where they were.
    fn is(&self, tracks: &[Track]) -> bool {
        if self.at != tracks.as_ptr() as usize || self.lens.len() != tracks.len() {
            return false;
        }
        let mut rest = self.ids.as_slice();
        tracks.iter().zip(&self.lens).all(|(t, &n)| match rest.split_at_checked(n as usize) {
            Some((id, after)) => {
                rest = after;
                same_id(&t.id, id)
            }
            None => false,
        })
    }
}

/// `id` is `was`. Ids of 8 to 16 bytes (a video's has 11) as two 8-byte words that
/// overlap, which covers every byte without a call to compare them.
fn same_id(id: &str, was: &[u8]) -> bool {
    let id = id.as_bytes();
    if id.len() != was.len() {
        return false;
    }
    if (8..=16).contains(&id.len()) {
        id.first_chunk::<8>() == was.first_chunk() && id.last_chunk::<8>() == was.last_chunk()
    } else {
        id == was
    }
}

impl ListFind {
    /// The rows of `tracks` to show on `page`, in the order shown; `None` when it's
    /// neither narrowed nor sorted.
    #[cfg_attr(not(ytm_mobile), allow(dead_code, reason = "the phone's lists"))]
    pub fn rows(&self, page: &Page, tracks: &[Track]) -> Option<Vec<usize>> {
        self.found(page, tracks).map(|f| f.rows.to_vec())
    }

    /// [`Self::rows`], shared: worked out again only when the list, what's looked for,
    /// its sort or hiding explicit songs changes.
    pub fn found(&self, page: &Page, tracks: &[Track]) -> Option<Found> {
        let asked = if self.page.as_ref() == Some(page) { self.query.as_str() } else { "" };
        let sort = self.sort(page);
        if asked.trim().is_empty() && sort == Sort::Default && !(self.hide_explicit && tracks.iter().any(|t| t.explicit)) {
            return None;
        }
        let mut memo = self.memo.borrow_mut();
        if let Some(m) = memo.as_ref().filter(|m| m.query == asked && m.hide_explicit == self.hide_explicit && m.sort == sort && m.list.is(tracks)) {
            return Some(m.found.clone());
        }
        let query = fold(asked);
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut rows: Vec<usize> = tracks.iter().enumerate().filter(|(_, t)| !(self.hide_explicit && t.explicit) && matches(t, &words)).map(|(i, _)| i).collect();
        sort_rows(&mut rows, tracks, sort);
        let mut key = DefaultHasher::new();
        rows.hash(&mut key);
        let found = Found { rows: rows.into(), key: key.finish() };
        *memo = Some(Memo { query: asked.to_owned(), hide_explicit: self.hide_explicit, sort, list: ListKey::of(tracks), found: found.clone() });
        Some(found)
    }

    /// All of `tracks` in the order `page` sorts them, for its Play button; `None` when
    /// it isn't sorted.
    pub fn sorted(&self, page: &Page, tracks: &[Track]) -> Option<Vec<usize>> {
        let sort = self.sort(page);
        (sort != Sort::Default).then(|| {
            let mut rows: Vec<usize> = (0..tracks.len()).collect();
            sort_rows(&mut rows, tracks, sort);
            rows
        })
    }

    /// Something is looked for in `page`'s list.
    pub fn searching(&self, page: &Page) -> bool {
        self.page.as_ref() == Some(page) && !self.query.trim().is_empty()
    }

    /// `page`'s list is shown in another order than its own.
    pub fn reordered(&self, page: &Page) -> bool {
        self.sort(page) != Sort::Default
    }

    /// How `page`'s list is sorted.
    pub fn sort(&self, page: &Page) -> Sort {
        if self.held.as_ref() == Some(page) {
            return Sort::Default;
        }
        list_id(page).and_then(|id| self.sorts.iter().find(|(k, _)| *k == id)).map_or(Sort::Default, |(_, s)| *s)
    }

    /// Sort `page`'s list, remembered for next time.
    pub fn set_sort(&mut self, page: &Page, sort: Sort) {
        let Some(id) = list_id(page) else { return };
        self.sorts.retain(|(k, _)| *k != id);
        if sort != Sort::Default {
            self.sorts.insert(0, (id, sort));
            self.sorts.truncate(KEEP_SORTS);
        }
    }

    /// `held`: `page`'s list is still coming in, so it keeps its own order for now (and
    /// plays as it arrives).
    pub fn hold(&mut self, page: &Page, held: bool) {
        if held {
            self.held = Some(page.clone());
        } else if self.held.as_ref() == Some(page) {
            self.held = None;
        }
    }

    /// `page`'s list is held in its own order for now.
    pub fn holding(&self, page: &Page) -> bool {
        self.held.as_ref() == Some(page)
    }

    /// The Library grid on `page` in its sorted order, as indices into `cards`.
    pub fn cards(&self, page: &Page, cards: &[Card]) -> Vec<usize> {
        let mut rows: Vec<usize> = (0..cards.len()).collect();
        let sort = self.sort(page);
        if !matches!(sort, Sort::Title | Sort::TitleDesc) {
            return rows;
        }
        let mut titles = DefaultHasher::new();
        for c in cards {
            c.title.hash(&mut titles);
        }
        let list = (cards.as_ptr() as usize, cards.len(), titles.finish());
        let mut memo = self.card_memo.borrow_mut();
        if let Some((_, _, rows)) = memo.as_ref().filter(|(s, l, _)| *s == sort && *l == list) {
            return rows.clone();
        }
        match sort {
            Sort::Title => rows.sort_by_cached_key(|&i| fold(&cards[i].title)),
            _ => rows.sort_by_cached_key(|&i| std::cmp::Reverse(fold(&cards[i].title))),
        }
        *memo = Some((sort, list, rows.clone()));
        rows
    }

    /// Opens `page`'s box (another page's query is dropped): how many songs it looks
    /// through, or `None` when the list is short enough to do without one.
    pub fn shown(&mut self, page: &Page, tracks: &[Track]) -> Option<usize> {
        let total = tracks.iter().filter(|t| !(self.hide_explicit && t.explicit)).count();
        if self.page.as_ref() != Some(page) {
            self.page = Some(page.clone());
            self.query.clear();
        }
        (total >= MIN_SONGS || !self.query.is_empty()).then_some(total)
    }

    /// What's typed in `page`'s box.
    #[cfg_attr(not(ytm_mobile), allow(dead_code, reason = "the phone's find box"))]
    pub fn query(&self, page: &Page) -> &str {
        if self.page.as_ref() == Some(page) { &self.query } else { "" }
    }

    /// Type in `page`'s box.
    #[cfg_attr(not(ytm_mobile), allow(dead_code, reason = "the phone's find box"))]
    pub fn set_query(&mut self, page: &Page, query: String) {
        self.page = Some(page.clone());
        self.query = query;
    }
}

/// The orders `page`'s list can be shown in, its own order first. None for an album, which
/// keeps its track order.
pub fn sort_options(page: &Page) -> Vec<(Sort, &'static str)> {
    // Lists that come newest first can turn around. Loading YouTube Music's own sorts just to
    // look can't be used: past the first 100 songs its pages come back unsorted. (Your own
    // playlists use its menu instead, which saves the order: see `saved_sort_pill`.)
    let (own, newest_first) = match page {
        Page::Playlist(id) if id == crate::lists::LIKED_MUSIC => (crate::tr!("ui-recently-liked"), true),
        Page::Playlist(_) => (crate::tr!("ui-custom-order"), false),
        Page::Library(LibTab::Songs) => (crate::tr!("ui-recently-liked"), true),
        Page::Library(LibTab::Saved) => (crate::tr!("ui-recently-added"), true),
        Page::Library(LibTab::History) => (crate::tr!("ui-recently-played"), true),
        Page::Library(LibTab::Uploads) => (crate::tr!("ui-recently-added"), true),
        Page::Library(LibTab::Downloads) => (crate::tr!("ui-newest-first"), true),
        Page::Library(LibTab::Playlists | LibTab::Albums | LibTab::Artists | LibTab::Podcasts) => return vec![(Sort::Default, crate::tr!("ui-recent")), (Sort::Title, "A–Z"), (Sort::TitleDesc, "Z–A")],
        _ => return Vec::new(),
    };
    let mut options = vec![(Sort::Default, own)];
    if newest_first {
        options.push((Sort::Reversed, crate::tr!("ui-oldest-first")));
    }
    options.extend([(Sort::Title, crate::tr!("ui-title")), (Sort::Artist, crate::tr!("ui-artist")), (Sort::Album, crate::tr!("ui-album")), (Sort::Duration, crate::tr!("ui-duration"))]);
    options
}

/// Where a list's sort is remembered: a playlist by its id (Liked Music is "LM"), a
/// Library tab by its name. Albums keep their track order and aren't sorted.
fn list_id(page: &Page) -> Option<String> {
    let tab = match page {
        Page::Playlist(id) => return Some(id.clone()),
        Page::Library(LibTab::Songs) => crate::lists::LIKED_MUSIC,
        Page::Library(LibTab::Saved) => "library-songs",
        Page::Library(LibTab::History) => "history",
        Page::Library(LibTab::Uploads) => "uploads",
        Page::Library(LibTab::Downloads) => "downloads",
        Page::Library(LibTab::Playlists) => "playlists",
        Page::Library(LibTab::Albums) => "albums",
        Page::Library(LibTab::Artists) => "artists",
        Page::Library(LibTab::Podcasts) => "podcasts",
        _ => return None,
    };
    Some(tab.to_owned())
}

/// Put `rows` of `tracks` in `sort`'s order. Each song's key is made once, and songs
/// alike keep the list's own order. Songs without an artist, album or length go last.
fn sort_rows(rows: &mut [usize], tracks: &[Track], sort: Sort) {
    match sort {
        Sort::Default => {}
        Sort::Reversed => rows.reverse(),
        Sort::Duration => rows.sort_by_key(|&i| tracks[i].duration.unwrap_or(u32::MAX)),
        Sort::TitleDesc => rows.sort_by_cached_key(|&i| std::cmp::Reverse(fold(&tracks[i].title))),
        Sort::Title | Sort::Artist | Sort::Album => rows.sort_by_cached_key(|&i| {
            let t = &tracks[i];
            let by = match sort {
                Sort::Artist => t.artists.first().map(|a| fold(&a.name)),
                Sort::Album => t.album.as_ref().map(|a| fold(&a.name)),
                _ => None,
            };
            (sort != Sort::Title && by.is_none(), by, fold(&t.title))
        }),
    }
}

/// Lowercase without accents, so "Été" sorts among the e's.
pub fn fold(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;
    s.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

/// The rows a Shift-click picks: from `from` to `to` in the order on screen (`shown`, or
/// the whole list when that's `None`). Just `to` when `from` isn't on show.
pub fn run(shown: Option<&[usize]>, from: usize, to: usize) -> Vec<usize> {
    let Some(s) = shown else { return (from.min(to)..=from.max(to)).collect() };
    match (s.iter().position(|&r| r == from), s.iter().position(|&r| r == to)) {
        (Some(a), Some(b)) => s[a.min(b)..=a.max(b)].to_vec(),
        _ => vec![to],
    }
}

/// Whether every word of `query` is somewhere in `text`, case and accents aside. An empty
/// query matches everything.
pub fn has_words(text: &str, query: &str) -> bool {
    let text = fold(text);
    fold(query).split_whitespace().all(|w| text.contains(w))
}

/// Settings' search: every word is in `text` or the name of its section, as it's spelt there or in either
/// spelling. As spelt, so a word half typed ("colou") still finds "colours". `words` are
/// lowercase.
pub fn words_match(words: &[String], section: &str, text: &str) -> bool {
    words_in(words, section, text, false)
}

/// [`words_match`] for a theme's card. Its description is prose, which has a short word
/// inside a longer one often ("mini" in "Minimal"), so there a short word must be a
/// whole one.
pub fn theme_match(words: &[String], section: &str, text: &str) -> bool {
    words_in(words, section, text, true)
}

fn words_in(words: &[String], section: &str, text: &str, whole: bool) -> bool {
    let (section, text) = (section.to_lowercase(), text.to_lowercase());
    let (section_one, text_one) = (one_spelling(&section), one_spelling(&text));
    words.iter().enumerate().all(|(i, w)| {
        let (one, last) = (one_spelling(w), i + 1 == words.len());
        let found = |s: &&String, w: &str| if whole { word_in(s, w, last) } else { s.contains(w) };
        [&section, &text].iter().any(|s| found(s, w)) || [&section_one, &text_one].iter().any(|s| found(s, &one))
    })
}

/// Whether `w` is in `s`, a short word as a whole one there, or with an "s", unless it's
/// the `last` word, which may be half typed: then as the start of one.
fn word_in(s: &str, w: &str, last: bool) -> bool {
    if w.len() > 4 || !w.chars().all(|c| c.is_ascii_alphanumeric()) {
        return s.contains(w);
    }
    s.split(|c: char| !c.is_alphanumeric()).any(|t| if last { t.starts_with(w) } else { t == w || t.strip_suffix('s') == Some(w) })
}

/// British and American spellings as one, so "centred" finds "Centered" and "color"
/// finds "Colours".
fn one_spelling(s: &str) -> String {
    s.replace("centred", "centered").replace("centre", "center").replace("colour", "color")
}

/// Every word (folded) is somewhere in the song's title, artists or album, accents aside.
fn matches(t: &Track, words: &[&str]) -> bool {
    let title = fold(&t.title);
    let artists: Vec<String> = t.artists.iter().map(|a| fold(&a.name)).collect();
    let album = t.album.as_ref().map(|a| fold(&a.name));
    words.iter().all(|w| title.contains(w) || artists.iter().any(|a| a.contains(w)) || album.as_ref().is_some_and(|a| a.contains(w)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{KEEP_SORTS, LibTab, ListFind, Page, Sort, Track, has_words, run, same_id};
    use crate::model::{Card, Link, Target};

    /// The playlist picker's search: each word anywhere in the name, case and accents aside.
    #[test]
    fn a_playlist_is_found_by_any_of_its_words() {
        assert!(has_words("Chill Évening Mix", ""));
        assert!(has_words("Chill Évening Mix", "mix evening"));
        assert!(has_words("Chill Évening Mix", "  CHILL  "));
        assert!(!has_words("Chill Évening Mix", "chill morning"));
    }

    fn link(name: &str) -> Link {
        Link { name: name.into(), id: None }
    }

    fn track(title: &str, artist: &str, album: &str) -> Track {
        Track { id: title.into(), title: title.into(), artists: vec![link(artist)], album: Some(link(album)), ..Default::default() }
    }

    fn songs() -> Vec<Track> {
        vec![track("Around the World", "Daft Punk", "Homework"), track("Levitating", "Dua Lipa", "Future Nostalgia"), track("One More Time", "Daft Punk", "Discovery"), track("ÉTÉ", "Angèle", "Brol")]
    }

    fn find(query: &str) -> Option<Vec<usize>> {
        let f = ListFind { page: Some(Page::Playlist("a".into())), query: query.into(), ..Default::default() };
        f.rows(&Page::Playlist("a".into()), &songs())
    }

    #[test]
    fn finds_by_title_artist_and_album() {
        assert_eq!(find("levitating"), Some(vec![1]));
        assert_eq!(find("daft"), Some(vec![0, 2]));
        assert_eq!(find("Discovery"), Some(vec![2]));
    }

    #[test]
    fn every_word_has_to_match_but_anywhere() {
        assert_eq!(find("punk time"), Some(vec![2]));
        assert_eq!(find("punk levitating"), Some(vec![]));
    }

    #[test]
    fn case_doesnt_matter_in_any_alphabet() {
        assert_eq!(find("été"), Some(vec![3]));
        assert_eq!(find("ANGÈLE"), Some(vec![3]));
    }

    #[test]
    fn nothing_typed_leaves_the_list_whole() {
        assert_eq!(find(""), None);
        assert_eq!(find("   "), None);
    }

    #[test]
    fn it_belongs_to_one_list() {
        let f = ListFind { page: Some(Page::Playlist("a".into())), query: "daft".into(), ..Default::default() };
        assert_eq!(f.rows(&Page::Playlist("b".into()), &songs()), None);
    }

    #[test]
    fn hidden_explicit_songs_are_left_out() {
        let mut tracks = songs();
        tracks[2].explicit = true;
        let page = Page::Playlist("a".into());
        let mut f = ListFind { page: Some(page.clone()), query: String::new(), hide_explicit: true, ..Default::default() };
        assert_eq!(f.rows(&page, &tracks), Some(vec![0, 1, 3]));
        f.query = "daft".into();
        assert_eq!(f.rows(&page, &tracks), Some(vec![0]));
        // Another list's search doesn't apply, but hiding still does.
        assert_eq!(f.rows(&Page::Playlist("b".into()), &tracks), Some(vec![0, 1, 3]));
        assert_eq!(f.rows(&page, &songs()[..2]), Some(vec![0]));
    }

    #[test]
    fn rows_are_kept_until_the_list_changes_even_in_place() {
        let page = Page::Playlist("a".into());
        let f = ListFind { page: Some(page.clone()), hide_explicit: true, ..Default::default() };
        let mut tracks = songs();
        tracks[1].explicit = true;
        let first = f.found(&page, &tracks).unwrap();
        assert_eq!(*first.rows, [0, 2, 3]);
        // Asked again with nothing changed: the same rows, shared, not worked out again.
        let again = f.found(&page, &tracks).unwrap();
        assert!(Arc::ptr_eq(&first.rows, &again.rows));
        assert_eq!(first.key, again.key);
        // A song dragged to the top: the same list where it was, as long, other rows.
        let at = tracks.as_ptr();
        let dragged = tracks.remove(3);
        tracks.insert(0, dragged);
        assert_eq!(tracks.as_ptr(), at);
        let moved = f.found(&page, &tracks).unwrap();
        assert_eq!(*moved.rows, [0, 1, 3]);
        assert_ne!(moved.key, first.key);
        // A song put in another's place, its id as long.
        tracks[3] = Track { explicit: true, ..track("One More Tim3", "Daft Punk", "Discovery") };
        assert_eq!(f.rows(&page, &tracks), Some(vec![0, 1]));
    }

    #[test]
    fn ids_are_told_apart_by_every_byte() {
        for id in ["", "a", "abcdefg", "abcdefgh", "dQw4w9WgXcQ", "abcdefghijklmnop", "abcdefghijklmnopq"] {
            assert!(same_id(id, id.as_bytes()));
            for i in 0..id.len() {
                let mut other = id.as_bytes().to_vec();
                other[i] ^= 1;
                assert!(!same_id(id, &other), "{id:?}, byte {i}");
            }
            assert!(!same_id(id, &[id.as_bytes(), b"x"].concat()));
        }
    }

    fn sorted(sort: Sort, query: &str, tracks: &[Track]) -> Option<Vec<usize>> {
        let page = Page::Playlist("a".into());
        let mut f = ListFind { page: Some(page.clone()), query: query.into(), ..Default::default() };
        f.set_sort(&page, sort);
        f.rows(&page, tracks)
    }

    #[test]
    fn sorts_by_title_artist_album_and_length() {
        let mut tracks = songs();
        for (t, secs) in tracks.iter_mut().zip([300, 200, 320, 180]) {
            t.duration = Some(secs);
        }
        // Accents don't count: "ÉTÉ" is among the e's, before "Levitating".
        assert_eq!(sorted(Sort::Title, "", &tracks), Some(vec![0, 3, 1, 2]));
        assert_eq!(sorted(Sort::TitleDesc, "", &tracks), Some(vec![2, 1, 3, 0]));
        // One artist's songs by title.
        assert_eq!(sorted(Sort::Artist, "", &tracks), Some(vec![3, 0, 2, 1]));
        assert_eq!(sorted(Sort::Album, "", &tracks), Some(vec![3, 2, 1, 0]));
        assert_eq!(sorted(Sort::Duration, "", &tracks), Some(vec![3, 1, 0, 2]));
        assert_eq!(sorted(Sort::Default, "", &tracks), None);
        assert_eq!(sorted(Sort::Reversed, "", &tracks), Some(vec![3, 2, 1, 0]));
        // Found songs turn around too.
        assert_eq!(sorted(Sort::Reversed, "daft", &tracks), Some(vec![2, 0]));
        // Nor in what's looked for.
        assert_eq!(sorted(Sort::Default, "ete", &tracks), Some(vec![3]));
    }

    #[test]
    fn songs_without_an_album_or_length_go_last() {
        let mut tracks = songs();
        tracks[3].album = None;
        assert_eq!(sorted(Sort::Album, "", &tracks), Some(vec![2, 1, 0, 3]));
        tracks[1].duration = Some(10);
        assert_eq!(sorted(Sort::Duration, "", &tracks), Some(vec![1, 0, 2, 3]));
    }

    #[test]
    fn found_songs_are_sorted_too() {
        assert_eq!(sorted(Sort::Title, "daft", &songs()), Some(vec![0, 2]));
        assert_eq!(sorted(Sort::TitleDesc, "daft", &songs()), Some(vec![2, 0]));
    }

    #[test]
    fn each_list_keeps_its_own_sort() {
        let (a, b) = (Page::Playlist("a".into()), Page::Library(LibTab::History));
        let mut f = ListFind::default();
        f.set_sort(&a, Sort::Title);
        f.set_sort(&b, Sort::Duration);
        assert_eq!((f.sort(&a), f.sort(&b)), (Sort::Title, Sort::Duration));
        // Albums keep their track order.
        f.set_sort(&Page::Album("c".into()), Sort::Title);
        assert_eq!(f.sort(&Page::Album("c".into())), Sort::Default);
        // Back to the default is forgotten, and only so many are remembered.
        f.set_sort(&a, Sort::Default);
        assert_eq!(f.sorts.len(), 1);
        for i in 0..KEEP_SORTS {
            f.set_sort(&Page::Playlist(i.to_string()), Sort::Album);
        }
        assert_eq!(f.sorts.len(), KEEP_SORTS);
        assert_eq!(f.sort(&b), Sort::Default);
    }

    #[test]
    fn a_list_coming_in_keeps_its_own_order() {
        let page = Page::Playlist("a".into());
        let mut f = ListFind::default();
        f.set_sort(&page, Sort::Title);
        f.hold(&page, true);
        assert_eq!(f.rows(&page, &songs()), None);
        assert!(!f.reordered(&page));
        f.hold(&page, false);
        assert_eq!(f.rows(&page, &songs()), Some(vec![0, 3, 1, 2]));
    }

    #[test]
    fn play_takes_the_whole_list_sorted() {
        let page = Page::Playlist("a".into());
        let mut f = ListFind { page: Some(page.clone()), query: "daft".into(), ..Default::default() };
        assert_eq!(f.sorted(&page, &songs()), None);
        f.set_sort(&page, Sort::TitleDesc);
        assert_eq!(f.sorted(&page, &songs()), Some(vec![2, 1, 3, 0]));
    }

    #[test]
    fn a_shift_click_picks_the_rows_between_on_screen() {
        // In the list's own order: the numbers between.
        assert_eq!(run(None, 4, 1), vec![1, 2, 3, 4]);
        // Sorted: the rows between as they're shown, not the numbers between.
        let shown = [5, 0, 3, 1, 4];
        assert_eq!(run(Some(&shown), 0, 4), vec![0, 3, 1, 4]);
        assert_eq!(run(Some(&shown), 1, 5), vec![5, 0, 3, 1]);
        // From a row no longer on show: just the one clicked.
        assert_eq!(run(Some(&shown), 2, 3), vec![3]);
    }

    fn card(title: &str) -> Card {
        Card { title: title.into(), subtitle: String::new(), thumbs: vec![], target: Target::Playlist(title.into()), round: false, links: vec![], album: None }
    }

    #[test]
    fn library_grids_sort_and_follow_their_cards() {
        let page = Page::Library(LibTab::Playlists);
        let mut f = ListFind::default();
        let mut cards = vec![card("chill"), card("Été"), card("bangers")];
        assert_eq!(f.cards(&page, &cards), vec![0, 1, 2]);
        f.set_sort(&page, Sort::Title);
        assert_eq!(f.cards(&page, &cards), vec![2, 0, 1]);
        f.set_sort(&page, Sort::TitleDesc);
        assert_eq!(f.cards(&page, &cards), vec![1, 0, 2]);
        // A renamed playlist isn't left in its old place.
        cards[1].title = "Aardvark".into();
        assert_eq!(f.cards(&page, &cards), vec![0, 2, 1]);
    }

    #[test]
    fn artist_grid_sorts_by_name() {
        let page = Page::Library(LibTab::Artists);
        let mut f = ListFind::default();
        let cards = vec![card("Radiohead"), card("ABBA"), card("Zappa")];
        f.set_sort(&page, Sort::Title);
        assert_eq!(f.sort(&page), Sort::Title);
        assert_eq!(f.cards(&page, &cards), vec![1, 0, 2]);
    }
}
