//! Where the app is: its pages, the way back and forward through them, and the page it
//! opens on. The desktop window and the Android app go through the same rules.

use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id")]
pub enum Page {
    Home,
    Explore,
    /// A Moods & genres category, by its browse params.
    Mood(String),
    Library(LibTab),
    Search(String),
    Album(String),
    Playlist(String),
    Artist(String),
    Settings,
    /// Transfer from Spotify.
    Transfer,
    /// Listen together.
    Jam,
    /// Your Recap: the phone's, from its account page.
    Recap,
}

#[derive(Clone, Copy, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub enum LibTab {
    Playlists,
    /// Every song saved to the library (`LIBRARY_SONGS`), as the website's Songs.
    Saved,
    /// Liked songs: the Liked Music playlist.
    Songs,
    Albums,
    /// Subscribed artists.
    Artists,
    /// Saved podcast shows (with Settings › Playback › Show podcasts on).
    Podcasts,
    History,
    Uploads,
    /// Songs saved on this computer: played from their files, so offline and signed out too.
    Downloads,
}

impl LibTab {
    pub const ALL: [Self; 9] = [
        Self::Playlists, Self::Saved, Self::Songs, Self::Albums, Self::Artists,
        Self::Podcasts, Self::History, Self::Uploads, Self::Downloads,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Playlists => crate::tr!("nav-playlists"),
            Self::Saved => crate::tr!("nav-songs"),
            Self::Songs => crate::tr!("nav-liked-songs"),
            Self::Albums => crate::tr!("nav-albums"),
            Self::Artists => crate::tr!("nav-artists"),
            Self::Podcasts => crate::tr!("nav-podcasts"),
            Self::History => crate::tr!("nav-history"),
            Self::Uploads => crate::tr!("nav-uploads"),
            Self::Downloads => crate::tr!("settings-downloads"),
        }
    }
}

/// What Now playing shows beside the artwork.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum NpTab {
    Lyrics,
    UpNext,
    Related,
    Comments,
    /// Neither panel: just the artwork.
    Art,
}

impl NpTab {
    /// A tab's chip pressed: the tab, or back to the artwork when it's the one showing.
    pub fn picked(self, chip: NpTab) -> NpTab {
        if self == chip { NpTab::Art } else { chip }
    }
}

/// Settings › General › Window › Open on: the pages the app can start on, as saved and
/// as listed.
pub const START_PAGES: [(&str, Page); 11] = [
    ("home", Page::Home),
    ("explore", Page::Explore),
    ("library", Page::Library(LibTab::Playlists)),
    ("songs", Page::Library(LibTab::Saved)),
    ("liked", Page::Library(LibTab::Songs)),
    ("albums", Page::Library(LibTab::Albums)),
    ("artists", Page::Library(LibTab::Artists)),
    ("podcasts", Page::Library(LibTab::Podcasts)),
    ("history", Page::Library(LibTab::History)),
    ("uploads", Page::Library(LibTab::Uploads)),
    ("downloads", Page::Library(LibTab::Downloads)),
];

/// The page picked to open on, from the saved `start_page` key (Home for anything unknown).
pub fn start_choice(saved: &str) -> Page {
    START_PAGES.into_iter().find(|(k, ..)| *k == saved).map_or(Page::Home, |(.., p)| p)
}

/// The page the app opens on: the one picked, or Home when it can't show this time (the
/// account's Library signed out, Podcasts hidden). The pick itself stays for next time.
pub fn start_page(choice: &Page, logged_in: bool, podcasts: bool) -> Page {
    match choice {
        Page::Library(LibTab::Podcasts) if !podcasts => Page::Home,
        Page::Library(t) if !logged_in && *t != LibTab::Downloads => Page::Home,
        p => p.clone(),
    }
}

/// The page a link to `page` opens: an episode's show stands where a song's artist does,
/// and opens as the playlist it is.
pub fn opened(page: Page) -> Page {
    match page {
        Page::Artist(id) if crate::ytm::list_id(&id) != id => Page::Playlist(id),
        p => p,
    }
}

/// The pages behind the one shown, and ahead of it after going back. Unbounded, as the
/// browser's.
#[derive(Default)]
pub struct History {
    back: Vec<Page>,
    forward: Vec<Page>,
}

impl History {
    /// Go from `page` to `to`. False when it's the page already shown: that page refreshes
    /// instead, and history stays as it is.
    pub fn visit(&mut self, page: &mut Page, to: Page) -> bool {
        if *page == to {
            return false;
        }
        self.back.push(std::mem::replace(page, to));
        self.forward.clear();
        true
    }

