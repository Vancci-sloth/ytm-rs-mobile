//! The pages' content as the desktop window keeps it (`ui::App`'s home, explore, mood,
//! search, artist and lists, `page_loaded`, `ui::responses`, `ui::actions`), without the
//! window: what each page has to show, what it asks the backend for and when, the answers
//! it takes, and what tapping something on it does. The app reads a page with `view` and
//! is told when that may have changed (`Event::Content`); what's tapped comes back as an
//! act (`act`, shaped like the desktop's `ui::Action`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::api::{Event, emit};
use crate::backend::{ArtistPage, ArtistReleaseLoad, Backend, Collection, Explore, Library, PlaylistChange, Req, Resp, SearchResults, SearchSection, UnlikeVersions};
use crate::find::{ListFind, Sort, sort_options};
use crate::jam::Cmd;
use crate::lists::{Arrival, Done, LIBRARY_SONGS, LIKED_MUSIC, Lists, Start, Taken, Unliked};
use crate::model::{Card, Chip, Shelf, ShelfKind, ShelfLook, Target, Track, browse_label, shelf_title};
use crate::nav::{LibTab, Page};
use crate::play::Play;
use crate::player::queue::{Entry, QueueFill};
use crate::ytm::{HomePage, MoodPage, Scope};

mod downloads;
mod edit;
mod export;
mod link;
pub(crate) mod player_menu;
mod playlists;
mod previews;
mod queue;
mod ratings;
mod related;
mod select;
mod suggest;
mod uploads;

/// Offline, the page is asked for again quietly: first after this, then twice as long
/// each time up to `ONLINE_WAIT_MOST` (the desktop's `ONLINE_WAIT_*`, #366).
const ONLINE_WAIT_FIRST: Duration = Duration::from_secs(5);
const ONLINE_WAIT_MOST: Duration = Duration::from_secs(60);
/// A request for Home's next shelves that hasn't come back by then is forgotten (it's
/// quiet, so a failure says nothing) and may be made again.
const HOME_MORE_FORGOTTEN: Duration = Duration::from_secs(20);
/// Quick picks grows by at most this many songs (`responses.rs`, `QuickPicksMore`).
const MORE_PICKS: usize = 24;
/// How many playlists' first songs are asked for at a time, for their panels on Home.
const PREVIEWS_AT_ONCE: usize = 2;
/// Last launch's name, picture and playlists, kept in the data folder (the desktop's
/// `account_cache`).
const ACCOUNT_CACHE: &str = "account.json";
/// Where last launch's Home is kept, as the desktop keeps its own.
const HOME_CACHE: &str = "home.json";

/// The last unfiltered Home feed, shown at launch until the new one arrives (the desktop's
/// `HomeCache`).
#[derive(serde::Serialize, serde::Deserialize)]
struct HomeCache {
    logged_in: bool,
    /// The content language and country it came in.
    hl: String,
    gl: String,
    chips: Vec<Chip>,
    shelves: Vec<Shelf>,
}

impl HomeCache {
    /// Writes it (`None` removes it) off the core's thread. A write started later always
    /// wins, and a half-written file is never left behind.
    fn store(dir: &std::path::Path, cache: Option<Self>) {
        static STARTED: AtomicU64 = AtomicU64::new(0);
        static WRITTEN: std::sync::Mutex<u64> = std::sync::Mutex::new(0);
        let n = STARTED.fetch_add(1, Ordering::Relaxed) + 1;
        let path = dir.join(HOME_CACHE);
        std::thread::spawn(move || {
            let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
            if *written > n {
                return;
            }
            *written = n;
            match cache.and_then(|c| serde_json::to_vec(&c).ok()) {
                Some(json) => {
                    let tmp = path.with_extension("json.tmp");
                    let _ = std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, &path));
                }
                None => {
                    let _ = std::fs::remove_file(&path);
                }
            }
        });
    }
}

/// How long a page that came isn't asked for again on going back to it (`still_fresh`), as
/// lists aren't (`lists::Lists::visit`). Pulled down, it always is.
const FRESH: Duration = Duration::from_secs(5 * 60);

/// The pages `FRESH` goes for, by name. History and the library change with what's played
/// and saved, so they're always asked for.
fn kept_page(page: &Page) -> Option<&'static str> {
    match page {
        Page::Home => Some("home"),
        Page::Explore => Some("explore"),
        Page::Artist(_) => Some("artist"),
        Page::Recap => Some("recap"),
        Page::Library(LibTab::Uploads) => Some("uploads"),
        _ => None,
    }
}

/// Counts changes to the pages, for the app to know a page may have changed: also from
/// outside the pages' lock (a sign-in page closing).
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Tell the app its page may have changed.
pub(crate) fn changed() {
    let revision = REVISION.fetch_add(1, Ordering::Relaxed) + 1;
    emit(Event::Content { revision });
}

/// What a toast's Undo can take back (`undo::Undo`): done here at once, and told to
/// YouTube Music once the toast goes.
enum Undo {
    /// A like taken away: the songs it unrates, which of them were liked, their rows in
    /// Liked songs, and what tells YouTube Music.
    Unlike { targets: Vec<String>, liked: Vec<String>, was: Unliked, send: Box<Req> },
    /// Rows taken out of a playlist.
    Removal { id: String, rows: Vec<Taken> },
    /// A playlist deleted, and its card in the library with its place.
    Delete { id: String, card: Option<Box<(usize, Card)>> },
    /// The queue as it was before a song came out of it, or it was cleared.
    Queue(crate::player::queue::Saved),
}

/// Which playlists the Add to playlist dialog ticks, and what its Done sent: the desktop's
/// (`lists::Ticks`), so ticks stay local until Done, as there.
use crate::lists::{Membership, Tick, Ticks};

/// A playlist row's box, for the app.
fn tick_name(tick: Tick) -> &'static str {
    match tick {
        Tick::On => "on",
        Tick::Off => "off",
        Tick::Unknown => "unknown",
    }
}

/// A dialog over the pages.
enum Dialog {
    /// Add to playlist: the songs, and the playlists ticked.
    PickPlaylist { tracks: Vec<Track>, ticks: Ticks },
    /// New playlist, with these songs in it.
    NewPlaylist { tracks: Vec<Track> },
    /// Settings › Storage › Clear cache, asked first (`Dialog::ConfirmClearCache`).
    ConfirmClearCache,
    /// Delete one of your playlists, asked first (`Dialog::ConfirmDelete`).
    ConfirmDelete { id: String, title: String },
    /// Songs YouTube Music didn't add as some were in the playlist already: add them anyway,
    /// or just the new ones (`Dialog::ConfirmAddDuplicates`). `duplicates`: the ones known there.
    ConfirmAddDuplicates { playlist_id: String, playlist_title: String, tracks: Vec<Track>, duplicates: Vec<String> },
    /// Delete an upload from your library, asked first (`Dialog::ConfirmDeleteUpload`).
    ConfirmDeleteUpload { entity: String, title: String },
    /// A song's length and credits (`Dialog::SongInfo`).
    SongInfo { track: Track, credits: SongCredits },
    /// Edit playlist (`Dialog::EditPlaylist`): the name, description and cover it had, and
    /// what Save does to the picture. The app keeps what's typed, and the visibility picked.
    EditPlaylist { id: String, title: String, description: String, thumbs: Vec<crate::model::Thumb>, cover: Option<edit::NewCover> },
    /// Collaborate (`Dialog::Collaborate`): `info` until it loads; `busy` while a change is
    /// on its way; `confirm_off` asks before turning it off (that removes the collaborators).
    Collaborate { id: String, info: Option<crate::ytm::Collaboration>, busy: bool, confirm_off: bool },
}

/// Song info's credits: none to ask for (an upload), on their way, or as they came.
enum SongCredits {
    None,
    Loading,
    Loaded(Vec<crate::ytm::Credit>),
    Failed,
}

/// The signed-in account as the app shows it: its name and picture, and its playlists
/// (the desktop's sidebar), as last launch left them until the account says.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct AccountCache {
    name: Option<String>,
    avatar: Option<String>,
    playlists: Vec<Card>,
}

/// Home's feed (the desktop's `HomeState`).
struct HomeState {
    chips: Vec<Chip>,
    shelves: Vec<Shelf>,
    continuation: Option<String>,
    /// When the next shelves were asked for, while they're on their way.
    loading_more: Option<Instant>,
    picks_loading: bool,
    /// Quick picks grew once: no more.
    picks_expanded: bool,
}

pub(crate) struct Content {
    backend: Backend,
    /// Now playing's Related panel (`related.rs`).
    related: related::State,
    /// The search box's suggestions (`suggest.rs`).
    suggest: suggest::State,
    link: link::State,
    /// Playlists kept at the top of Library › Playlists and Add to playlist, last pinned
    /// first (the desktop's `pinned`, kept in pinned.json).
    pinned: Vec<String>,
    /// Add to playlist's Done and the playlists made here (`playlists.rs`).
    mine: playlists::State,
    /// Upload music's batches so far, and how many are still going up (`uploads.rs`).
    upload_batch: u64,
    uploads_waiting: usize,
    logged_in: bool,
    /// The sign-in page is open (`App::signing_in`).
    signing_in: Arc<AtomicBool>,
    account_name: Option<String>,
    account_avatar: Option<String>,
    /// Last launch's playlists, until the library comes (`sidebar_cache`).
    playlists_cache: Option<Vec<Card>>,
    library: Option<Library>,
    history: Option<Vec<Track>>,
    /// The days History is filed under, each with the row it starts at.
    history_days: crate::ytm::HistoryDays,
    /// What YouTube Music gives of the account's Recap, for Your Recap.
    recap: Option<crate::ytm::Recap>,
    uploads: Option<Vec<Track>>,
    /// Songs picked on a list (`App::selection`).
    sel: select::Selection,
    /// The songs the account likes, from Liked songs as it loads and likes made here.
    liked: HashSet<String>,
    /// What the toast showing can still take back.
    undo: Option<Undo>,
    dialog: Option<Dialog>,
    /// A page to go to, said by an answer (a playlist just made): the frame goes there.
    go: Option<Page>,
    /// A toast that came while the unlike's showed: it shows once that one goes.
    toast_after_unlike: Option<String>,
    /// The subscription being changed (one at a time), and whether it subscribes.
    subscribing: Option<(String, bool)>,
    /// Each channel's last change: where it stands, and when YouTube Music answered.
    subscribed: std::collections::HashMap<String, (bool, Instant)>,
    page: Page,
    /// Numbers the page loads (`Backend::request_load`): only the page's own failure fails it.
    loads: u64,
    page_load: u64,
    home_load: u64,
    /// When each of the pages that keep a while last came (`kept_page`): gone back to
    /// before `FRESH` is over, they aren't asked for again.
    came: HashMap<&'static str, Instant>,
    /// The page has nothing to show yet and waits for it.
    loading: bool,
    load_failed: bool,
    offline: bool,
    online_wait: Duration,
    online_check: Option<Instant>,
    home: Option<HomeState>,
    home_loading: bool,
    /// The Home asked for is a mood chip's.
    home_mood: bool,
    explore: Option<Explore>,
    mood: Option<MoodPage>,
    search: Option<SearchResults>,
    /// The tab picked over a search's results, and that search (`App::search_scope`).
    search_scope: (String, Scope),
    /// A search's Library and Uploads tabs, once picked.
    scoped: Vec<SearchResults>,
    /// A search's Show all, open on that search's page and tab.
    search_all: Option<(String, Scope, SearchSection)>,
    artist: Option<ArtistPage>,
    lists: Lists,
    find: ListFind,
    /// A card's Play pressed before its list was here: it plays once it comes, unless
    /// the player called it off since (the count of its drops then).
    play_pending: Option<(Target, bool, u64)>,
    /// The song a pending play of a playlist starts at (a song tapped in its panel).
    play_pending_from: Option<String>,
    /// Play next / Add to queue of a card, waiting for its songs.
    queue_pending: Vec<(Target, bool)>,
    /// The first songs of the playlists Home shows as panels (`ShelfLook::Panels`), the
    /// ones still to ask for, and how many are on their way.
    previews: previews::Previews,
    previews_wanted: VecDeque<String>,
    previews_asked: HashSet<String>,
    previews_out: usize,
    hl: &'static str,
    /// The channels the account can act as, when they were last asked for, and the one
    /// being switched to (`App::channels`, `channels_asked`, `switching_to`).
    channels: Option<crate::backend::Channels>,
    channels_asked: Option<Instant>,
    switching_to: Option<String>,
    /// Song ratings for the rows on show and the song playing (`App::ratings`), and the
    /// rows' songs the app last said were on show.
    song_ratings: crate::song_ratings::Ratings,
    ratings_kept: ratings::Kept,
    rows_shown: Vec<String>,
    /// When the ratings may next ask for one: the event loop looks then.
    ratings_wake: Option<Instant>,
    /// Downloads under way, kept playlists, Library › Downloads (`downloads.rs`).
    dl: downloads::Downloads,
}

/// What an act asks of the frame around the pages.
#[derive(Default)]
pub(crate) struct Outcome {
    /// Go to this page.
    pub(crate) go: Option<Page>,
    /// Put this on the clipboard (Copy link).
    pub(crate) copy: Option<String>,
    /// The list it was about isn't here as the app has it: it's told again with its songs.
    pub(crate) stale: bool,
}

fn str_of<'a>(v: &'a Value, key: &str) -> anyhow::Result<&'a str> {
    v.get(key).and_then(Value::as_str).ok_or_else(|| anyhow::anyhow!("`{key}` missing"))
}

fn of<T: serde::de::DeserializeOwned>(v: &Value, key: &str) -> anyhow::Result<T> {
    Ok(serde_json::from_value(v.get(key).cloned().ok_or_else(|| anyhow::anyhow!("`{key}` missing"))?)?)
}

/// A search: signed out for one a transfer's Search button opened (`App::search_req`).
fn search_req(q: &str) -> Req {
    if crate::transfer_view::signed_out(q) { Req::SearchSignedOut(q.to_owned()) } else { Req::Search(q.to_owned()) }
}

/// A guest's song for the host (`jam::guest_action`): a song opened, its radio or mix,
/// or Add to queue add it to the room's queue; Play next puts it next.
fn guest_song(v: &Value) -> Option<Cmd> {
    let kind = v.get("type")?.as_str()?;
    let track: Track = match kind {
        "Open" => match serde_json::from_value(v.get("target")?.clone()).ok()? {
            Target::Song(t) => t,
            _ => return None,
        },
        "Radio" | "Mix" | "Enqueue" | "PlayNext" => serde_json::from_value(v.get("track")?.clone()).ok()?,
        _ => return None,
    };
    Some(if kind == "PlayNext" { Cmd::Next { track } } else { Cmd::Add { track } })
}

fn toast(text: impl Into<String>) {
    emit(Event::Player { json: json!({ "type": "Toast", "text": text.into() }).to_string() });
}

/// A song as a row shows it: the song, and its plays counted as the desktop words them.
fn row(t: &Track) -> Value {
    let mut v = serde_json::to_value(t).unwrap_or(Value::Null);
    if let (Some(n), Some(o)) = (t.plays, v.as_object_mut()) {
        o.insert("playsText".into(), json!(crate::tr!("status-plays", count = n, shown = crate::i18n::count(n))));
    }
    // Downloaded: the row's mark (`widgets::download_mark`).
    if crate::downloads::is_listed(t)
        && let Some(o) = v.as_object_mut()
    {
        o.insert("dl".into(), json!(true));
    }
    v
}

fn rows<'a>(tracks: impl IntoIterator<Item = &'a Track>) -> Value {
    Value::Array(tracks.into_iter().map(row).collect())
}

fn sort_key(s: Sort) -> &'static str {
    match s {
        Sort::Default => "Default",
        Sort::Title => "Title",
        Sort::TitleDesc => "TitleDesc",
        Sort::Artist => "Artist",
        Sort::Album => "Album",
        Sort::Duration => "Duration",
        Sort::Reversed => "Reversed",
    }
}

fn sort_of(key: &str) -> Sort {
    match key {
        "Title" => Sort::Title,
        "TitleDesc" => Sort::TitleDesc,
        "Artist" => Sort::Artist,
        "Album" => Sort::Album,
        "Duration" => Sort::Duration,
        "Reversed" => Sort::Reversed,
        _ => Sort::Default,
    }
}

/// The share link for `target`: on youtube.com with Settings › General › Sharing's
/// switch on (`link::share_url`).
fn share_url(target: &Target) -> String {
    crate::link::share_url(target, crate::settings::youtube_links())
}

/// `tracks` are `c`'s songs, all of them in its order, and each row of it has its id.
fn same_rows(c: &Collection, tracks: &[Track]) -> bool {
    c.tracks.len() == tracks.len() && c.set_ids.len() == tracks.len() && c.tracks.iter().zip(tracks).all(|(a, b)| a.id == b.id)
}

/// A menu row: its glyph (an icon's name, or none for the "↗" ones), its label and the
/// act it sends.
fn item(glyph: Option<&str>, label: &str, act: Value) -> Value {
    json!({ "glyph": glyph, "label": label, "act": act })
}

/// A lyric line's menu (`karaoke::copy_menu`): copy the line, when it has words, or all
/// the lyrics, as plain text without times.
pub(crate) fn lyric_menu(play: &Play, line: usize) -> Value {
    let mut items = Vec::new();
    if play.lyric_text(Some(line)).is_some() {
        items.push(item(Some("COPY"), crate::tr!("player-copy-lyric-line"), json!({ "type": "CopyLyricLine", "line": line })));
    }
    items.push(item(Some("COPY"), crate::tr!("player-copy-lyrics"), json!({ "type": "CopyLyrics" })));
    Value::Array(items)
}

fn divider() -> Value {
    json!({ "divider": true })
}

/// Pin to Listen again, or Unpin from it (`card_menu_contents`, `song_actions`).
fn speed_dial_item(target: &Value, pinned: bool) -> Value {
    let (glyph, label) = if pinned { ("PIN_OFF", crate::tr!("widget-unpin-speed-dial")) } else { ("PIN", crate::tr!("widget-pin-speed-dial")) };
    item(Some(glyph), label, json!({ "type": "SpeedDial", "target": target, "pin": !pinned }))
}

/// Where the Home sections hidden from their ⋮ menu are kept, under the desktop's key.
const HIDDEN_HOME: &str = "hidden_home_sections";