    /// Back a page, if there is one behind.
    pub fn back(&mut self, page: &mut Page) -> bool {
        let Some(p) = self.back.pop() else { return false };
        self.forward.push(std::mem::replace(page, p));
        true
    }

    /// Forward a page, if back was gone.
    pub fn forward(&mut self, page: &mut Page) -> bool {
        let Some(p) = self.forward.pop() else { return false };
        self.back.push(std::mem::replace(page, p));
        true
    }

    /// A new branch from the page shown (a Show all opened): nothing ahead of it any more.
    pub fn clear_forward(&mut self) {
        self.forward.clear();
    }

    /// Whether there's a page to go back to.
    #[cfg_attr(not(ytm_mobile), allow(dead_code))]
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// A page that's gone (a deleted playlist): out of the history both ways, with no
    /// page left twice in a row where it stood between them.
    pub fn forget(&mut self, gone: &Page) {
        for pages in [&mut self.back, &mut self.forward] {
            pages.retain(|p| p != gone);
            pages.dedup();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib(t: LibTab) -> Page {
        Page::Library(t)
    }

    #[test]
    fn the_start_page_is_the_one_picked_when_it_can_show() {
        for (key, page) in START_PAGES {
            assert_eq!(start_choice(key), page, "{key}");
        }
        assert_eq!(start_choice(""), Page::Home);
        assert_eq!(start_choice("nowhere"), Page::Home);
        assert_eq!(start_page(&lib(LibTab::Playlists), true, false), lib(LibTab::Playlists));
        assert_eq!(start_page(&lib(LibTab::Playlists), false, false), Page::Home);
        assert_eq!(start_page(&lib(LibTab::Downloads), false, false), lib(LibTab::Downloads));
        assert_eq!(start_page(&Page::Explore, false, false), Page::Explore);
        assert_eq!(start_page(&lib(LibTab::Podcasts), true, false), Page::Home);
        assert_eq!(start_page(&lib(LibTab::Podcasts), true, true), lib(LibTab::Podcasts));
    }

    #[test]
    fn back_and_forward_go_as_a_browser_does() {
        let (mut h, mut page) = (History::default(), Page::Home);
        assert!(h.visit(&mut page, Page::Explore));
        assert!(h.visit(&mut page, Page::Album("a".into())));
        // The page already shown refreshes instead.
        assert!(!h.visit(&mut page, Page::Album("a".into())));
        assert!(h.back(&mut page));
        assert_eq!(page, Page::Explore);
        assert!(h.forward(&mut page));
        assert_eq!(page, Page::Album("a".into()));
        assert!(!h.forward(&mut page));
        // A new page drops what was ahead.
        assert!(h.back(&mut page));
        assert!(h.visit(&mut page, Page::Jam));
        assert!(!h.forward(&mut page));
        assert!(h.back(&mut page) && h.back(&mut page));
        assert_eq!(page, Page::Home);
        assert!(!h.back(&mut page) && !h.can_go_back());
    }

    #[test]
    fn a_page_gone_leaves_the_history() {
        let (mut h, mut page) = (History::default(), Page::Home);
        for p in [Page::Playlist("x".into()), Page::Home, Page::Playlist("x".into()), Page::Explore] {
            h.visit(&mut page, p);
        }
        h.forget(&Page::Playlist("x".into()));
        assert!(h.back(&mut page));
        assert_eq!(page, Page::Home);
        assert!(!h.back(&mut page));
    }

    #[test]
    fn pages_go_to_the_app_as_kind_and_id() {
        assert_eq!(serde_json::to_string(&Page::Home).unwrap(), r#"{"kind":"Home"}"#);
        assert_eq!(serde_json::to_string(&Page::Album("MPRE".into())).unwrap(), r#"{"kind":"Album","id":"MPRE"}"#);
        assert_eq!(serde_json::to_string(&lib(LibTab::Saved)).unwrap(), r#"{"kind":"Library","id":"Saved"}"#);
        assert_eq!(serde_json::from_str::<Page>(r#"{"kind":"Search","id":"q"}"#).unwrap(), Page::Search("q".into()));
        assert_eq!(NpTab::UpNext.picked(NpTab::UpNext), NpTab::Art);
        assert_eq!(NpTab::Art.picked(NpTab::Lyrics), NpTab::Lyrics);
    }
}