/// The Home sections hidden from their ⋮ menu, by their title as YouTube Music sends it
/// (`App::hidden_home`); Settings › General › Hidden on Home shows them again.
pub(crate) fn hidden_home() -> Vec<String> {
    crate::settings::get(HIDDEN_HOME).and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

/// Keep `titles` as the hidden sections; Home reads again.
pub(crate) fn set_hidden_home(titles: &[String]) {
    crate::settings::put(HIDDEN_HOME, serde_json::to_string(titles).unwrap_or_default());
    changed();
}

/// A description and Wikipedia's credit under it (`widgets::split_credit`): the text above
/// the credit, and the credit's pieces, each `{text, url}` (a link when it has an address).
fn description_json(d: Option<&str>) -> (Option<&str>, Value) {
    let Some(d) = d.map(str::trim).filter(|d| !d.is_empty()) else { return (None, Value::Array(Vec::new())) };
    let (body, credit) = crate::model::split_credit(d);
    let credit = credit.iter().filter(|(words, _)| !words.is_empty()).map(|(words, url)| json!({ "text": words, "url": url })).collect();
    (Some(body).filter(|b| !b.is_empty()), Value::Array(credit))
}

impl Content {
    pub(crate) fn new(backend: Backend, page: Page) -> Self {
        let logged_in = backend.is_logged_in();
        crate::ui::saved::reset(logged_in);
        // Last launch's name, picture and playlists, so they show at once; the account and
        // the library replace them when they come.
        let cache = logged_in.then(|| std::fs::read(account_cache(&backend)).ok().and_then(|b| serde_json::from_slice::<AccountCache>(&b).ok())).flatten().unwrap_or_default();
        if logged_in {
            // Opening on the Library asks for it, as visiting the page does.
            if !matches!(page, Page::Library(LibTab::Playlists | LibTab::Albums | LibTab::Artists | LibTab::Podcasts)) {
                backend.request(Req::Library);
            }
            backend.request(Req::Account);
            backend.warm_signed_in();
        }
        let dl = downloads::Downloads::new(&backend);
        uploads::clear_waiting(&backend);
        let pinned = std::fs::read(backend_pinned(&backend)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // Last launch's Home, so it shows at once; the one asked for replaces it.
        let locale = crate::settings::locale();
        let home = std::fs::read(backend.data_dir().join(HOME_CACHE))
            .ok()
            .and_then(|b| serde_json::from_slice::<HomeCache>(&b).ok())
            .filter(|c| c.logged_in == logged_in && c.hl == locale.hl && c.gl == locale.gl && !c.shelves.is_empty())
            .map(|c| HomeState { chips: c.chips, shelves: c.shelves, continuation: None, loading_more: None, picks_loading: false, picks_expanded: false });
        let mut content = Self {
            dl,
            backend,
            related: related::State::default(),
            suggest: suggest::State::default(),
            link: link::State::default(),
            pinned,
            mine: playlists::State::default(),
            upload_batch: 0,
            uploads_waiting: 0,
            logged_in,
            signing_in: Arc::new(AtomicBool::new(false)),
            account_name: cache.name,
            account_avatar: cache.avatar,
            playlists_cache: Some(cache.playlists).filter(|p| !p.is_empty()),
            library: None,
            history: None,
            history_days: Vec::new(),
            recap: None,
            uploads: None,
            sel: select::Selection::default(),
            liked: HashSet::new(),
            undo: None,
            dialog: None,
            go: None,
            toast_after_unlike: None,
            subscribing: None,
            subscribed: Default::default(),
            page,
            loads: 0,
            page_load: 0,
            home_load: 0,
            came: HashMap::new(),
            loading: false,
            load_failed: false,
            offline: false,
            online_wait: ONLINE_WAIT_FIRST,
            online_check: None,
            home,
            home_loading: false,
            home_mood: false,
            explore: None,
            mood: None,
            search: None,
            search_scope: Default::default(),
            scoped: Vec::new(),
            search_all: None,
            artist: None,
            lists: Lists::default(),
            find: ListFind::default(),
            play_pending: None,
            play_pending_from: None,
            previews: previews::Previews::new(),
            previews_wanted: VecDeque::new(),
            previews_asked: HashSet::new(),
            previews_out: 0,
            queue_pending: Vec::new(),
            hl: crate::settings::locale().hl,
            channels: None,
            channels_asked: None,
            switching_to: None,
            song_ratings: Default::default(),
            ratings_kept: ratings::Kept::new(),
            rows_shown: Vec::new(),
            ratings_wake: None,
        };
        content.ratings_kept.recall(content.backend.playlist_cache_scope(), &mut content.song_ratings);
        content.previews.recall(content.backend.playlist_cache_scope());
        content.want_previews();
        content
    }

    /// Something the pages show changed outside them (the Comments panel): read again.
    pub(crate) fn touch(&mut self) {
        self.changed();
    }

    /// Tell the app its page may have changed.
    fn changed(&mut self) {
        // Done added to playlists that had some of the songs: their questions, one by one,
        // once nothing else is open (`App::draw_dialog`).
        if self.dialog.is_none() {
            self.dialog = self.mine.done_adds.next_question();
        }
        changed();
    }

    /// A transfer finished: Liked Music and the library's playlists changed.
    pub(crate) fn transfer_done(&mut self) {
        if self.logged_in {
            self.backend.request(Req::Library);
        }
        self.request_liked(true);
    }

    /// Liked songs, for the hearts: loaded whenever signed in (`request_liked`).
    pub(crate) fn request_liked(&mut self, changed: bool) {
        if self.logged_in {
            self.load_list(LIKED_MUSIC, false, changed);
        }
    }

    /// A toast, unless an unlike's shows: then it waits for that one to go (`App::toast`).
    fn toast(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if self.undo.is_some() {
            self.toast_after_unlike = Some(msg);
            return;
        }
        self.settle();
        self.toast_after_unlike = None;
        toast(msg);
    }

    /// Likes made here show at once, in the hearts and in Liked songs as kept.
    fn set_liked(&mut self, tracks: &[Track], like: bool) {
        if like {
            self.download_kept(LIKED_MUSIC, tracks);
        }
        for t in tracks {
            if like {
                self.liked.insert(t.id.clone());
            } else {
                self.liked.remove(&t.id);
            }
        }
        self.lists.set_liked(tracks, like);
    }

    fn pending_unlikes(&self) -> &[String] {
        match &self.undo {
            Some(Undo::Unlike { targets, .. }) => targets,
            _ => &[],
        }
    }

    fn unliking_soon(&self, id: &str) -> bool {
        self.pending_unlikes().iter().any(|t| t == id)
    }

    /// A toast with an Undo: the one before goes, and what its Undo could take back stands.
    fn toast_undo(&mut self, msg: &str, undo: Undo) {
        self.settle();
        self.toast_after_unlike = None;
        self.undo = Some(undo);
        emit(Event::Player { json: json!({ "type": "Toast", "text": msg, "undo": true }).to_string() });
    }

    /// The page to go to that an answer said, once.
    pub(crate) fn take_go(&mut self) -> Option<Page> {
        self.go.take()
    }

    /// Likes of `tracks` taken away here at once, and from YouTube Music (by `send`) once
    /// the Undo is gone (`undo::unlike_soon`).
    fn unlike_soon(&mut self, tracks: Vec<Track>, send: Req) {
        let targets: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        if targets.iter().all(|id| self.unliking_soon(id)) {
            return;
        }
        self.rating(|id| targets.iter().any(|t| t == id));
        // Settings › Song ratings › Unlike notices off: no toast, and no Undo to wait for.
        if !crate::settings::flag("ratings_unlike_notices", true) {
            self.set_liked(&tracks, false);
            self.backend.request(send);
            return;
        }
        let liked = tracks.iter().filter(|t| self.liked.contains(&t.id)).map(|t| t.id.clone()).collect();
        let was = self.lists.unliking(&tracks);
        self.set_liked(&tracks, false);
        self.toast_undo(crate::tr!("status-removed-liked"), Undo::Unlike { targets, liked, was, send: Box::new(send) });
    }

    /// A song unticked in the Add to playlist dialog: out of playlist `id` at once, and out
    /// of YouTube Music's once the Undo is gone (`collections::untick`).
    fn untick(&mut self, id: String, track: &Track) {
        let taken = self.take_track_from_playlist(&id, track);
        self.toast_undo(crate::tr!("status-removed-playlist"), Undo::Removal { id, rows: taken });
    }

    /// Rows out of your own playlist at once, and out of YouTube Music's once the Undo is
    /// gone (`actions::remove_playlist_rows`).
    fn remove_playlist_rows(&mut self, playlist: String, rows: &[usize]) {
        let Some(c) = self.lists.collection_mut(&playlist) else { return };
        let taken = crate::lists::taken(c, rows);
        c.remove_rows(rows);
        self.lists.edits.remove(&playlist, &items(&taken));
        self.toast_undo(crate::tr!("status-removed-playlist"), Undo::Removal { id: playlist, rows: taken });
    }

    /// Where `row` is in your own playlist as kept, unless that one waits to be deleted
    /// (`collections::own_row_in`); signed in, and not in someone else's jam.
    fn own_row(&self, row: &crate::player::queue::Row, play: &Play) -> Option<usize> {
        if !self.logged_in || play.jam_guest() || matches!(&self.undo, Some(Undo::Delete { id, .. }) if *id == row.playlist) {
            return None;
        }
        let c = &self.lists.get(&row.playlist)?.c;
        if !c.owned || c.is_album {
            return None;
        }
        c.set_ids.iter().position(|s| s.as_deref() == Some(row.set_id.as_str()))
    }

    /// Remove from playlist for a song's menu (`widgets::PlaylistRemove`): row `row` of
    /// your own playlist shown, or the queue's song `entry` played from a row of yours.
    pub(crate) fn remove_act(&self, row: Option<usize>, entry: Option<usize>, play: &Play) -> Option<Value> {
        if let Some(i) = entry {
            let row = play.read(|p| p.queue.entries.get(i).and_then(|e| e.row.clone()))?;
            self.own_row(&row, play)?;
            return Some(json!({ "type": "RemoveQueuedFromPlaylist", "playlist": row.playlist, "setId": row.set_id }));
        }
        let (i, id) = (row?, self.page_list()?);
        let c = &self.lists.get(id)?.c;
        (self.logged_in && c.owned && !c.is_album).then(|| json!({ "type": "RemoveFromPlaylist", "playlist": id, "rows": [i] }))
    }

    /// With `Duplicates::Ask`, YouTube Music adds none if it has some already, and the
    /// listener is asked (`collections::add_to_playlist`, issue #339).
    /// `done`: Add to playlist's Done sent it, which told of it already.
    fn add_to_playlist(&mut self, playlist_id: String, tracks: &[Track], duplicates: crate::ytm::Duplicates, done: bool) {
        self.lists.added(&playlist_id, tracks);
        // Kept downloaded: they're downloaded at once, as liked songs are.
        self.added_to_kept(&playlist_id, tracks);
        self.backend.request(Req::AddToPlaylist { playlist_id, tracks: tracks.to_vec(), duplicates, done });
    }

    /// YouTube Music added none of `tracks`, as some are in the playlist already: out of it
    /// here again, and the listener chooses (`collections::already_in_playlist`). `from_done`:
    /// Add to playlist's Done sent it, maybe with adds to other playlists, whose questions
    /// come one by one.
    fn already_in_playlist(&mut self, playlist_id: String, tracks: Vec<Track>, from_done: bool) {
        let video_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        self.lists.add_failed(&playlist_id, &video_ids);
        // Which ones: one song is that song; of more, the ones a playlist kept whole here
        // lists (it may be out of date, so none found names none).
        let duplicates: Vec<String> = match (&tracks[..], self.lists.get(&playlist_id).filter(|o| o.complete)) {
            ([t], _) => vec![t.title.clone()],
            (_, Some(o)) => tracks.iter().filter(|t| o.c.tracks.iter().any(|s| s.id == t.id)).map(|t| t.title.clone()).collect(),
            (_, None) => Vec::new(),
        };
        let playlist_title = self
            .library
            .as_ref()
            .and_then(|l| l.playlists.iter().find(|c| matches!(&c.target, Target::Playlist(p) if *p == playlist_id)))
            .map(|c| c.title.clone())
            .or_else(|| self.lists.get(&playlist_id).map(|o| o.c.title.clone()))
            .unwrap_or_default();
        // Another dialog open meanwhile stays: the answer is a toast instead. The Add to
        // playlist dialog gives way to the question for several songs, which ones are there
        // being the question; for one, it's ticked, and that says it's there.
        match &self.dialog {
            None => self.dialog = Some(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates }),
            // Done's question waits for the dialog open to close (`changed`).
            _ if from_done => self.mine.done_adds.ask_later(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates }),
            Some(Dialog::PickPlaylist { tracks: picked, .. })
                if picked.len() > 1 && picked.len() == tracks.len() && picked.iter().all(|p| tracks.iter().any(|t| t.id == p.id)) =>
            {
                self.dialog = Some(Dialog::ConfirmAddDuplicates { playlist_id, playlist_title, tracks, duplicates });
            }
            _ => self.toast(crate::tr!("status-not-added-duplicates", title = playlist_title.as_str(), count = tracks.len())),
        }
    }

    /// The playlists songs can go in, pinned ones first, the query's (`playlists_to_add_to`).
    fn playlists_to_add_to(&self, query: &str) -> Vec<&Card> {
        let cards = self.library.as_ref().map_or(&[][..], |l| &l.playlists[..]);
        crate::lists::pinned_first(&self.pinned, cards, 0..cards.len())
            .into_iter()
            .map(|i| &cards[i])
            .filter(|c| matches!(&c.target, Target::Playlist(id) if id.starts_with("PL")))
            .filter(|c| query.trim().is_empty() || crate::find::has_words(&c.title, query))
            .collect()
    }

    /// The dialog open, as JSON for the app: `{kind: "PickPlaylist", rows: [{id, title,
    /// sub, thumbs, tick}], empty}`, `{kind: "NewPlaylist"}`, or null. `query`: the dialog's search.
    pub(crate) fn dialog_view(&self, query: &str) -> Value {
        match &self.dialog {
            None => self.download_dialog().unwrap_or(Value::Null),
            Some(Dialog::NewPlaylist { .. }) => json!({ "kind": "NewPlaylist" }),
            Some(Dialog::EditPlaylist { title, description, thumbs, cover, .. }) => edit::edit_view(title, description, thumbs, cover.as_ref()),
            Some(Dialog::Collaborate { info, busy, confirm_off, .. }) => edit::collaborate_view(info.as_ref(), *busy, *confirm_off),
            Some(Dialog::SongInfo { track, credits }) => json!({
                "kind": "SongInfo",
                "title": track.title,
                "artists": track.artist_line(),
                "duration": track.duration.map(crate::player::fmt_time),
                "credits": match credits {
                    SongCredits::None => json!("none"),
                    SongCredits::Loading => json!("loading"),
                    SongCredits::Failed => json!("failed"),
                    SongCredits::Loaded(c) => json!(c.iter().map(|c| json!({ "role": c.role, "names": c.names })).collect::<Vec<_>>()),
                },
            }),
            Some(Dialog::ConfirmClearCache) => {
                let body = match crate::settings::cache_known() {
                    Some(n) => crate::tr!("dialog-cache-freed-size", size = crate::cache::size_text(n)),
                    None => crate::tr!("dialog-cache-frees-space").to_owned(),
                };
                json!({
                    "kind": "Confirm", "title": crate::tr!("dialog-clear-cache-title"), "body": body,
                    "ok": crate::tr!("settings-clear"), "name": crate::tr!("settings-clear-cache"), "act": { "type": "ClearCache" },
                })
            }
            // Of several songs, adding just the new ones is the likely answer.
            Some(Dialog::ConfirmAddDuplicates { playlist_title, tracks, duplicates, .. }) => {
                let body = duplicates_body(playlist_title, duplicates);
                let anyway = json!({ "type": "AddDuplicates", "add": true });
                if tracks.len() > 1 {
                    json!({
                        "kind": "Confirm", "title": crate::tr!("dialog-add-duplicates-title"), "body": body, "danger": false,
                        "ok": crate::tr!("dialog-skip-duplicates"), "name": crate::tr!("dialog-skip-duplicates"), "act": { "type": "AddDuplicates", "add": false },
                        "middle": { "label": crate::tr!("dialog-add-anyway"), "act": anyway },
                    })
                } else {
                    json!({
                        "kind": "Confirm", "title": crate::tr!("dialog-add-duplicates-title"), "body": body, "danger": false,
                        "ok": crate::tr!("dialog-add-anyway"), "name": crate::tr!("dialog-add-anyway"), "act": anyway,
                    })
                }
            }
            Some(Dialog::ConfirmDeleteUpload { title, .. }) => json!({
                "kind": "Confirm", "title": crate::tr!("dialog-delete-upload-title"),
                "body": crate::tr!("dialog-delete-upload-body", title = title.as_str()),
                "ok": crate::tr!("ui-delete"), "name": crate::tr!("dialog-delete-upload"), "act": { "type": "DeleteUploadConfirmed" },
            }),
            Some(Dialog::ConfirmDelete { title, .. }) => json!({
                "kind": "Confirm", "title": crate::tr!("dialog-delete-playlist-title"),
                "body": crate::tr!("dialog-delete-playlist-body", title = title.as_str()),
                "ok": crate::tr!("ui-delete"), "name": crate::tr!("dialog-delete-playlist"), "act": { "type": "DeleteConfirmed" },
            }),
            Some(Dialog::PickPlaylist { ticks, .. }) => {
                let rows: Vec<Value> = self
                    .playlists_to_add_to(query)
                    .into_iter()
                    .filter_map(|c| match &c.target {
                        Target::Playlist(id) => Some(json!({ "id": id, "title": c.title, "sub": c.subtitle, "thumbs": c.thumbs, "tick": tick_name(ticks.tick(id)) })),
                        _ => None,
                    })
                    .collect();
                json!({ "kind": "PickPlaylist", "empty": rows.is_empty() && !query.trim().is_empty(), "rows": rows })
            }
        }
    }

    /// Songs about to be rated anew while an unlike waits for its Undo: it doesn't go for
    /// them, but goes now for the rest (`undo::rating`).
    fn rating(&mut self, rated: impl Fn(&str) -> bool) {
        if !self.pending_unlikes().iter().any(|id| rated(id)) {
            return;
        }
        let Some(Undo::Unlike { targets, .. }) = self.undo.take() else { return };
        emit(Event::Player { json: json!({ "type": "ToastGone" }).to_string() });
        let (keep, rest): (Vec<_>, Vec<_>) = targets.into_iter().partition(|id| rated(id));
        if rest.is_empty() {
            return;
        }
        let versions = UnlikeVersions { keep: keep.into_iter().collect(), ..Default::default() };
        self.backend.request(Req::LikeMany { video_ids: rest, like: false, versions });
    }

    /// The Undo is gone: the unlike stands, and YouTube Music is told (`undo::settle`).
    fn settle(&mut self) {
        if let Some(req) = self.take_undo_request() {
            self.backend.request(req);
        }
    }

    fn take_undo_request(&mut self) -> Option<Req> {
        Some(match self.undo.take()? {
            Undo::Queue(_) => return None,
            Undo::Unlike { send, .. } => *send,
            Undo::Removal { id, rows } => Req::RemoveFromPlaylist { items: items(&rows), playlist_id: id },
            Undo::Delete { id, .. } => {
                // Deleted for good: one made here isn't kept listed.
                self.mine.made.retain(|(c, _)| !matches!(&c.target, Target::Playlist(p) if *p == id));
                Req::DeletePlaylist(id)
            }
        })
    }

    /// The same, waited for: signing out can't leave it to go after (`settle_now`).
    fn settle_now(&mut self) {
        if self.undo.is_some() {
            emit(Event::Player { json: json!({ "type": "ToastGone" }).to_string() });
        }
        if let Some(req) = self.take_undo_request() {
            self.backend.request_now(req);
        }
    }

    /// The toast's Undo: what it took away comes back as it was.
    fn undo(&mut self, play: &Play) {
        let Some(u) = self.undo.take() else { return };
        emit(Event::Player { json: json!({ "type": "ToastGone" }).to_string() });
        match u {
            Undo::Queue(saved) => self.queue_back(saved, play),
            Undo::Unlike { liked, was, .. } => {
                self.liked.extend(liked);
                self.lists.unlike_undone(was);
            }
            Undo::Removal { id, rows } => {
                // Unticked in the Add to playlist dialog, still open: ticked again.
                if let Some(Dialog::PickPlaylist { tracks, ticks }) = &mut self.dialog
                    && tracks.first().is_some_and(|x| rows.iter().any(|t| t.track.id == x.id))
                {
                    ticks.put_back(&id);
                }
                self.lists.put_back(&id, rows);
            }
            Undo::Delete { card, .. } => match (self.library.as_mut(), card) {
                (Some(l), Some(c)) => {
                    let (i, card) = *c;
                    l.playlists.insert(i.min(l.playlists.len()), card);
                }
                // Not among the cards shown: it comes back with the library.
                _ => {
                    if self.logged_in {
                        self.backend.request(Req::Library);
                    }
                }
            },
        }
    }

    /// One of your playlists deleted, with an Undo while its toast shows (`delete_soon`):
    /// out of the library at once, and off its page.
    fn delete_soon(&mut self, id: String) -> Option<Page> {
        let card = self.library.as_mut().and_then(|l| {
            let i = l.playlists.iter().position(|c| matches!(&c.target, Target::Playlist(p) if *p == id))?;
            Some(Box::new((i, l.playlists.remove(i))))
        });
        let leave = (self.page == Page::Playlist(id.clone())).then_some(Page::Library(LibTab::Playlists));
        self.toast_undo(crate::tr!("status-playlist-deleted"), Undo::Delete { id, card });
        leave
    }

    /// Unliked elsewhere too (the other of a song and its music video): out of the hearts
    /// and Liked songs (`other_half_unliked`).
    fn other_half_unliked(&mut self, ids: impl IntoIterator<Item = String>) {
        for id in ids {
            self.liked.remove(&id);
            let listed = self.lists.get(LIKED_MUSIC).and_then(|o| o.c.tracks.iter().find(|t| t.id == id).cloned());
            if let Some(t) = listed {
                self.set_liked(&[t], false);
                self.lists.edits.confirm_likes(std::slice::from_ref(&id), &[]);
            }
        }
    }

    /// A playlist changed (`responses::on_playlist_changed`): the library lists it anew,
    /// and a copy kept here loads again.
    fn playlist_changed(&mut self, id: String, change: PlaylistChange) {
        self.backend.request(Req::Library);
        if change == PlaylistChange::Removed {
            self.lists.edits.confirm_removal(&id);
        }
        // Kept for going back (or playing): reload it. What YouTube Music still lists after
        // a removal is dropped as it arrives.
        if self.lists.known(&id) {
            self.load_list(&id, false, true);
        }
        match change {
            PlaylistChange::SavedToLibrary => self.toast(crate::tr!("status-library-saved")),
            PlaylistChange::RemovedFromLibrary => self.toast(crate::tr!("status-library-removed")),
            PlaylistChange::Added => self.toast(crate::tr!("status-playlist-added")),
            PlaylistChange::Updated => self.toast(crate::tr!("status-playlist-updated")),
            PlaylistChange::Sorted => self.toast(crate::tr!("status-playlist-sorted")),
            PlaylistChange::SortFailed => self.toast(crate::tr!("status-playlist-sort-failed")),
            // Their earlier toasts offer Undo.
            PlaylistChange::Removed | PlaylistChange::Deleted => {}
        }
        if change == PlaylistChange::Deleted {
            self.kept_deleted(&id);
        }
    }

    /// Where a channel stands on an artist page asked for at `asked`: as the page says,
    /// unless a change under way, or answered since, says otherwise (`Subscriptions::shown`).
    fn subscribed_shown(&self, channel: &str, says: bool, asked: Instant) -> bool {
        match (&self.subscribing, self.subscribed.get(channel)) {
            (Some((c, on)), _) if c == channel => *on,
            (_, Some(&(on, at))) if asked < at => on,
            _ => says,
        }
    }

    /// The account, for the top bar and Settings › Account, as JSON: `{signedIn,
    /// signingIn, name, avatar}`.
    pub(crate) fn account(&self) -> Value {
        json!({
            "signedIn": self.logged_in,
            "signingIn": self.signing_in.load(Ordering::Relaxed),
            "name": self.account_name,
            "avatar": self.account_avatar,
        })
    }

    /// Keep the account as it shows now for the next launch (signed out, nothing).
    fn store_account(&self) {
        let path = account_cache(&self.backend);
        let cache = self.logged_in.then(|| AccountCache {
            name: self.account_name.clone(),
            avatar: self.account_avatar.clone(),
            playlists: self.library.as_ref().map(|l| l.playlists.clone()).or_else(|| self.playlists_cache.clone()).unwrap_or_default(),
        });
        let write = match cache.and_then(|c| serde_json::to_vec(&c).ok()) {
            Some(bytes) => std::fs::write(&path, bytes),
            None => std::fs::remove_file(&path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        };
        if let Err(e) = write {
            log::warn!("couldn't keep the account: {e}");
        }
    }

    /// Open the Google sign-in page, once (`App::start_sign_in`).
    fn start_sign_in(&self) {
        if self.signing_in.swap(true, Ordering::Relaxed) {
            return;
        }
        let (backend, busy) = (self.backend.clone(), self.signing_in.clone());
        crate::login::spawn(crate::login::Site::Google, self.backend.login_profile(), move |outcome| {
            match outcome {
                crate::login::Outcome::Cookie(c) => backend.request(Req::SetCookie(c)),
                crate::login::Outcome::Cancelled => {}
                crate::login::Outcome::Failed(e) => backend.report_error(crate::tr!("login-failed", error = e.as_str()).to_owned()),
            }
            busy.store(false, Ordering::Relaxed);
            changed();
        });
    }

    /// Signed in or out (`responses::on_logged_in`): what was the last account's goes, and
    /// what's shown is asked for again as this one's.
    fn on_logged_in(&mut self, v: bool, play: &Play) {
        self.logged_in = v;
        self.came.clear();
        // A question about adding to the last account's playlist goes with it.
        if matches!(self.dialog, Some(Dialog::ConfirmAddDuplicates { .. })) {
            self.dialog = None;
        }
        self.song_ratings.reset();
        self.ratings_kept.recall(self.backend.playlist_cache_scope(), &mut self.song_ratings);
        self.channels = None;
        self.channels_asked = None;
        crate::ui::saved::reset(v);
        self.account_name = None;
        self.account_avatar = None;
        self.playlists_cache = None;
        self.library = None;
        self.history = None;
        self.history_days.clear();
        self.recap = None;
        self.uploads = None;
        self.scoped.clear();
        self.suggest_reset();
        self.link_reset();
        self.liked.clear();
        self.toast_after_unlike = None;
        // A question about adding to the last account's playlist goes with it, and so do
        // the picks Done sent (`dialogs::forget_account`).
        self.dialog = None;
        self.mine = playlists::State::default();
        self.subscribing = None;
        self.subscribed.clear();
        // Whether it's subscribed is this account's (or channel's) to say.
        self.artist = None;
        // Your own playlists show differently (and private ones not at all) to another
        // account, and its likes aren't this one's.
        self.lists.clear();
        self.lists.edits = Default::default();
        // The playlists kept downloaded are the last account's. What's downloaded stays.
        self.downloads_signed();
        // What the queue was started from was the last account's: its Liked Music isn't
        // this one's, which has the same id.
        play.with(|p| p.queue.fill = None);
        play.set_source(None);
        self.play_pending = None;
        self.queue_pending.clear();
        self.previews.recall(self.backend.playlist_cache_scope());
        self.previews_wanted.clear();
        self.previews_asked.clear();
        // History, Uploads and a search's Library or Uploads tab went above: asked for again
        // with a new load, so the page waits for this account's and its failure shows.
        let scoped = matches!(&self.page, Page::Search(q) if self.scope_for(q) != Scope::Everywhere);
        if self.page_list().is_some() || scoped || matches!(self.page, Page::Artist(_) | Page::Library(LibTab::History | LibTab::Uploads)) {
            self.refresh();
        }
        self.home = None;
        self.home_loading = true;
        self.home_mood = false;
        // The last account's: the next launch waits for this one's.
        HomeCache::store(self.backend.data_dir(), None);
        self.request_home(None);
        if v {
            self.backend.request(Req::Library);
            self.request_liked(false);
            self.backend.request(Req::Account);
        }
        self.store_account();
        self.toast(if v { crate::tr!("status-signed-in") } else { crate::tr!("status-signed-out") });
    }

    fn on_library(&mut self, mut l: Library) {
        // A half that didn't load keeps what was shown (or last launch's), rather than
        // emptying it.
        if l.playlists_failed {
            l.playlists = self.library.as_ref().map(|o| o.playlists.clone()).or_else(|| self.playlists_cache.clone()).unwrap_or_default();
        }
        if l.albums_failed {
            l.albums = self.library.as_ref().map(|o| o.albums.clone()).unwrap_or_default();
        }
        if l.artists_failed {
            l.artists = self.library.as_ref().map(|o| o.artists.clone()).unwrap_or_default();
        }
        // A playlist waiting to be deleted is left out, though the load still lists it
        // (`deleting_soon`).
        // One made here that it doesn't list yet stays in (`collections::keep_made`).
        crate::lists::keep_made(&mut l.playlists, &mut self.mine.made);
        if let Some(Undo::Delete { id, .. }) = &self.undo {
            l.playlists.retain(|c| !matches!(&c.target, Target::Playlist(p) if p == id));
        }
        crate::ui::saved::albums_in(l.albums.iter().filter_map(|c| match &c.target {
            Target::Album(id) => Some(id.as_str()),
            _ => None,
        }));
        self.library = Some(l);
        if matches!(self.page, Page::Library(LibTab::Playlists | LibTab::Albums | LibTab::Artists | LibTab::Podcasts)) {
            self.loading = false;
        }
        self.store_account();
    }

    fn next_load(&mut self) -> u64 {
        self.loads += 1;
        self.loads
    }

    /// The album or playlist the page shows (Liked songs and Songs are kept as playlists).
    fn page_list(&self) -> Option<&str> {
        match &self.page {
            Page::Album(id) | Page::Playlist(id) => Some(id),
            Page::Library(LibTab::Songs) => Some(LIKED_MUSIC),
            Page::Library(LibTab::Saved) => Some(LIBRARY_SONGS),
            _ => None,
        }
    }

    /// A page was gone to (or back to): as the desktop's `page_loaded`, it's asked for
    /// again, the copy kept showing meanwhile.
    pub(crate) fn page_loaded(&mut self, page: Page) {
        self.page = page;
        self.online_check = None;
        self.online_wait = ONLINE_WAIT_FIRST;
        if let Some(id) = self.page_list().map(str::to_owned) {
            self.lists.move_to_front(&id);
        }
        // Choosing a transfer match lasts while searching; any other page ends it.
        if !matches!(self.page, Page::Search(_)) {
            crate::transfer_view::left_search();
        }
        // A page still looked up from a link isn't the newest place to go any more.
        self.link_page_left();
        let req = match &self.page.clone() {
            page if self.still_fresh(page) => None,
            Page::Home if !self.home_loading => {
                self.home_loading = true;
                self.home_mood = false;
                Some(Req::Home(None))
            }
            Page::Explore => Some(Req::Explore(self.preferred_artist_ids())),
            Page::Mood(p) if self.mood.as_ref().is_none_or(|m| &m.params != p) => Some(Req::Mood(p.clone())),
            // Opened to type in, there's nothing to search for yet (YouTube Music refuses
            // it): a phone shows Explore's shelves under the box meanwhile.
            Page::Search(q) if q.trim().is_empty() => self.explore.is_none().then(|| Req::Explore(self.preferred_artist_ids())),
            Page::Search(q) if !q.trim().is_empty() && self.scope_for(q) == Scope::Everywhere && self.search.as_ref().is_none_or(|s| &s.query != q) => Some(search_req(q)),
            // The Library or Uploads tab of a search: only asked for once it's picked.
            Page::Search(q) => {
                self.scoped.retain(|r| &r.query == q);
                let scope = self.scope_for(q);
                (scope != Scope::Everywhere && !self.scoped.iter().any(|r| r.scope == scope)).then(|| Req::SearchIn { query: q.clone(), scope })
            }
            Page::Album(id) | Page::Playlist(id) => {
                self.visit_list(id, matches!(self.page, Page::Album(_)));
                None
            }
            Page::Artist(id) => Some(Req::Artist(id.clone())),
            Page::Library(LibTab::History) if self.logged_in => Some(Req::History),
            // Signed out, the page has only the app's own count.
            Page::Recap if self.logged_in => Some(Req::Recap),
            Page::Library(LibTab::Uploads) if self.logged_in => Some(Req::Uploads),
            Page::Library(LibTab::Songs) => {
                if self.logged_in {
                    self.visit_list(LIKED_MUSIC, false);
                }
                None
            }
            Page::Library(LibTab::Saved) => {
                if self.logged_in {
                    self.visit_list(LIBRARY_SONGS, false);
                }
                None
            }
            Page::Library(LibTab::Downloads) => {
                self.read_downloads();
                None
            }
            Page::Library(_) if self.logged_in => Some(Req::Library),
            _ => None,
        };
        // The skeleton is only for a page with nothing to show yet.
        let cached = match &self.page {
            Page::Home => self.home.is_some(),
            Page::Explore => self.explore.is_some(),
            Page::Mood(p) => self.mood.as_ref().is_some_and(|m| &m.params == p),
            Page::Album(id) | Page::Playlist(id) => self.lists.get(id).is_some(),
            Page::Artist(id) => self.artist.as_ref().is_some_and(|a| &a.id == id),
            Page::Library(LibTab::Songs) => self.lists.get(LIKED_MUSIC).is_some(),
            Page::Library(LibTab::Saved) => self.lists.get(LIBRARY_SONGS).is_some(),
            Page::Library(LibTab::Downloads) => true,
            Page::Library(LibTab::History) => self.history.is_some(),
            Page::Recap => self.recap.is_some(),
            Page::Library(LibTab::Uploads) => self.uploads.is_some(),
            Page::Library(_) => self.library.is_some(),
            Page::Search(q) if q.trim().is_empty() => self.explore.is_some(),
            Page::Search(q) => self.shown_results(q).is_some(),
            _ => false,
        };
        let coming = self.page_list().is_some_and(|id| self.lists.loading(id));
        self.loading = (req.is_some() || coming) && !cached;
        self.load_failed = false;
        self.offline = false;
        self.page_load = self.next_load();
        match req {
            Some(Req::Home(params)) => self.request_home(params),
            Some(r) => self.backend.request_load(r, self.page_load),
            None => {}
        }
        self.changed();
    }

    /// `page` is here and came a moment ago: going back and forth between pages doesn't
    /// download the same ones over and over.
    fn still_fresh(&self, page: &Page) -> bool {
        let here = match page {
            Page::Home => self.home.is_some() && !self.home_mood,
            Page::Explore => self.explore.is_some(),
            Page::Artist(id) => self.artist.as_ref().is_some_and(|a| &a.id == id),
            Page::Recap => self.recap.is_some(),
            Page::Library(LibTab::Uploads) => self.uploads.is_some(),
            _ => false,
        };
        here && kept_page(page).and_then(|k| self.came.get(k)).is_some_and(|t| t.elapsed() < FRESH)
    }

    /// `page` just came (`still_fresh`).
    fn came(&mut self, page: &Page) {
        if let Some(k) = kept_page(page) {
            self.came.insert(k, Instant::now());
        }
    }

    /// The page shown asked for again (its tab tapped again, Try again, pulled down): as the
    /// desktop's `refresh`, lists and searches load even when fresh.
    pub(crate) fn refresh(&mut self) {
        if let Some(k) = kept_page(&self.page) {
            self.came.remove(k);
        }
        if let Some(id) = self.page_list().map(str::to_owned)
            && let Some(s) = self.lists.load(&id, matches!(self.page, Page::Album(_)), false)
        {
            self.start_load(s);
        }
        // The search tab shown; one not in yet is asked for by the page's load.
        if let Page::Search(q) = &self.page {
            match self.scope_for(q) {
                Scope::Everywhere if self.search.as_ref().is_some_and(|s| &s.query == q) => self.backend.request(search_req(q)),
                Scope::Everywhere => {}
                scope if self.scoped.iter().any(|r| &r.query == q && r.scope == scope) => self.backend.request(Req::SearchIn { query: q.clone(), scope }),
                _ => {}
            }
        }
        self.page_loaded(self.page.clone());
    }

    /// Back closes a search's Show all before it leaves the page (`nav_back`).
    pub(crate) fn back(&mut self) -> bool {
        if self.search_all_shown().is_some() {
            self.search_all = None;
            self.changed();
            return true;
        }
        false
    }

    /// Settings › Account › Channel (`channel_picker`): the channels as (page id or "",
    /// label), the one in use, and whether a switch is under way. Asked for again now and
    /// then while Settings shows; none with only the account's own in use.
    pub(crate) fn channel_choice(&mut self) -> Option<ChannelChoice> {
        if self.logged_in && self.channels_asked.is_none_or(|at| at.elapsed() > Duration::from_secs(60)) {
            self.channels_asked = Some(Instant::now());
            self.backend.request(Req::Channels);
        }
        let c = self.channels.as_ref().filter(|_| self.logged_in)?;
        // Also with one, when the one in use isn't it (a brand channel since deleted).
        if c.list.len() <= 1 && c.list.iter().any(|l| l.page_id == c.current) {
            return None;
        }
        let options = c.list.iter().map(|l| (l.page_id.clone().unwrap_or_default(), channel_label(l))).collect();
        Some(ChannelChoice { options, current: c.current.clone().unwrap_or_default(), switching: self.switching_to.is_some() })
    }

    /// Act as another of the account's channels.
    pub(crate) fn switch_channel(&mut self, page_id: &str) {
        let Some(c) = &self.channels else { return };
        let page_id = (!page_id.is_empty()).then(|| page_id.to_owned());
        if page_id == c.current || self.switching_to.is_some() {
            return;
        }
        let Some(pick) = c.list.iter().find(|l| l.page_id == page_id) else { return };
        self.switching_to = Some(channel_label(pick));
        let epoch = c.epoch;
        self.settle_now();
        self.backend.request(Req::SwitchChannel { page_id, epoch });
        self.changed();
    }

    /// Seconds on the ratings' clock.
    fn clock(&self) -> f64 {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64()
    }

    /// What's heard, as the player bar's heart likes it: a song version standing in for
    /// the music video. `{track, liked, disliked}`, none before a song.
    fn heard(&self, play: &Play) -> Option<Value> {
        use crate::ytm::SongRating;
        let pending = self.pending_unlikes();
        let heard = play.read(|p| p.playing_as().or_else(|| p.current()).cloned())?;
        // Its own rating once read, over Liked Music, which may not have loaded yet or
        // lists another version of it (`heard_liked`, #933).
        let liked = play.read(|p| [p.playing_as(), p.current()].into_iter().flatten().any(|t| self.song_ratings.is_liked(&t.id, &self.liked)));
        let disliked = self.song_ratings.get(&heard.id) == Some(SongRating::Dislike);
        Some(json!({ "track": heard, "liked": liked && !pending.contains(&heard.id), "disliked": disliked }))
    }

    /// `ratings_view`'s song heard alone, with whether there's an account to like it with.
    pub(crate) fn heard_view(&self, play: &Play) -> Value {
        json!({ "signedIn": self.logged_in, "heard": self.heard(play) })
    }

    /// The ratings the app shows (`ratings::row`, `player_button`): of the songs in `rows`,
    /// now on show, and of the song heard, with Settings › Song ratings' switches. Liked
    /// songs are known to be liked; an unlike waiting on its Undo shows as none.
    pub(crate) fn ratings_view(&mut self, rows: Vec<String>, play: &Play) -> Value {
        use crate::ytm::SongRating;
        self.rows_shown = rows;
        self.sync_ratings(play);
        let name = |r: Option<SongRating>| match r {
            Some(SongRating::Like) => "like",
            Some(SongRating::Dislike) => "dislike",
            _ => "none",
        };
        let pending = self.pending_unlikes().to_vec();
        let rating = |id: &str| if pending.iter().any(|p| p == id) { Some(SongRating::Indifferent) } else { self.song_ratings.shown(id, &self.liked).or(self.liked.contains(id).then_some(SongRating::Like)) };
        let rows: serde_json::Map<String, Value> = self.rows_shown.iter().map(|id| (id.clone(), json!(name(rating(id))))).collect();
        let heard = self.heard(play);
        json!({
            "signedIn": self.logged_in,
            "icons": crate::settings::flag("ratings_list_icons", true),
            "dim": crate::settings::flag("ratings_dim_disliked", true),
            "player": crate::settings::flag("ratings_player_button", true),
            "confirm": crate::settings::flag("ratings_confirm_unlike", true),
            "holdMs": crate::settings::get("ratings_unlike_hold_ms").and_then(|v| v.parse::<f32>().ok()).unwrap_or(600.0).round().clamp(200.0, 3000.0),
            "rows": rows,
            "heard": heard,
        })
    }

    /// Ask for the ratings still wanted (`sync_ratings`): the song playing first, with the
    /// player's button on, then the rows on show, with their icons or dimming on. A liked
    /// song can't also be disliked, so Liked Music's rows aren't asked about.
    pub(crate) fn sync_ratings(&mut self, play: &Play) {
        if self.ratings_wake.is_some_and(|at| Instant::now() < at) {
            return;
        }
        self.ratings_wake = None;
        let enabled = self.logged_in && (crate::settings::flag("ratings_list_icons", true) || crate::settings::flag("ratings_dim_disliked", true));
        let button = crate::settings::flag("ratings_player_button", true);
        // The song playing and, while another stands in for it, the one listed: their hearts
        // are read when Liked Music can't tell them, as after resuming before it loads (#933).
        let logged_in = self.logged_in;
        let (playing, listed, generation) = play.read(|p| {
            let playing = p.playing_id().filter(|id| logged_in && !id.is_empty()).map(str::to_owned);
            let listed = p.current_id().filter(|id| logged_in && !id.is_empty() && Some(*id) != playing.as_deref()).map(str::to_owned);
            (playing, listed, p.generation)
        });
        let changed = playing.as_ref().map(|id| (id.as_str(), generation)) != self.song_ratings.playing.as_ref().map(|(id, g)| (id.as_str(), *g));
        if changed {
            self.song_ratings.playing = playing.clone().map(|id| (id, generation));
            for id in [&playing, &listed].into_iter().flatten() {
                if !matches!(self.song_ratings.entries.get(id), Some(crate::song_ratings::Entry::Confirmed(_))) {
                    self.song_ratings.entries.remove(id);
                }
            }
        }
        let mut wanted = Vec::new();
        let liked_whole = self.lists.get(LIKED_MUSIC).is_some_and(|o| o.complete);
        let playing = self.song_ratings.playing.as_ref().map(|(id, _)| id.as_str());
        let always = crate::song_ratings::player_reads(&mut wanted, playing, listed.as_deref(), button, &self.liked, liked_whole);
        if enabled {
            wanted.extend(self.rows_shown.iter().cloned());
        }
        // A liked song can't also be disliked: its rating is known without asking, which
        // spares a request for every row of Liked Music.
        let fetch: Vec<String> = wanted.iter().enumerate().filter(|(i, id)| *i < always || !self.liked.contains(*id)).map(|(_, id)| id.clone()).collect();
        let now = self.clock();
        if let Some(after) = self.song_ratings.sync(&self.backend, now, &fetch) {
            self.ratings_wake = Some(Instant::now() + Duration::from_secs_f64(after.max(0.0)));
        }
    }

    /// Settings › Storage › Clear cache: it's asked first.
    pub(crate) fn ask_clear_cache(&mut self) {
        self.dialog = Some(Dialog::ConfirmClearCache);
        self.changed();
    }

    /// Settings › Content › Show podcasts changed (`set_show_podcasts`): Home and the
    /// library come again, and Library's Podcasts tab goes with them.
    pub(crate) fn podcasts_changed(&mut self) {
        if !crate::settings::podcasts() && self.page == Page::Library(LibTab::Podcasts) {
            self.page = Page::Library(LibTab::Playlists);
        }
        self.search = None;
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
        self.changed();
    }

    /// Settings › Song info changed (`set_locale`): what's on screen is asked for again in
    /// the new language.
    pub(crate) fn locale_changed(&mut self) {
        self.hl = crate::settings::locale().hl;
        self.came.clear();
        self.search = None;
        self.scoped.clear();
        self.mood = None;
        self.lists.outdate();
        self.home_mood = false;
        self.request_home(None);
        if self.logged_in {
            self.backend.request(Req::Library);
        }
        self.changed();
    }

    fn request_home(&mut self, params: Option<String>) {
        self.home_load = self.next_load();
        self.backend.request_load(Req::Home(params), self.home_load);
    }

    fn visit_list(&mut self, id: &str, album: bool) {
        if let Some(s) = self.lists.visit(id, album, Instant::now()) {
            self.start_load(s);
        }
    }

    fn load_list(&mut self, id: &str, album: bool, changed: bool) {
        if let Some(s) = self.lists.load(id, album, changed) {
            self.start_load(s);
        }
    }

    fn start_load(&self, s: Start) {
        self.backend.request(match s.album {
            true => Req::Album { id: s.id, load: s.load },
            false => Req::Playlist { id: s.id, load: s.load, stream: s.stream },
        });
    }

    /// The artists Explore's new releases lean towards: those of the account's own
    /// shelves and Quick picks (`collections::preferred_artist_ids`).
    fn preferred_artist_ids(&self) -> Vec<String> {
        let mut ids = HashSet::new();
        if let Some(home) = &self.home {
            let picks = crate::model::quick_picks(&home.shelves, self.hl);
            for (i, shelf) in home.shelves.iter().enumerate() {
                if !shelf.own && picks != Some(i) {
                    continue;
                }
                match &shelf.kind {
                    ShelfKind::Cards(cards) => {
                        for card in cards {
                            ids.extend(card.links.iter().filter_map(|link| link.id.clone()));
                            if let Target::Song(track) = &card.target {
                                ids.extend(track.artists.iter().filter_map(|artist| artist.id.clone()));
                            }
                        }
                    }
                    ShelfKind::Songs { tracks, .. } => {
                        for track in tracks {
                            ids.extend(track.artists.iter().filter_map(|artist| artist.id.clone()));
                        }
                    }
                }
            }
        }
        ids.into_iter().collect()
    }

    fn search_all_shown(&self) -> Option<SearchSection> {
        match (&self.page, &self.search_all) {
            (Page::Search(q), Some((on, scope, section))) if on == q && *scope == self.scope_for(q) => Some(*section),
            _ => None,
        }
    }

    /// The search tab shown for the search `q`: the one picked on it, while signed in.
    fn scope_for(&self, q: &str) -> Scope {
        match &self.search_scope {
            (on, scope) if on == q && self.logged_in => *scope,
            _ => Scope::Everywhere,
        }
    }

    /// The results of the search tab shown, once they're in (`pages::shown_results`).
    fn shown_results(&self, q: &str) -> Option<&SearchResults> {
        match self.scope_for(q) {
            Scope::Everywhere => self.search.as_ref().filter(|r| r.query == q),
            scope => self.scoped.iter().find(|r| r.query == q && r.scope == scope),
        }
    }

    /// The lists not to drop for room: the page's and the one playing.
    fn keep_lists(&self, play: &Play) -> Vec<String> {
        let playing = match play.source() {
            Some(Target::Album(id) | Target::Playlist(id)) => Some(id),
            _ => None,
        };
        self.page_list().map(str::to_owned).into_iter().chain(playing).collect()
    }

    /// Looked after between answers (the desktop does it each frame): offline, the page is
    /// asked for again now and then; a request for more of Home that went quiet is let go.
    pub(crate) fn tick(&mut self) {
        self.ratings_kept.tick(&self.song_ratings);
        let now = Instant::now();
        if self.load_failed && self.offline {
            let next = *self.online_check.get_or_insert(now + self.online_wait);
            if now >= next {
                self.online_wait = (self.online_wait * 2).min(ONLINE_WAIT_MOST);
                self.online_check = Some(now + self.online_wait);
                self.backend.request(Req::Reachable);
            }
        }
        if let Some(h) = &mut self.home
            && h.loading_more.is_some_and(|t| now.duration_since(t) > HOME_MORE_FORGOTTEN)
        {
            h.loading_more = None;
            self.changed();
        }
    }

    // ------------------------------------------------------------------ answers

    /// An answer from the backend (the player has had its turn): whether it was the pages'.
    pub(crate) fn on_resp(&mut self, r: &mut Option<Resp>, play: &Play) {
        let Some(resp) = r.take() else { return };
        match resp {
            Resp::Home(page) => self.on_home(page),
            Resp::HomeMore(page) => {
                if let Some(h) = &mut self.home {
                    h.shelves.extend(page.shelves);
                    h.continuation = page.continuation;
                    h.loading_more = None;
                }
                self.want_previews();
            }
            Resp::Preview { id, tracks } => {
                self.previews_out = self.previews_out.saturating_sub(1);
                self.previews.insert(id, tracks);
                self.ask_previews();
                if self.previews_out == 0 {
                    self.previews.save();
                }
            }
            Resp::QuickPicksMore { seed, tracks } => {
                let hl = self.hl;
                if let Some(h) = &mut self.home {
                    h.picks_loading = false;
                    if let Some(ShelfKind::Songs { tracks: shown, .. }) = crate::model::quick_picks(&h.shelves, hl).map(|i| &mut h.shelves[i].kind)
                        && shown.iter().any(|t| t.id == seed)
                    {
                        let mut seen: HashSet<String> = shown.iter().map(|t| t.id.clone()).collect();
                        shown.extend(tracks.into_iter().filter(|t| seen.insert(t.id.clone())).take(MORE_PICKS));
                        h.picks_expanded = true;
                    }
                }
            }
            Resp::Explore(e) => {
                self.explore = Some(e);
                self.came(&Page::Explore);
                self.loading = false;
            }
            Resp::Mood(m) => {
                if self.page == Page::Mood(m.params.clone()) {
                    self.loading = false;
                }
                self.mood = Some(m);
            }
            Resp::Search(s) => {
                self.search = Some(s);
                self.loading = false;
            }
            // Kept while its search is the page shown.
            Resp::SearchIn(r) if self.page == Page::Search(r.query.clone()) => {
                if self.scope_for(&r.query) == r.scope {
                    self.loading = false;
                }
                self.scoped.retain(|s| s.scope != r.scope);
                self.scoped.push(r);
            }
            Resp::SearchIn(_) => {}
            Resp::SearchMore { query, scope, section, token, tracks, continuation } => self.more_search(query, scope, section, token, tracks, continuation),
            Resp::Collection { load, c, more } => self.collection_in(load, c, more, play),
            Resp::CollectionMore { id, load, tracks, set_ids, more, failed } => self.collection_more(id, load, tracks, set_ids, more, failed, play),
            Resp::Artist(a) => {
                // A slow answer for an artist left meanwhile doesn't replace the one on screen.
                if matches!(&self.page, Page::Artist(id) if *id != a.id) {
                    return;
                }
                if self.page == Page::Artist(a.id.clone()) {
                    self.loading = false;
                }
                let mut a = a;
                if let Some(channel) = a.channel_id.clone() {
                    a.subscribed = self.subscribed_shown(&channel, a.subscribed, a.asked);
                }
                self.came(&Page::Artist(a.id.clone()));
                self.artist = Some(a);
            }
            Resp::ArtistReleases { id, asked, shelf, page } => {
                let Some(artist) = self.artist.as_mut().filter(|a| a.id == id && a.asked == asked) else { return };
                if let Some(shelf) = artist.releases.get_mut(shelf) {
                    let link = crate::model::Link { name: artist.name.clone(), id: Some(id) };
                    shelf.finish(page, &link);
                }
            }
            Resp::PlayQueue { target, tracks, .. } => {
                let drops = play.drops();
                if let Some((p, shuffled, at)) = &self.play_pending
                    && *p == target
                {
                    let shuffled = *shuffled;
                    let live = *at == drops;
                    self.play_pending = None;
                    if live {
                        play.set_source(Some(target));
                        if shuffled {
                            play.with(|p| p.play_shuffled(tracks, None));
                        } else {
                            play.with(|p| p.play_list(tracks, 0));
                        }
                    }
                } else if let Some(i) = self.queue_pending.iter().position(|(p, _)| *p == target) {
                    let (_, next) = self.queue_pending.remove(i);
                    queue_tracks(play, tracks, next);
                }
                return;
            }
            Resp::LoggedIn(v) => self.on_logged_in(v, play),
            // A music video an unlike of both versions left as it was: as it was read.
            Resp::RatingRead { video_id, rating } => {
                self.song_ratings.read_back(&video_id, rating);
                self.ratings_kept.changed();
                emit(Event::Player { json: json!({ "type": "Ratings" }).to_string() });
                return;
            }
            Resp::SongRating { video_id, round, rating } => {
                self.song_ratings.finish(video_id, round, rating, self.clock());
                self.ratings_kept.changed();
                // Only the ratings changed, and a page's rows ask for hundreds: the app reads
                // those again (`ratings`), not every page it shows.
                emit(Event::Player { json: json!({ "type": "Ratings" }).to_string() });
                return;
            }
            Resp::Related { generation, epoch, shelves } => self.on_related(generation, epoch, shelves),
            Resp::Suggest { query, round, terms, hits } => self.on_suggest(query, round, terms, hits, play.hide_explicit()),
            Resp::SearchForgotten => self.on_search_forgotten(),
            Resp::Link { link, to, found } => {
                if let Err(e) = self.on_link(link, to, found, play) {
                    log::warn!("link: {e:#}");
                }
            }
            Resp::Credits { video_id, credits: found } => {
                if let Some(Dialog::SongInfo { track, credits }) = &mut self.dialog
                    && track.id == video_id
                {
                    *credits = found.map_or(SongCredits::Failed, SongCredits::Loaded);
                }
            }
            Resp::CommentsPage { token, page } => {
                crate::comments::on_page(&token, page);
                self.changed();
            }
            Resp::Channels(c) => {
                self.channels = Some(c);
                self.changed();
            }
            Resp::SwitchedChannel { page_id, epoch, error } => {
                let name = self.switching_to.take().unwrap_or_else(|| crate::tr!("status-another-channel").to_owned());
                match error {
                    Some(e) => self.toast(e),
                    None => {
                        // Everything reloads as after signing in, but it's the same sign-in
                        // with the same channels: only which one is used changed.
                        let channels = self.channels.take().map(|c| crate::backend::Channels { current: page_id, epoch, ..c });
                        let asked = self.channels_asked;
                        self.on_logged_in(true, play);
                        (self.channels, self.channels_asked) = (channels, asked);
                        self.toast(crate::tr!("status-switched-channel", name = name.as_str()));
                    }
                }
                self.changed();
            }
            Resp::Account { name, photo } => {
                self.account_name = name.or(self.account_name.take());
                self.account_avatar = photo.or(self.account_avatar.take());
                self.store_account();
            }
            Resp::Library(l) => self.on_library(l),
            Resp::Liked { video_id, like, other } => {
                if !self.unliking_soon(&video_id) {
                    self.lists.edits.confirm_likes(std::slice::from_ref(&video_id), &[]);
                    if like {
                        self.liked.insert(video_id);
                    }
                }
                self.other_half_unliked(other);
            }
            Resp::Disliked { video_id, skip_generation, ok } => {
                self.ratings_kept.changed();
                let id = std::slice::from_ref(&video_id);
                if ok {
                    self.lists.edits.confirm_likes(id, &[]);
                    self.song_ratings.confirm(&video_id, crate::ytm::SongRating::Dislike);
                    if crate::settings::flag("ratings_dislike_notices", true) {
                        self.toast(crate::tr!("status-disliked"));
                    }
                    // Settings › Song ratings › Skip disliked songs: the song disliked as it
                    // played goes.
                    let rated = Some(video_id.as_str());
                    if crate::settings::flag("ratings_skip_disliked", false) {
                        play.with(|p| {
                            if skip_generation == Some(p.generation) && (p.current_id() == rated || p.playing_id() == rated) {
                                p.skip_disliked();
                            }
                        });
                    }
                } else {
                    // Read again: what it shows may have been the dislike asked for.
                    self.song_ratings.invalidate(&video_id);
                    self.lists.edits.confirm_likes(&[], id);
                    self.request_liked(true);
                    self.toast(crate::tr!("status-dislike-failed"));
                }
            }
            Resp::RatingRemoved { video_id, was_disliked, ok } => {
                self.ratings_kept.changed();
                if ok {
                    self.song_ratings.confirm(&video_id, crate::ytm::SongRating::Indifferent);
                    if was_disliked {
                        self.toast(crate::tr!("status-undisliked"));
                    } else {
                        self.liked.remove(&video_id);
                        self.lists.edits.forget_like_edit(&video_id);
                        // YouTube Music may list a video like under its matched audio track.
                        self.request_liked(true);
                    }
                } else {
                    // Read again: what it shows may have been the change asked for.
                    self.song_ratings.invalidate(&video_id);
                    if !was_disliked {
                        self.lists.edits.confirm_likes(&[], std::slice::from_ref(&video_id));
                        self.request_liked(true);
                    }
                    self.toast(if was_disliked { crate::tr!("status-undislike-failed") } else { crate::tr!("status-unlike-failed") });
                }
            }
            Resp::LikedMany { video_ids, failed, like, others } => {
                self.lists.edits.confirm_likes(&video_ids, &failed);
                // The refused ones come back as they were with a reload.
                if !failed.is_empty() {
                    self.request_liked(true);
                    self.toast(crate::tr!("status-like-refused"));
                } else if like && video_ids.len() > 1 {
                    self.toast(crate::tr!("status-like-success", count = video_ids.len()));
                }
                self.other_half_unliked(others);
            }
            Resp::Subscribed { channel_id, on, ok } => {
                // As it now stands, over a reload fetched before the change.
                self.subscribing = None;
                let now = on == ok;
                self.subscribed.insert(channel_id.clone(), (now, Instant::now()));
                if let Some(a) = self.artist.as_mut().filter(|a| a.channel_id.as_deref() == Some(&channel_id)) {
                    a.subscribed = now;
                }
                // Library › Artists lists it now (or no longer).
                if ok {
                    self.backend.request(Req::Library);
                }
                self.toast(match (ok, on) {
                    (true, true) => crate::tr!("ui-subscribed"),
                    (true, false) => crate::tr!("status-unsubscribed"),
                    (false, true) => crate::tr!("status-subscribe-failed"),
                    (false, false) => crate::tr!("status-unsubscribe-failed"),
                });
            }
            Resp::PlaylistsWith { video_id, ids } => {
                // As edited here lately, which YouTube Music's answer may be from before
                // (`lists::correct_playlists_with`); one coming out on its Undo is out.
                let ids = ids.map(|mut ids| {
                    self.lists.correct_playlists_with(&video_id, &mut ids);
                    ids.retain(|id| !self.removal_pending(id, &video_id));
                    ids
                });
                if let Some(Dialog::PickPlaylist { tracks, ticks }) = &mut self.dialog
                    && matches!(&tracks[..], [t] if t.id == video_id)
                {
                    ticks.answered(ids);
                }
            }
            Resp::AddedToPlaylist { id, video_ids, error: None, done } => {
                self.lists.edits.confirm_add(&id, &video_ids);
                if done && self.mine.done_adds.answered(&id, &video_ids) {
                    // Done's toast told of it already: what `playlist_changed` does but that.
                    self.backend.request(Req::Library);
                    if self.lists.known(&id) {
                        self.load_list(&id, false, true);
                    }
                } else {
                    self.playlist_changed(id, PlaylistChange::Added);
                }
            }
            Resp::AddedToPlaylist { id, video_ids, error: Some(e), done } => {
                if done {
                    self.mine.done_adds.answered(&id, &video_ids);
                }
                // Ticked in the Add to playlist dialog: not after all.
                if let Some(Dialog::PickPlaylist { tracks, ticks }) = &mut self.dialog
                    && tracks.iter().any(|t| video_ids.contains(&t.id))
                {
                    ticks.take_out(&id);
                }
                // Shown as added: out again, and a reload makes sure of the rest.
                self.lists.add_failed(&id, &video_ids);
                if self.lists.get(&id).is_some() {
                    self.load_list(&id, false, true);
                }
                self.on_error(e, None, false);
            }
            // YouTube Music added none, as it has them: out here again, and the listener
            // chooses; Done's adds ask one after another.
            Resp::AlreadyInPlaylist { id, tracks, done } => {
                let video_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
                let from_done = done && self.mine.done_adds.answered(&id, &video_ids);
                self.already_in_playlist(id, tracks, from_done);
            }
            Resp::RemoveFailed { id, video_ids, error } => {
                // Its songs are still there: they come back with a reload, and the song's
                // tick in the Add to playlist dialog with them.
                if let Some(Dialog::PickPlaylist { tracks, ticks }) = &mut self.dialog
                    && tracks.first().is_some_and(|t| video_ids.contains(&t.id))
                {
                    ticks.put_back(&id);
                }
                self.lists.edits.removal_failed(&id);
                if let Some(Undo::Removal { id: p, rows }) = &self.undo
                    && *p == id
                {
                    let items = items(rows);
                    self.lists.edits.remove(&id, &items);
                }
                if self.lists.known(&id) {
                    self.load_list(&id, false, true);
                }
                self.toast(error);
            }
            Resp::PlaylistCreated { id, title, songs } => {
                // In Library and Add to playlist at once: the library asked for below can
                // come back without it.
                self.playlist_made(&id, title);
                self.backend.request(Req::Library);
                self.toast(match songs {
                    0 => crate::tr!("status-playlist-created").to_owned(),
                    n => crate::tr!("status-new-playlist-tracks", count = n),
                });
                self.go = Some(Page::Playlist(id));
            }
            Resp::PlaylistChanged { id, change } => self.playlist_changed(id, change),
            Resp::History(h, days) => {
                self.history = Some(h);
                self.history_days = days;
                self.loading = false;
            }
            Resp::Recap(r) => {
                self.recap = Some(r);
                self.came(&Page::Recap);
                if self.page == Page::Recap {
                    self.loading = false;
                }
            }
            Resp::UploadDeleted(t) => {
                self.set_uploads(t);
                self.toast(crate::tr!("status-upload-deleted"));
            }
            Resp::Uploads(t) => {
                self.set_uploads(t);
                self.came(&Page::Library(LibTab::Uploads));
                if self.page == Page::Library(LibTab::Uploads) {
                    self.loading = false;
                }
            }
            Resp::Downloaded { title, path } => {
                log::info!("downloaded to {}", path.display());
                self.on_downloaded(&title);
            }
            Resp::Deleted { id, title, path } => self.on_deleted(&id, &title, path.is_some()),
            Resp::KeptDeleted(ids) => self.on_kept_deleted(&ids),
            Resp::Downloads(runs) => self.on_download_runs(runs),
            Resp::KeptDownloadChecked(kept) => self.kept_download_checked(kept),
            Resp::ConfirmDownload { target, title, tracks, count, kept } => self.confirm_download(target, title, tracks, count, kept),
            Resp::Collaboration(c) => self.on_collaboration(c),
            Resp::Uploaded { done, failed } => self.uploaded(done, failed),
            Resp::PlaylistMoved { id, move_id, ok } => self.playlist_moved(&id, move_id, ok),
            Resp::Error(e) => self.on_error(e, None, false),
            Resp::LoadFailed { load, failed } => match *failed {
                Resp::Offline => self.on_error(crate::tr!("backend-offline").to_owned(), Some(load), true),
                Resp::Error(e) => self.on_error(e, Some(load), false),
                other => {
                    let mut again = Some(other);
                    self.on_resp(&mut again, play);
                    *r = again;
                    return;
                }
            },
            Resp::Offline => self.on_error(crate::tr!("backend-offline").to_owned(), None, true),
            // Back: the page that couldn't load loads, as Try again would; failing again, the
            // checks go on as far apart as they'd got.
            Resp::Reachable(true) if self.offline && self.load_failed => {
                let wait = self.online_wait;
                self.refresh();
                self.online_wait = wait;
            }
            Resp::Reachable(_) => {}
            Resp::SpeedDialChanged { pinned } => {
                self.toast(if pinned { crate::tr!("status-speed-dial-pinned") } else { crate::tr!("status-speed-dial-unpinned") });
                // The shelf is YouTube Music's to fill: asked for again, so a pinned item shows
                // where it now belongs, and one unpinned that isn't played anymore goes.
                if self.page == Page::Home && !self.home_mood {
                    self.request_home(None);
                }
            }
            other => {
                *r = Some(other);
                return;
            }
        }
        self.changed();
    }

    fn on_home(&mut self, page: HomePage) {
        let mut chips = page.chips;
        // The feed marks the active mood itself; the bar stays when it sends no chips.
        if chips.is_empty() {
            chips = self.home.as_ref().map(|h| h.chips.clone()).unwrap_or_default();
        }
        // Until the account answers (Req::Account).
        if self.account_avatar.is_none() {
            self.account_avatar = page.shelves.iter().find(|s| s.own).and_then(|s| s.strap_thumb.clone());
        }
        self.home = Some(HomeState { chips, shelves: page.shelves, continuation: page.continuation, loading_more: None, picks_loading: false, picks_expanded: false });
        self.home_loading = false;
        if !self.home_mood {
            self.came(&Page::Home);
        }
        if self.page == Page::Home {
            self.loading = false;
        }
        // Kept for the next launch, unless a mood filters it.
        if let Some(h) = self.home.as_ref().filter(|h| !self.home_mood && !h.shelves.is_empty() && !h.chips.iter().any(|c| c.selected)) {
            let locale = crate::settings::locale();
            let cache = HomeCache { logged_in: self.logged_in, hl: locale.hl.to_owned(), gl: locale.gl.to_owned(), chips: h.chips.clone(), shelves: h.shelves.clone() };
            HomeCache::store(self.backend.data_dir(), Some(cache));
        }
        self.want_previews();
    }

    /// The playlists Home shows as panels need their first songs, which the feed doesn't
    /// send: asked for a couple at a time, in the order they show.
    fn want_previews(&mut self) {
        let Some(h) = &self.home else { return };
        for s in h.shelves.iter().filter(|s| s.look == ShelfLook::Panels) {
            let ShelfKind::Cards(cards) = &s.kind else { continue };
            for c in cards {
                if let Target::Playlist(id) = &c.target
                    && self.previews.get(id).is_none()
                    && self.previews_asked.insert(id.clone())
                {
                    self.previews_wanted.push_back(id.clone());
                }
            }
        }
        self.ask_previews();
    }

    fn ask_previews(&mut self) {
        while self.previews_out < PREVIEWS_AT_ONCE
            && let Some(id) = self.previews_wanted.pop_front()
        {
            self.previews_out += 1;
            self.backend.request(Req::Preview(id));
        }
    }

    /// A search's next page: only into the results it was asked for, and only while that
    /// section still waits on the same token (`responses::more_search`).
    fn more_search(&mut self, query: String, scope: Scope, section: SearchSection, token: String, tracks: Vec<Track>, continuation: Option<String>) {
        let found = match scope {
            Scope::Everywhere => self.search.as_mut().filter(|r| r.query == query),
            _ => self.scoped.iter_mut().find(|r| r.query == query && r.scope == scope),
        };
        let Some(r) = found else { return };
        let (listed, loading, more) = match section {
            SearchSection::Songs => (&mut r.tracks, &mut r.tracks_more_loading, &mut r.tracks_more),
            SearchSection::Videos => (&mut r.videos, &mut r.videos_more_loading, &mut r.videos_more),
            // These arrive whole.
            SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists => return,
        };
        if more.as_deref() != Some(token.as_str()) {
            return;
        }
        *loading = false;
        // A page that points back at itself would be asked for again and again.
        *more = continuation.filter(|next| *next != token);
        let mut seen: HashSet<String> = listed.iter().map(|t| t.id.clone()).collect();
        listed.extend(tracks.into_iter().filter(|t| seen.insert(t.id.clone())));
    }

    /// A request failed: what waited for it stops waiting, and the error shows
    /// (`responses::on_error`, `ends_waits`).
    fn on_error(&mut self, e: String, load: Option<u64>, offline: bool) {
        self.collaboration_failed();
        let (page, home) = match load {
            None => (true, true),
            Some(load) => {
                let home = load == self.home_load;
                (load == self.page_load || (home && self.page == Page::Home), home)
            }
        };
        let waiting = self.loading || (self.page == Page::Home && self.home_loading);
        if page && waiting {
            self.load_failed = true;
            self.offline = offline;
        }
        if page {
            self.loading = false;
        }
        if home {
            self.home_loading = false;
        }
        if let Some(h) = &mut self.home {
            h.loading_more = None;
            h.picks_loading = false;
        }
        toast(e);
    }

    fn collection_in(&mut self, load: u64, c: Collection, more: bool, play: &Play) {
        let id = c.id.clone();
        let mut keep = self.keep_lists(play);
        if self.wants_downloaded(&id) {
            keep.push(id.clone());
        }
        let keep: Vec<&str> = keep.iter().map(String::as_str).collect();
        let Some(arrival) = self.lists.arrived(load, c, more, &keep) else { return };
        if self.page_list() == Some(id.as_str()) {
            self.loading = false;
        }
        if id == LIKED_MUSIC
            && let Some(o) = self.lists.get(LIKED_MUSIC)
        {
            self.liked = o.c.tracks.iter().map(|t| t.id.clone()).collect();
        }
        if let Arrival::Done(done) = arrival {
            self.load_done(&id, done);
        }
        // Its card's Play was pressed before it was here.
        if let Some((Target::Playlist(p), shuffled, at)) = &self.play_pending
            && *p == id
        {
            let (shuffled, live) = (*shuffled, *at == play.drops());
            self.play_pending = None;
            let from = self.play_pending_from.take();
            if live {
                self.play_opened(&id, shuffled, from.as_deref(), play);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collection_more(&mut self, id: String, load: u64, tracks: Vec<Track>, set_ids: Vec<Option<String>>, more: bool, failed: bool, play: &Play) {
        let mut keep = self.keep_lists(play);
        if self.wants_downloaded(&id) {
            keep.push(id.clone());
        }
        let keep: Vec<&str> = keep.iter().map(String::as_str).collect();
        let Some(page) = self.lists.page(&id, load, tracks, set_ids, more, &keep) else { return };
        if id == LIKED_MUSIC && page.kept {
            self.liked.extend(page.tracks.iter().map(|t| t.id.clone()));
        }
        if failed {
            self.lists.load_failed(&id, load);
        }
        // The next songs of a playlist played before all of it was in join the queue.
        let entries: Vec<Entry> = page.tracks.into_iter().zip(page.set_ids.into_iter().chain(std::iter::repeat(None))).map(|(t, s)| Entry::listed(t, &id, s)).collect();
        let playing_it = play.source() == Some(Target::Playlist(id.clone()));
        play.with(|p| {
            if let Some(filled) = p.queue.fill_saved(None, &id, load, entries, more, playing_it) {
                if filled.ran_out {
                    p.next();
                } else if filled.was_at_end && !p.buffering {
                    p.prefetch_next();
                }
                p.top_up();
            }
        });
        if let Some(done) = page.done {
            self.load_done(&id, done);
        }
    }

    fn load_done(&mut self, id: &str, done: Done) {
        match done {
            Done::Kept if self.wants_downloaded(id) && self.lists.get(id).is_some_and(|o| o.complete) => self.download_all_kept(id),
            Done::Kept => {}
            Done::Reload(s) => self.start_load(s),
            Done::NotKept => {
                if matches!(&self.play_pending, Some((Target::Playlist(p), ..)) if p == id) {
                    self.play_pending = None;
                }
                if self.page_list() == Some(id) {
                    self.loading = false;
                    self.load_failed = true;
                }
            }
        }
    }

    // ------------------------------------------------------------------ playing

    /// What a play from this page plays from (`actions::page_source`).
    fn page_source(&self) -> Option<Target> {
        match &self.page {
            Page::Album(id) => Some(Target::Album(id.clone())),
            Page::Playlist(id) => Some(Target::Playlist(id.clone())),
            Page::Library(LibTab::Songs) => Some(Target::Playlist(LIKED_MUSIC.into())),
            Page::Library(LibTab::Saved) => Some(Target::Playlist(LIBRARY_SONGS.into())),
            Page::Artist(id) => Some(Target::Artist(id.clone())),
            _ => None,
        }
    }

    /// `tracks` are all of the playlist on screen that's still coming in: the rest follows.
    fn page_fill(&self, tracks: &[Track]) -> Option<QueueFill> {
        let id = self.page_list().filter(|id| self.lists.receiving(id))?;
        let o = self.lists.get(id).filter(|o| o.c.tracks.len() == tracks.len())?;
        Some(QueueFill { id: id.to_owned(), load: o.load, ran_out: false })
    }

    /// The songs of the list kept as `id`, when they're the ones the app shows: as many as
    /// it says (`count`), with the same song (`song`) at the row tapped.
    fn whole_list(&self, id: &str, v: &Value) -> Option<Vec<Track>> {
        let tracks = &self.lists.get(id)?.c.tracks;
        let row = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
        let same = v["count"].as_u64() == Some(tracks.len() as u64) && tracks.get(row).is_some_and(|t| v["song"].as_str() == Some(t.id.as_str()));
        same.then(|| tracks.clone())
    }

    /// `tracks` to play from the playlist the queue now plays from: each knows its row
    /// when they're all of it as kept here, in its order (`collections::listed`).
    fn listed(&self, source: Option<&Target>, tracks: Vec<Track>) -> Vec<Entry> {
        let kept = match source {
            Some(Target::Playlist(id)) => self.lists.get(id).map(|o| &o.c).filter(|c| same_rows(c, &tracks)),
            _ => None,
        };
        match kept {
            Some(c) => tracks.into_iter().zip(&c.set_ids).map(|(t, s)| Entry::listed(t, &c.id, s.clone())).collect(),
            None => tracks.into_iter().map(Entry::from).collect(),
        }
    }

    /// Play a kept album or playlist from the start, or from the song `from` when it has
    /// it; one still coming in fills the queue as the rest arrives
    /// (`collections::play_opened`).
    fn play_opened(&mut self, id: &str, shuffled: bool, from: Option<&str>, play: &Play) {
        let Some(o) = self.lists.get(id).filter(|o| !o.c.tracks.is_empty()) else { return };
        let at = from.and_then(|song| o.c.tracks.iter().position(|t| t.id == song)).unwrap_or(0);
        let fill = self.lists.receiving(id).then(|| QueueFill { id: id.to_owned(), load: o.load, ran_out: false });
        let source = if o.c.is_album { Target::Album(id.to_owned()) } else { Target::Playlist(id.to_owned()) };
        let tracks = self.listed(Some(&source), o.c.tracks.clone());
        play.set_source(Some(source));
        if shuffled {
            play.with(|p| p.play_shuffled(tracks, fill));
        } else {
            play.with(|p| p.play_list_filling(tracks, at, fill));
        }
    }

    // ------------------------------------------------------------------ acts

    /// Something tapped on a page, as JSON shaped like the desktop's `ui::Action`
    /// (`{"type": "Play", "tracks": […], "index": 2}`…). What it asks of the frame comes back.
    pub(crate) fn act(&mut self, json: &str, play: &Play) -> anyhow::Result<Outcome> {
        let v: Value = serde_json::from_str(json)?;
        let mut out = Outcome::default();
        let hidden = |t: &Track| play.hide_explicit() && t.explicit;
        if self.download_act(str_of(&v, "type")?, &v, play)? {
            self.changed();
            return Ok(out);
        }
        if self.edit_act(str_of(&v, "type")?, &v, &mut out)? {
            return Ok(out);
        }
        if self.export_act(str_of(&v, "type")?, &v)? {
            return Ok(out);
        }
        if self.select_act(str_of(&v, "type")?, &v, play, &mut out)? {
            return Ok(out);
        }
        if self.queue_pick_act(str_of(&v, "type")?, &v, play)? || self.playlists_act(str_of(&v, "type")?, &v, play)? {
            self.changed();
            return Ok(out);
        }
        if play.jam_guest()
            && let Some(cmd) = guest_song(&v)
        {
            play.with_room(|p, s| p.jam_request(s, cmd));
            return Ok(out);
        }
        // A whole list as shown, by its name (`list_view`'s `list`).
        let whole = match v.get("list").and_then(Value::as_str).filter(|_| matches!(v["type"].as_str(), Some("Play" | "Shuffle"))) {
            None => None,
            Some(id) => match self.whole_list(id, &v) {
                Some(tracks) => Some(tracks),
                None => {
                    out.stale = true;
                    return Ok(out);
                }
            },
        };
        let songs = || -> anyhow::Result<Vec<Track>> { whole.map_or_else(|| of(&v, "tracks"), Ok) };
        // Another play asked for: a song's link still being looked up is dropped
        // (`playback::drop_pending_play`).
        if matches!(str_of(&v, "type")?, "Play" | "PlayFound" | "QueueJump" | "Shuffle" | "PlayCollection" | "PlayFrom" | "Radio" | "Mix") {
            self.drop_link_play();
        }
        match str_of(&v, "type")? {
            // In someone else's room, what would change its playback goes to the host
            // instead (`jam::guest_action`).
            "Play" | "PlayFound" if play.jam_guest() => {
                let tracks = songs()?;
                let i = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                play.with_room(|p, s| p.jam_guest_play(s, tracks, i));
            }
            "Shuffle" | "PlayCollection" | "PlayFrom" | "QueueCollection" if play.jam_guest() => toast(crate::tr!("jam-add-one")),
            // A row: the list from it. The song playing pauses or goes on instead.
            kind @ ("Play" | "PlayFound") => {
                let tracks = songs()?;
                let i = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let current = play.read(|p| p.current_id().map(str::to_owned));
                // Unless it's tapped in another list than the queue's: then it plays again
                // from there, and the queue is that list (`actions::click_replays`).
                if tracks.get(i).is_some_and(|t| current.as_deref() == Some(t.id.as_str())) && play.read(|p| p.resume_at.is_none()) && !self.tap_replays(play) {
                    play.with(|p| p.toggle());
                } else if tracks.get(i).is_some_and(|t| !hidden(t)) {
                    let source = self.page_source();
                    if kind == "PlayFound" {
                        play.set_source(source);
                        play.set_list(self.page_queue_list());
                        play.with(|p| p.play_list(tracks, i));
                    } else {
                        let fill = self.page_fill(&tracks);
                        let entries = self.listed(source.as_ref(), tracks);
                        play.set_source(source);
                        play.set_list(self.page_queue_list());
                        play.with(|p| p.play_list_filling(entries, i, fill));
                    }
                }
            }
            "Shuffle" => {
                let tracks = songs()?;
                if !tracks.is_empty() {
                    let source = self.page_source();
                    let fill = self.page_fill(&tracks);
                    let entries = self.listed(source.as_ref(), tracks);
                    play.set_source(source);
                    play.set_list(self.page_queue_list());
                    play.with(|p| p.play_shuffled(entries, fill));
                }
            }
            "TogglePlay" => play.with(|p| p.toggle()),
            "PlayCollection" => {
                let target: Target = of(&v, "target")?;
                let shuffle = v.get("shuffle").and_then(Value::as_bool).unwrap_or(false);
                self.play_pending_from = None;
                match &target {
                    Target::Album(id) | Target::Playlist(id) if self.lists.get(id).is_some() => {
                        let id = id.clone();
                        self.play_opened(&id, shuffle, None, play);
                    }
                    _ => {
                        self.queue_pending.retain(|(p, _)| *p != target);
                        toast(crate::tr!("status-starting-playback"));
                        self.play_pending = Some((target.clone(), shuffle, play.drops()));
                        match target {
                            Target::Playlist(id) => self.load_list(&id, false, false),
                            target => self.backend.request(Req::PlayCollection { target }),
                        }
                    }
                }
            }
            // A song in a playlist's panel on Home: the playlist from that song. The song
            // playing pauses or goes on instead.
            "PlayFrom" => {
                let id = str_of(&v, "id")?.to_owned();
                let song = str_of(&v, "song")?.to_owned();
                let target = Target::Playlist(id.clone());
                if play.read(|p| p.current_id() == Some(song.as_str())) && play.source().as_ref() == Some(&target) {
                    play.with(|p| p.toggle());
                } else if self.lists.get(&id).is_some() {
                    self.play_opened(&id, false, Some(&song), play);
                } else {
                    self.queue_pending.retain(|(p, _)| *p != target);
                    toast(crate::tr!("status-starting-playback"));
                    self.play_pending = Some((target, false, play.drops()));
                    self.play_pending_from = Some(song);
                    self.load_list(&id, false, false);
                }
            }
            "QueueCollection" => {
                let target: Target = of(&v, "target")?;
                let next = v.get("next").and_then(Value::as_bool).unwrap_or(false);
                let whole = match &target {
                    Target::Album(id) | Target::Playlist(id) => self.lists.get(id).filter(|o| o.complete).map(|o| o.c.tracks.clone()),
                    _ => None,
                };
                match whole {
                    Some(tracks) => queue_tracks(play, tracks, next),
                    None => {
                        self.queue_pending.retain(|(p, _)| *p != target);
                        self.queue_pending.push((target.clone(), next));
                        self.backend.request(Req::PlayCollection { target });
                    }
                }
            }
            "Open" => match of::<Target>(&v, "target")? {
                Target::Song(t) if hidden(&t) => {}
                // Hosting a room, a song tapped plays now and what people queued stays after it.
                Target::Song(t) if play.jam_host() => {
                    if play.read(|p| p.current_id() != Some(t.id.as_str())) {
                        play.with_room(|p, s| {
                            let entry = s.host_entry(t, false);
                            p.queue.play_now(entry);
                            p.jam_reorder(s);
                            p.play_current();
                        });
                    }
                }
                // Autoplay off: the song plays on its own (#648).
                Target::Song(t) if !play.read(|p| p.settings.autoplay) => {
                    if play.read(|p| p.current_id() != Some(t.id.as_str())) {
                        play.set_source(None);
                        play.with(|p| {
                            p.radio_pending = None;
                            p.play_for_radio(t);
                        });
                    }
                }
                Target::Song(t) => play.with(|p| p.start_radio(t, None)),
                Target::Album(id) => out.go = Some(Page::Album(id)),
                // Library › Songs is a tab, not a playlist page.
                Target::Playlist(id) if id == LIBRARY_SONGS => out.go = Some(Page::Library(LibTab::Saved)),
                Target::Playlist(id) => out.go = Some(Page::Playlist(id)),
                Target::Artist(id) => out.go = Some(Page::Artist(id)),
            },
            "Radio" => {
                let t: Track = of(&v, "track")?;
                if !hidden(&t) {
                    play.with(|p| p.start_radio(t, None));
                }
            }
            "Mix" => {
                let t: Track = of(&v, "track")?;
                let mix = str_of(&v, "mix")?.to_owned();
                if !hidden(&t) {
                    play.with(|p| p.start_radio(t, Some(mix)));
                }
            }
            "PlayNext" => {
                let t: Track = of(&v, "track")?;
                if !hidden(&t) {
                    let start = play.with_room(|p, s| {
                        let start = p.queue.play_next(s.host_entry(t, true));
                        p.jam_reorder(s);
                        start
                    });
                    toast(crate::tr!("status-playing-next"));
                    play.with(|p| if start { p.play_current() } else { p.prefetch_next() });
                }
            }
            "Enqueue" => {
                let t: Track = of(&v, "track")?;
                if !hidden(&t) {
                    let start = play.with_room(|p, s| {
                        let start = p.queue.enqueue(s.host_entry(t, false));
                        p.jam_reorder(s);
                        start
                    });
                    toast(crate::tr!("status-added-queue"));
                    if start {
                        play.with(|p| p.play_current());
                    }
                }
            }
            // Now playing's ⋮: Search lyrics… or Reset to automatic lyrics (`play::lyrics`).
            "Lyrics" => play.lyrics_act(v.get("cmd").unwrap_or(&Value::Null))?,
            // A lyric line's menu (`karaoke::copy_menu`).
            kind @ ("CopyLyricLine" | "CopyLyrics") => {
                let line = (kind == "CopyLyricLine").then(|| v.get("line").and_then(Value::as_u64).unwrap_or(0) as usize);
                if let Some(text) = play.lyric_text(line) {
                    out.copy = Some(text);
                    toast(if line.is_some() { crate::tr!("player-lyric-line-copied") } else { crate::tr!("player-lyrics-copied") });
                }
            }
            "Share" => {
                out.copy = Some(share_url(&of(&v, "target")?));
                toast(crate::tr!("status-link-copied"));
            }
            "Download" => {
                let track: Track = of(&v, "track")?;
                toast(crate::tr!("status-downloading", title = track.title.as_str()));
                let for_video = play.read(|p| if p.playing_as().is_some_and(|s| s.id == track.id && !s.has_video()) { p.current_id().map(str::to_owned) } else { None });
                self.backend.request(Req::Download { track, for_video });
            }
            // These need an account: as the desktop says, signed out.
            "Like" if !self.logged_in => self.toast(crate::tr!("status-sign-in-like")),
            "Dislike" if !self.logged_in => self.toast(crate::tr!("status-sign-in-rate")),
            "AddToPlaylist" if !self.logged_in => self.toast(crate::tr!("status-sign-in-edit")),
            "NewPlaylist" if !self.logged_in => self.toast(crate::tr!("status-sign-in-create")),
            "AddToPlaylist" => {
                let tracks: Vec<Track> = of(&v, "tracks")?;
                // One song: YouTube Music says which playlists have it, to tick them.
                let known = match &tracks[..] {
                    [t] => {
                        self.backend.request(Req::PlaylistsWith(t.id.clone()));
                        Membership::Asking
                    }
                    _ => Membership::AddOnly,
                };
                self.dialog = Some(Dialog::PickPlaylist { tracks, ticks: Ticks::new(known) });
            }
            // A playlist's row in Add to playlist: ticked or unticked here, and Done applies
            // what changed (`PickPlaylistDone`); closed otherwise, nothing does.
            "PickPlaylist" => {
                let id = str_of(&v, "id")?;
                if let Some(Dialog::PickPlaylist { ticks, .. }) = &mut self.dialog {
                    ticks.toggle(id);
                }
            }
            "NewPlaylist" => {
                let tracks: Vec<Track> = v.get("tracks").map(|_| of(&v, "tracks")).transpose()?.unwrap_or_else(|| match &self.dialog {
                    Some(Dialog::PickPlaylist { tracks, .. }) => tracks.clone(),
                    _ => Vec::new(),
                });
                self.dialog = Some(Dialog::NewPlaylist { tracks });
            }
            "CreatePlaylist" => {
                let title = str_of(&v, "title")?.trim().to_owned();
                if let Some(Dialog::NewPlaylist { tracks }) = &self.dialog
                    && !title.is_empty()
                {
                    let video_ids = tracks.iter().map(|t| t.id.clone()).collect();
                    self.backend.request(Req::CreatePlaylist { title, video_ids });
                    self.dialog = None;
                }
            }
            // A past search out of the account's history, from the box's suggestions.
            "ForgetSearch" => self.forget_search(str_of(&v, "token")?.to_owned()),
            "SongInfo" => {
                let mut t: Track = of(&v, "track")?;
                // Some home feed songs have no length until they play: then the stream's.
                if t.duration.is_none() {
                    t.duration = play.stream_secs(&t.id);
                }
                // Uploads have none to ask for.
                let credits = if crate::ytm::upload_entity(&t.id).is_none() {
                    self.backend.request(Req::Credits(t.clone()));
                    SongCredits::Loading
                } else {
                    SongCredits::None
                };
                self.dialog = Some(Dialog::SongInfo { track: t, credits });
            }
            "CloseDialog" => {
                // The download question shows when no other dialog does: closing it is Cancel.
                if self.dialog.take().is_none() {
                    self.download_answered(false);
                }
            }
            // A playlist page's Delete: only your own (`pages.rs`, `own`).
            "DeletePlaylist" => {
                if let Page::Playlist(id) = self.page.clone()
                    && !matches!(id.as_str(), "LM" | "SE")
                    && let Some(o) = self.lists.get(&id)
                    && self.logged_in
                    && o.c.owned
                    && !o.c.is_album
                {
                    self.dialog = Some(Dialog::ConfirmDelete { id, title: o.c.title.clone() });
                }
            }
            // The answer to Already in the playlist: all of them, or just the new ones.
            "AddDuplicates" => {
                if let Some(Dialog::ConfirmAddDuplicates { playlist_id, tracks, .. }) = self.dialog.take() {
                    let how = if v.get("add").and_then(Value::as_bool).unwrap_or(false) { crate::ytm::Duplicates::Add } else { crate::ytm::Duplicates::Skip };
                    self.add_to_playlist(playlist_id, &tracks, how, false);
                }
            }
            "DeleteUpload" => {
                let t: Track = of(&v, "track")?;
                if let Some(entity) = crate::ytm::upload_entity(&t.id) {
                    self.dialog = Some(Dialog::ConfirmDeleteUpload { entity, title: t.title });
                }
            }
            "DeleteUploadConfirmed" => {
                if let Some(Dialog::ConfirmDeleteUpload { entity, title }) = self.dialog.take() {
                    self.backend.request(Req::DeleteUpload { entity, title });
                }
            }
            "DeleteConfirmed" => {
                if let Some(Dialog::ConfirmDelete { id, .. }) = self.dialog.take() {
                    out.go = self.delete_soon(id);
                }
            }
            "ClearCache" => {
                self.dialog = None;
                crate::settings::clear_cache(&self.backend);
            }
            // Library › Uploads' Upload music: the songs picked.
            "UploadFiles" => self.upload_files(v.get("files").unwrap_or(&Value::Null)),
            // Library › Playlists' card menu: pinned ones show first, last pinned first.
            "Pin" => {
                let id = str_of(&v, "id")?.to_owned();
                self.pinned.retain(|p| *p != id);
                if v.get("on").and_then(Value::as_bool).unwrap_or(false) {
                    self.pinned.insert(0, id);
                }
                if let Err(e) = std::fs::write(backend_pinned(&self.backend), serde_json::to_vec(&self.pinned)?) {
                    log::warn!("pinned playlists: {e}");
                }
                self.changed();
            }
            "SaveToLibrary" if !self.logged_in => self.toast(crate::tr!("status-sign-in-save")),
            "Subscribe" if !self.logged_in => self.toast(crate::tr!("status-sign-in-subscribe")),
            "Like" => {
                let t: Track = of(&v, "track")?;
                if v.get("like").and_then(Value::as_bool).unwrap_or(true) {
                    // Liked again while its unlike waits: that unlike just doesn't go.
                    if self.unliking_soon(&t.id) {
                        self.undo(play);
                    } else {
                        self.set_liked(std::slice::from_ref(&t), true);
                        self.backend.request(Req::Like { video_id: t.id, like: true });
                    }
                } else if let Some(id) = t.stands_for.clone() {
                    // The song standing in for a music video: both likes go.
                    let video = Track { id, video: true, stands_for: None, ..t.clone() };
                    let send = Req::UnlikeBoth { song: t.id.clone(), video: video.id.clone() };
                    self.unlike_soon(vec![t, video], send);
                } else {
                    let send = Req::Like { video_id: t.id.clone(), like: false };
                    self.unlike_soon(vec![t], send);
                }
            }
            "RemoveDislike" => {
                let id = str_of(&v, "id")?.to_owned();
                self.backend.request(Req::RemoveRating { video_id: id, was_disliked: true });
            }
            "Dislike" => {
                let t: Track = of(&v, "track")?;
                let id = Some(t.id.as_str());
                let skip_generation = play.read(|p| (p.current_id() == id || p.playing_id() == id).then_some(p.generation));
                self.rating(|r| r == t.id);
                self.set_liked(std::slice::from_ref(&t), false);
                self.backend.request(Req::Dislike { video_id: t.id, skip_generation });
            }
            "SaveToLibrary" => {
                let target: Target = of(&v, "target")?;
                let save = v.get("save").and_then(Value::as_bool).unwrap_or(true);
                self.backend.request(Req::SaveToLibrary { target, save });
            }
            "Subscribe" => {
                let on = v.get("on").and_then(Value::as_bool).unwrap_or(true);
                // One at a time, and not queued: the pill is greyed out while one runs.
                if self.subscribing.is_none()
                    && let Some(a) = self.artist.as_mut().filter(|a| a.subscribed != on)
                    && let Some(channel_id) = a.channel_id.clone()
                {
                    // Shown at once; put back if YouTube Music refuses it.
                    a.subscribed = on;
                    self.subscribing = Some((channel_id.clone(), on));
                    self.backend.request(Req::Subscribe { channel_id, on });
                }
            }
            "Undo" => self.undo(play),
            // Up next: a queued song to play next or out, or all of it but the one playing.
            "QueueNext" => self.queue_next(v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize, play),
            "QueueRemove" => self.queue_remove(v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize, play),
            "QueueClear" => self.queue_clear(play),
            // Up next scrolled to its end: more songs like its last one.
            "QueueMore" => play.with(|p| p.more()),
            // A queued song dragged to `gap`, checked to still be the song it was.
            "QueueMove" => {
                let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as usize;
                self.queue_move(n("from"), n("gap"), str_of(&v, "id")?, play);
            }
            // Up next's Save queue to a playlist: each of its songs once, as Add to playlist.
            "SaveQueue" => {
                let tracks = play.read(|p| p.queue.songs_once());
                if !tracks.is_empty() {
                    return self.act(&json!({ "type": "AddToPlaylist", "tracks": tracks }).to_string(), play);
                }
            }
            // The app came up (`App::logic`): opened with a link (a jam invite, a song, a
            // playlist), that's what's wanted, not last session's song (Settings › Playback ›
            // Resume playback when the app opens), once per run.
            "Opened" => {
                static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
                let first = FIRST.swap(false, std::sync::atomic::Ordering::Relaxed);
                match v.get("link").and_then(Value::as_str).filter(|l| crate::link::parse(l).is_some()) {
                    Some(link) => self.open_link(link, play, &mut out)?,
                    None if first && crate::settings::flag("resume_on_open", false) => play.with(crate::player::Player::resume_on_open),
                    None => {}
                }
            }
            // The link in the search box picked, or one the app was sent (`Action::OpenLink`).
            "OpenLink" => self.open_link(str_of(&v, "text")?, play, &mut out)?,
            // Remove from playlist, on a row of the playlist shown (`Action::RemoveFromPlaylist`).
            "RemoveFromPlaylist" => {
                let playlist = str_of(&v, "playlist")?.to_owned();
                let mut rows: Vec<usize> = of(&v, "rows")?;
                rows.sort_unstable();
                rows.dedup();
                let own = self.page_list() == Some(playlist.as_str()) && self.lists.get(&playlist).is_some_and(|o| o.c.owned && !o.c.is_album);
                if own {
                    let c = &self.lists.get(&playlist).expect("just found").c;
                    rows.retain(|&i| c.set_ids.get(i).is_some_and(Option::is_some));
                    if rows.is_empty() {
                        self.toast(crate::tr!("status-playlist-reload"));
                    } else {
                        self.remove_playlist_rows(playlist, &rows);
                    }
                }
            }
            // On a queued song: the row it was played from; one gone meanwhile stays gone.
            "RemoveQueuedFromPlaylist" => {
                let row = crate::player::queue::Row { playlist: str_of(&v, "playlist")?.to_owned(), set_id: str_of(&v, "setId")?.to_owned() };
                if let Some(i) = self.own_row(&row, play) {
                    self.remove_playlist_rows(row.playlist, &[i]);
                }
            }
            // The toast went: what its Undo could take back stands, and one that waited shows.
            "ToastGone" => {
                self.settle();
                if let Some(msg) = self.toast_after_unlike.take() {
                    toast(msg);
                }
            }
            "SignIn" => self.start_sign_in(),
            "SignOut" => {
                self.settle_now();
                self.backend.request(Req::Logout);
            }
            "HomeChip" => {
                let params = v.get("params").and_then(Value::as_str).map(str::to_owned);
                if let Some(h) = &mut self.home {
                    h.shelves.clear();
                    for c in &mut h.chips {
                        c.selected = false;
                    }
                }
                self.home_loading = true;
                self.home_mood = params.is_some();
                self.request_home(params);
            }
            // Home scrolled near its end: its next shelves.
            "HomeMore" => {
                if let Some(h) = &mut self.home
                    && h.loading_more.is_none()
                    && let Some(token) = h.continuation.clone()
                {
                    h.loading_more = Some(Instant::now());
                    self.backend.request(Req::HomeMore(token));
                }
            }
            // Quick picks scrolled to its end: more of them, once.
            "MorePicks" => {
                let hl = self.hl;
                if let Some(h) = &mut self.home
                    && !h.picks_loading
                    && !h.picks_expanded
                    && let Some(ShelfKind::Songs { tracks, .. }) = crate::model::quick_picks(&h.shelves, hl).map(|i| &h.shelves[i].kind)
                    && let Some(seed) = tracks.last().map(|t| t.id.clone())
                {
                    h.picks_loading = true;
                    self.backend.request(Req::MoreQuickPicks(seed));
                }
            }
            "SearchAll" => {
                let section = match v.get("section").and_then(Value::as_str) {
                    Some("Songs") => Some(SearchSection::Songs),
                    Some("Videos") => Some(SearchSection::Videos),
                    // Every artist, album or playlist found, where the shelf shows the few
                    // YouTube Music's own answer ranked.
                    Some("Artists") => Some(SearchSection::Artists),
                    Some("Albums") => Some(SearchSection::Albums),
                    Some("Playlists") => Some(SearchSection::Playlists),
                    _ => None,
                };
                self.search_all = match (&self.page, section) {
                    (Page::Search(q), Some(s)) => Some((q.clone(), self.scope_for(q), s)),
                    _ => None,
                };
            }
            // YT Music, Library and Uploads over a search's results (`pages::scope_tabs`):
            // they swap in place, and the one shown refreshes.
            "SearchScope" => {
                let scope = match str_of(&v, "scope")? {
                    "Library" => Scope::Library,
                    "Uploads" => Scope::Uploads,
                    _ => Scope::Everywhere,
                };
                if let Page::Search(q) = &self.page {
                    if scope == self.scope_for(q) {
                        self.refresh();
                    } else {
                        self.search_scope = (q.clone(), scope);
                        self.page_loaded(self.page.clone());
                    }
                }
            }
            // Show all's end in sight: its next page.
            "SearchMore" => {
                let section = if str_of(&v, "section")? == "Videos" { SearchSection::Videos } else { SearchSection::Songs };
                // Only YouTube Music's own results come in pages.
                let everywhere = matches!(&self.page, Page::Search(q) if self.scope_for(q) == Scope::Everywhere);
                if let Some(r) = self.search.as_mut().filter(|_| everywhere) {
                    let (loading, more) = match section {
                        SearchSection::Songs => (&mut r.tracks_more_loading, &r.tracks_more),
                        SearchSection::Videos => (&mut r.videos_more_loading, &r.videos_more),
                        SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists => return Ok(out),
                    };
                    if !*loading && let Some(token) = more.clone() {
                        *loading = true;
                        self.backend.request(Req::SearchMore { query: r.query.clone(), scope: r.scope, section, token });
                    }
                }
            }
            "ArtistReleases" => {
                let i = v.get("shelf").and_then(Value::as_u64).unwrap_or(0) as usize;
                if let Some(a) = &mut self.artist
                    && let Some(source) = a.releases.get_mut(i).and_then(|s| s.start())
                {
                    self.backend.request(Req::ArtistReleases { id: a.id.clone(), asked: a.asked, shelf: i, source });
                }
            }
            // A Home section's ⋮ › Hide this section (`shelf_header_menu`).
            "HideHomeSection" => {
                let title = str_of(&v, "title")?.to_owned();
                let mut hidden = hidden_home();
                if !hidden.contains(&title) {
                    hidden.push(title);
                    set_hidden_home(&hidden);
                }
            }
            // Pin to Listen again, or unpin, by the toggle its card carried (`Action::SpeedDial`).
            "SpeedDial" => {
                let target: Target = of(&v, "target")?;
                let pin = v.get("pin").and_then(Value::as_bool).unwrap_or(true);
                self.backend.request(Req::SpeedDial { target, pin });
            }
            // An album row's artist credited without a profile: looked up from its song.
            "SongArtist" => self.open_song_artist(str_of(&v, "video")?, str_of(&v, "name")?),
            "Refresh" => self.refresh(),
            "Find" => {
                let page = self.page.clone();
                self.find.set_query(&page, str_of(&v, "query")?.to_owned());
            }
            "Sort" => {
                let page = self.page.clone();
                self.find.set_sort(&page, sort_of(str_of(&v, "sort")?));
            }
            other => anyhow::bail!("unknown act {other}"),
        }
        self.changed();
        Ok(out)
    }

    // ------------------------------------------------------------------ menus

    /// A song's menu (`widgets::song_menu`): `album`, a song card's album when the song
    /// doesn't name one.
    /// `queued`: the song's place in the queue, for Up next's rows: Play next moves it
    /// there, and Remove from queue stands for Add to queue. `remove`: what Remove from
    /// playlist does, for a row of your own playlist (`widgets::PlaylistRemove`).
    pub(crate) fn song_menu(&self, t: &Track, album: Option<&str>, queued: Option<usize>, remove: Option<Value>) -> Value {
        let target = json!({ "Song": t });
        let mut items = vec![
            {
                let liked = self.liked.contains(&t.id);
                item(Some("HEART"), if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like-song") }, json!({ "type": "Like", "track": t, "like": !liked }))
            },
            item(Some("THUMBS_DOWN"), crate::tr!("ui-dislike-song"), json!({ "type": "Dislike", "track": t })),
            item(Some("LIST_PLUS"), crate::tr!("ui-add-playlist"), json!({ "type": "AddToPlaylist", "tracks": [t] })),
        ];
        if let Some(act) = remove {
            items.push(item(Some("LIST_MINUS"), crate::tr!("ui-remove-playlist"), act));
        }
        if let Some(saved) = crate::ytm::in_library(&t.id) {
            items.push(item(Some("LIBRARY"), if saved { crate::tr!("ui-remove-library") } else { crate::tr!("ui-save-library") }, json!({ "type": "SaveToLibrary", "target": target, "save": !saved })));
        }
        // Only a song seen on Listen again, signed in, carried YouTube Music's pin toggle: it
        // follows the song wherever it's listed, as Save to library does.
        if let Some(pinned) = crate::ytm::speed_dial_song(&t.id) {
            items.push(speed_dial_item(&target, pinned));
        }
        items.push(item(None, crate::tr!("ui-copy-link"), json!({ "type": "Share", "target": target })));
        items.extend(self.download_items(t));
        items.push(divider());
        match queued {
            Some(i) => {
                items.push(item(Some("SKIP_FORWARD"), crate::tr!("player-play-next"), json!({ "type": "QueueNext", "index": i })));
                items.push(item(Some("LIST_MINUS"), crate::tr!("ui-remove-queue"), json!({ "type": "QueueRemove", "index": i })));
            }
            None => {
                items.push(item(Some("SKIP_FORWARD"), crate::tr!("player-play-next"), json!({ "type": "PlayNext", "track": t })));
                items.push(item(Some("LIST_MUSIC"), crate::tr!("ui-add-queue"), json!({ "type": "Enqueue", "track": t })));
            }
        }
        items.push(item(Some("RADIO"), crate::tr!("player-start-radio"), json!({ "type": "Radio", "track": t })));
        let album = t.album.as_ref().and_then(|a| a.id.clone()).or_else(|| album.map(str::to_owned));
        if album.is_some() || t.first_artist_id().is_some() {
            items.push(divider());
        }
        if let Some(id) = album {
            items.push(item(Some("DISC_3"), crate::tr!("player-go-to-album"), json!({ "type": "Open", "target": { "Album": id } })));
        }
        if let Some(id) = t.first_artist_id() {
            items.push(item(Some("USER"), crate::tr!("player-go-to-artist"), json!({ "type": "Open", "target": { "Artist": id } })));
        }
        if crate::jam::is_video_id(&t.id) {
            items.push(item(Some("MUSIC"), crate::tr!("ui-song-info"), json!({ "type": "SongInfo", "track": t })));
        }
        if crate::ytm::upload_entity(&t.id).is_some() {
            items.push(divider());
            items.push(item(Some("TRASH_2"), crate::tr!("dialog-delete-upload"), json!({ "type": "DeleteUpload", "track": t })));
        }
        Value::Array(items)
    }

    /// A card's menu (`widgets::card_menu_contents`); a song card's is the song's.
    pub(crate) fn card_menu(&self, card: &Card) -> Value {
        if let Target::Song(t) = &card.target {
            return self.song_menu(t, card.album.as_deref(), None, None);
        }
        let target = serde_json::to_value(&card.target).unwrap_or(Value::Null);
        let list = matches!(card.target, Target::Album(_) | Target::Playlist(_));
        let mut items = vec![
            item(Some("PLAY"), crate::tr!("ui-play"), json!({ "type": "PlayCollection", "target": target, "shuffle": false })),
            item(Some("SHUFFLE"), crate::tr!("ui-shuffle-play"), json!({ "type": "PlayCollection", "target": target, "shuffle": true })),
        ];
        if list {
            items.push(item(Some("SKIP_FORWARD"), crate::tr!("player-play-next"), json!({ "type": "QueueCollection", "target": target, "next": true })));
            items.push(item(Some("LIST_MUSIC"), crate::tr!("ui-add-queue"), json!({ "type": "QueueCollection", "target": target, "next": false })));
        }
        items.push(item(None, crate::tr!("settings-open"), json!({ "type": "Open", "target": target })));
        if list {
            items.push(self.card_download_item(&card.target, &card.title));
        }
        if let Target::Album(id) = &card.target
            && let Some(saved) = crate::ui::saved::album(id).filter(|_| !crate::ytm::uploaded(id))
        {
            items.push(item(Some("LIBRARY"), if saved { crate::tr!("ui-remove-library") } else { crate::tr!("ui-save-library") }, json!({ "type": "SaveToLibrary", "target": target, "save": !saved })));
        }
        // Pinning is offered where pinned ones show first: Library › Playlists.
        if let Target::Playlist(id) = &card.target
            && self.page == Page::Library(LibTab::Playlists)
        {
            let pinned = self.pinned.contains(id);
            let (glyph, label) = if pinned { ("PIN_OFF", crate::tr!("widget-unpin-playlist")) } else { ("PIN", crate::tr!("widget-pin-playlist")) };
            items.push(item(Some(glyph), label, json!({ "type": "Pin", "id": id, "on": !pinned })));
            // The phone's sidebar is Library › Playlists: hidden from it, or shown there again.
            items.extend(self.hide_item(id));
        } else if let Some(pinned) = crate::ytm::speed_dial(&card.target) {
            // Only an item whose Listen again card, signed in, carried the pin toggle.
            items.push(speed_dial_item(&target, pinned));
        }
        items.push(divider());
        items.push(item(None, crate::tr!("ui-copy-link"), json!({ "type": "Share", "target": target })));
        Value::Array(items)
    }

    // ------------------------------------------------------------------ views

    /// What `page` shows now, as JSON for the app.
    pub(crate) fn view(&mut self, page: &Page, play: &Play) -> Value {
        let hide = play.hide_explicit();
        let shows = |t: &Track| !(hide && t.explicit);
        let cards = |cards: &[Card]| -> Vec<Card> { cards.iter().filter(|c| !matches!(&c.target, Target::Song(t) if !shows(t))).cloned().collect() };
        let state = json!({
            "loading": self.loading && *page == self.page,
            "failed": self.load_failed && *page == self.page,
            "offline": self.offline && *page == self.page,
            "signedIn": self.logged_in,
            // The tab over a search's results.
            "scope": match page {
                Page::Search(q) => Some(scope_key(self.scope_for(q))),
                _ => None,
            },
        });
        let mut body = match page {
            Page::Home => self.home_view(&shows, &cards),
            Page::Explore => match &self.explore {
                None => Value::Null,
                Some(e) => json!({
                    "newTitle": if self.logged_in { crate::tr!("nav-new-releases-for-you") } else { crate::tr!("nav-new-releases") },
                    "newAlbums": cards(&e.new_albums),
                    "top": rows(e.top.iter().filter(|t| shows(t))),
                    "charts": cards(&e.charts),
                    "moods": e.moods.iter().map(|g| json!({
                        "title": browse_label(&g.title),
                        "moods": g.moods.iter().map(|m| json!({ "title": browse_label(&m.title), "params": m.params, "color": format!("#{:06x}", m.color & 0xffffff) })).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                }),
            },
            Page::Mood(params) => match self.mood.as_ref().filter(|m| &m.params == params) {
                None => Value::Null,
                Some(m) => json!({ "title": browse_label(&m.title), "shelves": self.shelves(&m.shelves, None, false, &shows, &cards) }),
            },
            Page::Search(q) => match self.shown_results(q) {
                None => Value::Null,
                Some(s) => search_view(s, self.search_all.as_ref().filter(|(on, scope, _)| on == q && *scope == s.scope).map(|(.., s)| *s), &shows, &cards),
            },
            Page::Album(id) | Page::Playlist(id) => self.list_view(page, id, hide),
            Page::Library(LibTab::Songs) => self.list_view(page, LIKED_MUSIC, hide),
            Page::Library(LibTab::Saved) => self.list_view(page, LIBRARY_SONGS, hide),
            // The app's own count shows whatever YouTube Music says, signed out too.
            Page::Recap => json!({
                "own": play.listening_json(row),
                "youtube": self.recap.as_ref().map(|r| json!({
                    "playlists": cards(&r.playlists),
                    "shelves": self.shelves(&r.on_repeat, None, false, &shows, &cards),
                })),
            }),
            Page::Library(LibTab::History) => match self.history.clone() {
                None => Value::Null,
                Some(h) => {
                    let mut v = self.songs_view(page, &h, hide);
                    // As played, under each day's name; found or sorted, it's one list.
                    if v["shown"].is_null() {
                        v["days"] = self.history_days.iter().map(|(at, label)| json!({ "at": at, "label": label })).collect();
                    }
                    v
                }
            },
            Page::Library(LibTab::Downloads) => {
                let allow_song = play.read(|p| p.allows_song_versions());
                self.downloads_view(page, hide, allow_song)
            }
            Page::Library(LibTab::Uploads) => match self.uploads.clone() {
                None => Value::Null,
                Some(u) => self.songs_view(page, &u, hide),
            },
            Page::Library(tab @ (LibTab::Playlists | LibTab::Albums | LibTab::Artists | LibTab::Podcasts)) => {
                // The Downloads playlist leads the account's own.
                let downloads = if *tab == LibTab::Playlists && self.library.is_some() { self.downloads_entry(hide) } else { Value::Null };
                match &self.library {
                    None => Value::Null,
                    Some(l) => {
                        let list = match tab {
                            LibTab::Playlists => &l.playlists,
                            LibTab::Albums => &l.albums,
                            LibTab::Artists => &l.artists,
                            _ => &l.podcasts,
                        };
                        let list = cards(list);
                        let order = self.find.cards(page, &list);
                        let order = if *tab == LibTab::Playlists { crate::lists::pinned_first(&self.pinned, &list, order) } else { order };
                        let (sort, label, options) = self.sort_of(page, false);
                        // A part that didn't load is empty only for now, so it gets no message.
                        let failed = match tab {
                            LibTab::Albums => l.albums_failed,
                            LibTab::Artists => l.artists_failed,
                            _ => false,
                        };
                        json!({
                            "cards": order.iter().map(|&i| &list[i]).collect::<Vec<_>>(),
                            // Albums, Artists and Podcasts say "Nothing here yet" when empty.
                            "empty": *tab != LibTab::Playlists && list.is_empty() && !failed,
                            "newPlaylist": *tab == LibTab::Playlists,
                            "downloads": downloads,
                            "sort": json!({
                                "label": label,
                                "options": options.iter().filter(|_| !list.is_empty()).map(|(s, name)| json!({ "key": sort_key(*s), "label": name, "on": *s == sort })).collect::<Vec<_>>(),
                            }),
                        })
                    }
                }
            }
            Page::Artist(id) => match self.artist.as_ref().filter(|a| &a.id == id) {
                None => Value::Null,
                Some(a) => artist_view(a, self.subscribing.is_some(), &shows, &cards),
            },
            _ => Value::Null,
        };
        if let Some(o) = body.as_object_mut() {
            o.insert("select".into(), self.select_view(page));
        }
        self.playlists_view(page, &mut body, play);
        json!({ "state": state, "data": body })
    }

    fn home_view(&self, shows: &dyn Fn(&Track) -> bool, cards: &dyn Fn(&[Card]) -> Vec<Card>) -> Value {
        let Some(h) = &self.home else { return Value::Null };
        let chips: Vec<Value> = h.chips.iter().map(|c| json!({ "title": browse_label(&c.title), "params": c.params, "selected": c.selected })).collect();
        let chip = h.chips.iter().find(|c| c.selected).map(|c| c.title.clone());
        let picks = crate::model::quick_picks(&h.shelves, self.hl);
        let more_picks = !h.picks_loading && !h.picks_expanded;
        json!({
            "chips": chips,
            // A refresh keeps showing the feed; the skeleton is only for an empty one.
            "skeleton": self.home_loading && h.shelves.is_empty(),
            "shelves": self.shelves(&h.shelves, picks.filter(|_| more_picks), true, shows, cards),
            // Each chip's feed scrolls on its own.
            "feed": chip,
            "more": h.continuation.is_some(),
            "loadingMore": h.loading_more.is_some(),
        })
    }

    /// Shelves as Home and a mood show them. `picks`: the Quick picks shelf, when it can
    /// still grow. `home`: the titles are Home's own.
    fn shelves(&self, shelves: &[Shelf], picks: Option<usize>, home: bool, shows: &dyn Fn(&Track) -> bool, cards: &dyn Fn(&[Card]) -> Vec<Card>) -> Vec<Value> {
        let mut out = Vec::new();
        // Home's sections hidden from their ⋮ menu stay out (`pages::home`).
        let hidden = if home { hidden_home() } else { Vec::new() };
        for (i, s) in shelves.iter().enumerate() {
            if hidden.contains(&s.title) {
                continue;
            }
            let title = if home { shelf_title(&s.title) } else { browse_label(&s.title) };
            // A Home section's ⋮: Hide this section (`widgets::shelf_header_menu`).
            let menu = home.then(|| {
                json!({
                    "label": crate::tr!("home-section-options", title = title),
                    "items": [item(Some("X"), crate::tr!("home-hide-section"), json!({ "type": "HideHomeSection", "title": s.title }))],
                })
            });
            match &s.kind {
                ShelfKind::Cards(list) => {
                    let list = cards(list);
                    if list.is_empty() {
                        continue;
                    }
                    // The account's own Listen again hides its strapline and picture.
                    let (strap, thumb) = if s.own { (None, None) } else { (s.strapline.as_deref(), s.strap_thumb.as_deref()) };
                    // A panel's songs, by its playlist: none yet while they're on their way.
                    let songs: serde_json::Map<String, Value> = match s.look {
                        ShelfLook::Panels => list
                            .iter()
                            .filter_map(|c| match &c.target {
                                Target::Playlist(id) => Some((id.clone(), rows(self.previews.get(id)?.iter().filter(|t| shows(t))))),
                                _ => None,
                            })
                            .collect(),
                        _ => Default::default(),
                    };
                    // Home's Speed dial (Listen again): its cards two to a column where they
                    // come as a carousel, and History at its heading (`speed_dial_shelf`).
                    let dial = home && s.speed_dial;
                    out.push(json!({
                        "key": format!("{i}-{}", s.title), "title": title, "strapline": strap, "strapThumb": thumb, "cards": list, "look": s.look, "more": s.more, "songs": songs,
                        "speedDial": dial,
                        "history": dial.then(|| crate::tr!("nav-history")),
                        "menu": menu,
                    }));
                }
                ShelfKind::Songs { tracks, rows: n } => {
                    out.push(json!({
                        "key": format!("{i}-{}", s.title),
                        "title": title,
                        "strapline": s.strapline,
                        "tracks": rows(tracks.iter().filter(|t| shows(t))),
                        "rows": n,
                        "morePicks": picks == Some(i),
                        "more": s.more,
                        "menu": menu,
                    }));
                }
            }
        }
        out
    }

    /// The page's sort, its pill's label and what it offers (nothing while the list is
    /// still coming in: it keeps its own order then).
    fn sort_of(&self, page: &Page, receiving: bool) -> (Sort, String, Vec<(Sort, &'static str)>) {
        let sort = self.find.sort(page);
        let options = if receiving { Vec::new() } else { sort_options(page) };
        let label = match options.iter().find(|(s, _)| *s == sort) {
            Some((s, name)) if *s != Sort::Default => crate::tr!("ui-sort-by", name = *name),
            _ => crate::tr!("ui-sort").to_owned(),
        };
        (sort, label, options)
    }

    /// Songs a Library tab lists that aren't a playlist (History, Uploads), as a list's
    /// songs show: found and sorted the same way.
    fn songs_view(&mut self, page: &Page, tracks: &[Track], hide: bool) -> Value {
        self.find.hide_explicit = hide;
        self.find.hold(page, false);
        let find_total = self.find.shown(page, tracks);
        let query = self.find.query(page).to_owned();
        let shown = self.find.rows(page, tracks);
        let sorted = self.find.sorted(page, tracks);
        let (sort, sort_label, options) = self.sort_of(page, false);
        json!({
            "tracks": rows(tracks),
            "isAlbum": false,
            "complete": true,
            "receiving": false,
            "shown": shown,
            "sorted": sorted,
            "find": find_total.map(|total| json!({
                "query": query,
                "count": shown.as_ref().filter(|_| !query.trim().is_empty()).map(|s| crate::tr!("ui-find-count", found = s.len(), total = total)),
            })),
            "sort": json!({
                "label": sort_label,
                "options": options.iter().map(|(s, name)| json!({ "key": sort_key(*s), "label": name, "on": *s == sort })).collect::<Vec<_>>(),
            }),
        })
    }

    fn list_view(&mut self, page: &Page, id: &str, hide: bool) -> Value {
        self.find.hide_explicit = hide;
        let Some(o) = self.lists.get(id) else { return Value::Null };
        let c = &o.c;
        let receiving = self.lists.receiving(id);
        // While it's still coming in, it keeps its own order (and plays as it arrives).
        self.find.hold(page, receiving);
        let find_total = self.find.shown(page, &c.tracks);
        let query = self.find.query(page).to_owned();
        let shown = self.find.rows(page, &c.tracks);
        let sorted = self.find.sorted(page, &c.tracks);
        let (sort, sort_label, options) = self.sort_of(page, receiving);
        let total: u32 = c.tracks.iter().filter_map(|t| t.duration).sum();
        let stats = (total > 0).then(|| format!("{} • {}", c.item_count(c.tracks.len() as u64), crate::tr!("transfer-minutes", count = total / 60)));
        let kind = if c.is_album {
            crate::tr!("ui-album")
        } else if c.is_show() {
            crate::tr!("ui-podcast")
        } else {
            crate::tr!("transfer-playlist")
        };
        let album_artists: Vec<&str> = if c.is_album { c.artists.iter().filter_map(|a| a.id.as_deref()).collect() } else { Vec::new() };
        // Songs by the album's own artists don't repeat them (`pages::album_artists`).
        let by_album_artists = |t: &Track| !album_artists.is_empty() && t.artists.iter().filter_map(|a| a.id.as_deref()).all(|a| album_artists.contains(&a)) && t.artists.iter().any(|a| a.id.is_some());
        let tracks: Vec<Value> = c
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let mut v = row(t);
                if let Some(o) = v.as_object_mut() {
                    if c.is_album {
                        o.insert("number".into(), json!(t.track_nr.map_or(i + 1, usize::from)));
                    }
                    if by_album_artists(t) {
                        o.insert("albumArtists".into(), json!(true));
                    } else if c.is_album {
                        // Its artists credited without a profile are looked up from the song
                        // (the music video it stood for, if it was swapped): each by its place
                        // among the artists, unless another of them has its name.
                        let lookup: Vec<usize> = (0..t.artists.len()).filter(|&a| t.artists[a].id.is_none() && !t.artists[a].name.trim().is_empty() && !crate::model::has_namesake(&t.artists, a)).collect();
                        if !lookup.is_empty() {
                            o.insert("credit".into(), json!({ "video": c.artist_credit_video(i, &t.id), "at": lookup }));
                        }
                    }
                }
                v
            })
            .collect();
        let target = if c.is_album { json!({ "Album": c.id }) } else { json!({ "Playlist": c.id }) };
        let download = self.download_pill(id, &target, &c.title, &c.tracks, o.complete);
        let keep = self.keep_item(id, c.is_album);
        let own = self.logged_in && !c.is_album && !matches!(id, "LM" | "SE") && c.owned;
        let (description, credit) = description_json(c.description.as_deref());
        json!({
            // What it's kept as here, for a play of all of it (`whole_list`).
            "list": id,
            "id": c.id,
            "isAlbum": c.is_album,
            // Its Download, and More › Keep downloaded (`pages.rs`).
            "download": download,
            "keep": keep,
            // Your own playlist: it can be deleted (mixes and others' playlists can't).
            "own": own,
            // More › Export: a playlist's songs as a file, not an album's or a show's (`pages.rs`).
            "export": !c.is_album && !c.is_show(),
            // Its rows can be dragged into another order: not while found in or sorted.
            "movable": own && !self.find.searching(page) && !self.find.reordered(page),
            "kind": kind.to_uppercase(),
            "title": c.title,
            "byline": c.byline(),
            "artists": c.artists,
            "stats": stats,
            // Wikipedia's credit is a line of its own under it, with its links.
            "description": description,
            "credit": credit,
            "thumbs": c.thumbs,
            "mix": c.mix,
            "tracks": tracks,
            "complete": o.complete,
            "receiving": receiving,
            "target": if c.is_album { json!({ "Album": c.id }) } else { json!({ "Playlist": c.id }) },
            // Rows shown, in order (narrowed or sorted), as indices of `tracks`; null: all of them.
            "shown": shown,
            // All of it in the order it's sorted, for Play; null when it isn't.
            "sorted": sorted,
            "find": find_total.map(|total| json!({
                "query": query,
                "count": shown.as_ref().filter(|_| !query.trim().is_empty()).map(|s| crate::tr!("ui-find-count", found = s.len(), total = total)),
            })),
            "sort": json!({
                "label": sort_label,
                "options": options.iter().map(|(s, name)| json!({ "key": sort_key(*s), "label": name, "on": *s == sort })).collect::<Vec<_>>(),
            }),
            // Kept in sync with a Spotify playlist: said by its title, with its sync menu.
            "synced": crate::transfer_view::synced_tag(id, c.owned && !c.is_album, &self.backend),
        })
    }
}

/// Rows taken out, as YouTube Music is told of them (`undo::items`).
fn items(rows: &[Taken]) -> Vec<(String, String)> {
    rows.iter().map(|t| (t.track.id.clone(), t.set_id.clone().unwrap_or_default())).collect()
}

fn account_cache(backend: &Backend) -> PathBuf {
    backend.data_dir().join(ACCOUNT_CACHE)
}

/// Where the pinned playlists are kept.
fn backend_pinned(backend: &Backend) -> PathBuf {
    backend.data_dir().join("pinned.json")
}

/// Songs for the queue, after the one playing (`next`) or at its end; nothing playing,
/// they start (`actions::queue_tracks`).
fn queue_tracks(play: &Play, tracks: Vec<Track>, next: bool) {
    let hidden = play.hide_explicit();
    let tracks: Vec<Track> = tracks.into_iter().filter(|t| !(hidden && t.explicit)).collect();
    if tracks.is_empty() {
        return;
    }
    let start = play.with_room(|p, s| {
        let entries: Vec<Entry> = tracks.into_iter().enumerate().map(|(i, t)| s.host_entry(t, next && i == 0)).collect();
        let start = p.queue.add_many(entries, next);
        p.jam_reorder(s);
        start
    });
    toast(if next { crate::tr!("status-playing-next") } else { crate::tr!("status-added-queue") });
    play.with(|p| {
        if start {
            p.play_current();
        } else if next {
            p.prefetch_next();
        }
    });
}

/// Settings › Account › Channel: the channels as (page id or "", label), the one in use,
/// and whether a switch is under way.
pub(crate) struct ChannelChoice {
    pub options: Vec<(String, String)>,
    pub current: String,
    pub switching: bool,
}

/// A channel as the picker names it: a brand channel often has the account's name, so its
/// handle, or "No channel" as YouTube's switcher says, tells them apart.
fn channel_label(c: &crate::ytm::Channel) -> String {
    match (&c.handle, c.has_channel) {
        (Some(h), _) => format!("{} ({h})", c.name),
        (None, false) => crate::tr!("settings-no-channel", name = c.name.as_str()),
        (None, true) => c.name.clone(),
    }
}

/// A search tab's name for the app.
fn scope_key(scope: Scope) -> &'static str {
    match scope {
        Scope::Everywhere => "Everywhere",
        Scope::Library => "Library",
        Scope::Uploads => "Uploads",
    }
}

/// The search page (`pages::search`), stacked as on a narrow window: the top result, the
/// first songs, then the rest by kind. `all`: the Show all open.
fn search_view(s: &SearchResults, all: Option<SearchSection>, shows: &dyn Fn(&Track) -> bool, cards: &dyn Fn(&[Card]) -> Vec<Card>) -> Value {
    let tracks: Vec<&Track> = s.tracks.iter().filter(|t| shows(t)).collect();
    // Settings › Music videos › Hide videos in search.
    let hide_videos = crate::settings::flag("hide_search_videos", false);
    let videos: Vec<&Track> = s.videos.iter().filter(|t| !hide_videos && shows(t)).collect();
    let section = |sec: SearchSection| match sec {
        SearchSection::Songs => "Songs",
        SearchSection::Videos => "Videos",
        SearchSection::Artists => "Artists",
        SearchSection::Albums => "Albums",
        SearchSection::Playlists => "Playlists",
    };
    if let Some(sec) = all {
        // Every artist, album or playlist found, in a grid (`search_all_cards`).
        let found = match sec {
            SearchSection::Artists => Some((crate::tr!("nav-artists"), &s.all_artists)),
            SearchSection::Albums => Some((crate::tr!("nav-albums"), &s.all_albums)),
            SearchSection::Playlists => Some((crate::tr!("nav-playlists"), &s.all_playlists)),
            SearchSection::Songs | SearchSection::Videos => None,
        };
        if let Some((title, found)) = found {
            return json!({ "all": section(sec), "title": title, "cards": cards(found) });
        }
        let (list, more, loading) = match sec {
            SearchSection::Songs => (&tracks, s.tracks_more.is_some(), s.tracks_more_loading),
            SearchSection::Videos => (&videos, s.videos_more.is_some(), s.videos_more_loading),
            SearchSection::Artists | SearchSection::Albums | SearchSection::Playlists => (&tracks, false, false),
        };
        return json!({
            "all": section(sec),
            "title": if sec == SearchSection::Songs { crate::tr!("nav-songs") } else { crate::tr!("nav-videos") },
            "tracks": rows(list.iter().copied()),
            "more": more,
            "loadingMore": loading,
        });
    }
    let empty = tracks.is_empty() && videos.is_empty() && s.albums.is_empty() && s.artists.is_empty() && s.playlists.is_empty() && s.community.is_empty() && s.podcasts.is_empty() && s.episodes.is_empty() && s.tracks_more.is_none() && (hide_videos || s.videos_more.is_none());
    // The top result: YouTube Music's own when it answered with one, unless it's a song or
    // video that's hidden here; else (your library, your uploads) the first artist when the
    // query is their name, else the first song.
    let own_top = s.top.as_ref().filter(|c| match &c.target {
        Target::Song(t) => shows(t) && !(hide_videos && t.video),
        _ => true,
    });
    let top = match own_top.cloned().or_else(|| s.artists.first().filter(|a| a.title.to_lowercase() == s.query.trim().to_lowercase()).cloned()) {
        Some(a) => Some(a),
        None => tracks.first().map(|t| Card {
            title: t.title.clone(),
            subtitle: format!("{} • {}", crate::tr!("ui-song"), t.artist_line()),
            thumbs: t.thumbs.clone(),
            target: Target::Song((*t).clone()),
            round: false,
            links: t.artists.clone(),
            album: None,
        }),
    };
    json!({
        "empty": empty,
        "emptyTitle": match s.scope {
            Scope::Everywhere => crate::tr!("nav-no-results"),
            Scope::Library => crate::tr!("nav-no-library-results"),
            Scope::Uploads => crate::tr!("nav-no-upload-results"),
        },
        "top": top,
        // The spelling YouTube Music's answer went by, as it says so: "Did you mean" searches
        // for what it offers when tapped.
        "spelling": match &s.spelling {
            Some(crate::ytm::Spelling::ShowingFor(words)) => json!({ "text": crate::tr!("nav-showing-results-for", query = words.as_str()), "query": null }),
            Some(crate::ytm::Spelling::DidYouMean(words)) => json!({ "text": crate::tr!("nav-did-you-mean", query = words.as_str()), "query": words }),
            None => Value::Null,
        },
        "songs": rows(tracks.iter().take(4).copied()),
        "allSongs": rows(tracks.iter().copied()),
        "songsShowAll": tracks.len() <= 4 && s.tracks_more.is_some(),
        "artists": cards(&s.artists),
        "albums": cards(&s.albums),
        // The shelves YouTube Music's own answer ranked open every one found from Show all.
        "artistsAll": !s.artists.is_empty() && !s.all_artists.is_empty(),
        "albumsAll": !s.albums.is_empty() && !s.all_albums.is_empty(),
        "playlistsAll": !s.playlists.is_empty() && !s.all_playlists.is_empty(),
        "videos": rows(videos.iter().take(10).copied()),
        "videosShowAll": !hide_videos && (videos.len() > 10 || s.videos_more.is_some()),
        "moreSongs": rows(tracks.iter().skip(4).copied()),
        "moreSongsShowAll": s.tracks_more.is_some(),
        "playlists": cards(&s.playlists),
        "community": cards(&s.community),
        "podcasts": cards(&s.podcasts),
        "episodes": rows(s.episodes.iter().take(6)),
    })
}

/// The artist page (`pages::artist`).
fn artist_view(a: &ArtistPage, subscribing: bool, shows: &dyn Fn(&Track) -> bool, cards: &dyn Fn(&[Card]) -> Vec<Card>) -> Value {
    let top: Vec<&Track> = a.top.iter().filter(|t| shows(t)).collect();
    // Videos stand in for Top songs on a channel with none shown (a user channel, a cover artist).
    let videos = if top.is_empty() { cards(&a.videos) } else { Vec::new() };
    let header: Vec<Track> = if !top.is_empty() {
        top.iter().map(|t| (*t).clone()).collect()
    } else {
        videos.iter().filter_map(|c| if let Target::Song(t) = &c.target { Some(t.clone()) } else { None }).collect()
    };
    // An artist of your uploads: all your songs by them.
    let uploaded = crate::ytm::uploaded(&a.id);
    let library = cards(&a.library);
    let library_songs: Vec<&Track> = library.iter().filter_map(|c| if let Target::Song(t) = &c.target { Some(t) } else { None }).collect();
    let banner = a.banner.iter().max_by_key(|t| t.width);
    let subscribers = a.subscribers.map(|s| crate::tr!("status-subscribers", count = s, shown = crate::i18n::count(s)));
    // Its subscribers and monthly audience, as the language shortens them: "7,2 M de
    // suscriptores • 68,5 M de oyentes mensuales" (`pages::artist`).
    let numbers: Vec<String> = [subscribers.clone(), a.monthly_audience.map(|m| crate::tr!("status-monthly-audience", count = m, shown = crate::i18n::count(m)))].into_iter().flatten().collect();
    let (description, credit) = description_json(a.description.as_deref());
    json!({
        "id": a.id,
        "name": a.name,
        "banner": banner,
        "subscribers": subscribers,
        "numbers": (!numbers.is_empty()).then(|| numbers.join(" • ")),
        "subscribed": a.subscribed,
        "subscribing": subscribing,
        "channel": a.channel_id,
        "mix": a.mix,
        "header": rows(header.iter()),
        "topTitle": if uploaded { crate::tr!("nav-songs") } else { crate::tr!("nav-top-songs") },
        "top": rows(top.iter().take(if uploaded { top.len() } else { 5 }).copied()),
        "topAll": rows(top.iter().copied()),
        "topPlaylist": a.top_playlist,
        "releases": a.releases.iter().map(|r| json!({
            "title": if r.title.is_empty() { crate::tr!("nav-albums-singles") } else { r.title.as_str() },
            "cards": cards(&r.cards),
            "load": match r.load {
                ArtistReleaseLoad::Ready(_) => "ready",
                ArtistReleaseLoad::Loading(_) => "loading",
                ArtistReleaseLoad::Failed(_) => "failed",
                ArtistReleaseLoad::Exhausted => "exhausted",
            },
        })).collect::<Vec<_>>(),
        "videos": videos,
        "library": library,
        "librarySongs": rows(library_songs.iter().copied()),
        "playlists": cards(&a.playlists),
        "similar": cards(&a.similar),
        // Wikipedia's credit is a line of its own under it, with its links.
        "description": description,
        "credit": credit,
    })
}

/// Already in the playlist's text (`dialogs::duplicates_body`): the songs known there, up to
/// three by name.
fn duplicates_body(playlist: &str, duplicates: &[String]) -> String {
    if duplicates.is_empty() {
        return crate::tr!("dialog-add-duplicates-some", title = playlist).to_string();
    }
    let shown = duplicates.len().min(3);
    let songs = duplicates[..shown].join(", ");
    crate::tr!("dialog-add-duplicates-body", title = playlist, songs = songs.as_str(), count = duplicates.len(), more = duplicates.len() - shown).to_string()
}
