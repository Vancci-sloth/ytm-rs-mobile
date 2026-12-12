//! The Spotify transfer for the app to draw (`ui::transfer`): its page (pick what to copy,
//! the transfer running, the review of doubtful songs, done or stopped), the Settings rows
//! that open it, and the banner on the search page while a match is chosen there. The
//! transfer itself is the desktop's (`crate::transfer`); what's set up on the start screen
//! is kept here, as the desktop keeps it in `ui::transfer::Setup`. A narrow window's
//! layout: one column, no review queue beside the card.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::backend::Backend;
use crate::model::{Thumb, Track as YtTrack};
use crate::nav::Page;
use crate::tr;
use crate::transfer::spotify::{Entry, Source, Track};
use crate::transfer::{Account, Decision, Dest, Job, Phase, Search, Transfer, is_likes};

static XFER: OnceLock<Arc<Transfer>> = OnceLock::new();
static SETUP: Mutex<Setup> = Mutex::new(Setup::new());

/// What's being set up on the start screen, kept while browsing elsewhere.
struct Setup {
    /// The chosen library entry, by source.
    picked: Option<Source>,
    link: String,
    /// Playlist name; follows the picked source until edited.
    name: String,
    name_for: Option<Source>,
    /// For Liked Songs (or a playlist called Likes): add to Liked Music instead of a playlist.
    to_liked: bool,
    /// Running list filter.
    tab: Tab,
    /// Rows of the running list shown so far (more as it's scrolled).
    shown: usize,
    /// The candidate chosen for the doubt on screen: (doubt, candidate).
    pick: Option<(usize, usize)>,
    /// Phase changes already announced (toast, library refresh).
    seen: Option<Phase>,
    /// The song shown in the review (its place in the review), when one was picked.
    focus: Option<usize>,
    /// The song being matched on the search page (its place in the review); cleared on
    /// leaving search.
    picking: Option<usize>,
    /// The query a Search button here opened, searched signed out (`ui::transfer::Setup`).
    signed_out_query: Option<String>,
    /// The review is open; until then the song list stays up.
    reviewing: bool,
    /// When the transfer finished; the card above the player leaves a few seconds later.
    done_at: Option<Instant>,
    /// The "Done" card has left.
    card_gone: bool,
}

impl Setup {
    const fn new() -> Self {
        Self {
            picked: None,
            link: String::new(),
            name: String::new(),
            name_for: None,
            to_liked: false,
            tab: Tab::All,
            shown: ROWS,
            pick: None,
            seen: None,
            focus: None,
            picking: None,
            signed_out_query: None,
            reviewing: false,
            done_at: None,
            card_gone: false,
        }
    }
}

/// Rows of the running list read at a time.
const ROWS: usize = 80;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    All,
    Matched,
    Look,
    Missing,
}

impl Tab {
    fn id(self) -> &'static str {
        match self {
            Tab::All => "all",
            Tab::Matched => "matched",
            Tab::Look => "look",
            Tab::Missing => "missing",
        }
    }
}

/// Make the transfer, once the core starts: its progress wakes the pages.
pub(crate) fn init(data_dir: &std::path::Path) {
    let _ = XFER.set(Transfer::new(data_dir, Arc::new(crate::content::changed)));
}

fn xfer() -> &'static Arc<Transfer> {
    XFER.get().expect("transfer_view::init runs at start")
}

fn setup() -> std::sync::MutexGuard<'static, Setup> {
    SETUP.lock().unwrap_or_else(|e| e.into_inner())
}

fn fmt_n(n: usize) -> String {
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

fn numbered(label: &str, count: usize) -> String {
    tr!("transfer-numbered-label", label = label, count = fmt_n(count))
}

fn progress_of(count: usize, state: &str) -> String {
    tr!("transfer-progress-of", count = fmt_n(count), state = state)
}

fn fmt_secs(s: u64) -> String {
    match s {
        0..60 => tr!("transfer-seconds", count = s),
        _ if s.is_multiple_of(60) || s >= 600 => tr!("transfer-minutes", count = (s + 30) / 60),
        _ => tr!("transfer-minutes-seconds", minutes = s / 60, seconds = s % 60),
    }
}

fn thumbs(art: &Option<String>) -> Vec<Thumb> {
    art.iter().map(|u| Thumb { url: u.clone(), width: 64, height: 64 }).collect()
}

fn source_key(s: &Source) -> String {
    match s {
        Source::Liked => "liked".into(),
        Source::Playlist(id) => format!("playlist:{id}"),
    }
}

/// Liked Songs, or a playlist called that: offered as Liked Music.
fn likes_like(e: &Entry) -> bool {
    e.source == Source::Liked || is_likes(&e.name)
}

fn breadcrumb() -> String {
    [tr!("settings-title"), tr!("settings-connections"), tr!("transfer-title")].join(" › ")
}

/// Steps' headings, in capitals.
fn small_caps(step: u8, text: &str) -> String {
    format!("{step} · {}", text.to_uppercase())
}

// --------------------------------------------------------------------- the page

/// The page, as JSON: `{kind: "setup" | "running" | "review" | "done" | "failed", …}`.
pub(crate) fn view(backend: &Backend, logged_in: bool) -> Value {
    let xfer = xfer();
    xfer.ensure_account(backend);
    let phase = xfer.job.lock().unwrap().as_ref().map(|j| j.phase.clone());
    let reviewing = setup().reviewing;
    let mut v = match phase {
        None => setup_view(backend, logged_in),
        Some(Phase::Review) if reviewing => review_view(),
        Some(Phase::Done) => done_view(),
        Some(Phase::Failed(e)) => failed_view(&e),
        Some(_) => running_view(backend),
    };
    v["breadcrumb"] = json!(breadcrumb());
    v
}

fn entry_json(e: &Entry, selected: bool) -> Value {
    let meta = match (&e.source, e.count) {
        (Source::Liked, Some(n)) => numbered(tr!("nav-songs"), n),
        (Source::Liked, None) => tr!("nav-liked-songs").to_owned(),
        (_, Some(n)) if !e.owner.is_empty() => format!("{} · {} · {}", tr!("transfer-playlist"), e.owner, numbered(tr!("nav-songs"), n)),
        (_, Some(n)) => format!("{} · {}", tr!("transfer-playlist"), numbered(tr!("nav-songs"), n)),
        _ if !e.owner.is_empty() => format!("{} · {}", tr!("transfer-playlist"), e.owner),
        _ => tr!("transfer-playlist").to_owned(),
    };
    json!({
        "key": source_key(&e.source), "name": e.name, "meta": meta, "thumbs": thumbs(&e.art),
        "liked": e.source == Source::Liked, "selected": selected,
    })
}

/// The Spotify account's row (`spotify_account_row`): `compact` on the transfer page,
/// in full in Settings. Its title, what it says, and its pill (none while signing in).
fn account_row(account: &Account, compact: bool) -> (String, String, Option<(String, bool, &'static str)>, bool) {
    let busy = xfer().signing_in.load(Ordering::Relaxed);
    let (title, desc) = match account {
        Account::SignedIn { name, .. } if compact => (
            if name.is_empty() { tr!("status-signed-in").to_owned() } else { name.clone() },
            tr!("transfer-signed-in-plan").to_owned(),
        ),
        Account::SignedIn { name, .. } => {
            let who = if name.is_empty() { tr!("status-signed-in").to_owned() } else { tr!("transfer-signed-in-as", name = name.as_str()) };
            (tr!("transfer-spotify-account").to_owned(), format!("{who}. {}", tr!("transfer-credential-storage-system")))
        }
        Account::Unknown | Account::Loading => (tr!("transfer-spotify-account").to_owned(), tr!("transfer-checking-sign-in").to_owned()),
        Account::SignedOut if compact => (tr!("settings-not-signed-in").to_owned(), tr!("transfer-private-sign-in").to_owned()),
        Account::SignedOut => (tr!("transfer-spotify-account").to_owned(), format!("{}. {}", tr!("settings-not-signed-in"), tr!("transfer-private-sign-in"))),
        Account::Failed(e) => (tr!("transfer-spotify-account").to_owned(), e.clone()),
    };
    let signed_in = matches!(account, Account::SignedIn { .. } | Account::Unknown | Account::Loading);
    let pill = if busy {
        None
    } else if signed_in {
        Some((if compact { tr!("settings-change") } else { tr!("settings-sign-out") }.to_owned(), false, if compact { "change" } else { "signOut" }))
    } else {
        Some((tr!("transfer-sign-in-spotify").to_owned(), true, "signIn"))
    };
    (title, desc, pill, busy)
}

fn account_json(account: &Account, compact: bool) -> Value {
    let (title, desc, pill, busy) = account_row(account, compact);
    json!({
        "title": title, "desc": desc,
        "pill": pill.map(|(label, primary, act)| json!({ "label": label, "primary": primary, "act": act })),
        "busy": busy.then(|| tr!("settings-sign-in-finish")),
    })
}

fn setup_view(backend: &Backend, logged_in: bool) -> Value {
    let xfer = xfer();
    let mut v = json!({ "kind": "setup", "title": tr!("transfer-title"), "intro": tr!("transfer-intro") });
    if !logged_in {
        v["youtube"] = json!({ "title": tr!("transfer-youtube-sign-in"), "desc": tr!("transfer-youtube-account"), "button": tr!("transfer-go-settings") });
        return v;
    }
    // An earlier transfer that stopped part way.
    if let Some(r) = xfer.resumable.lock().unwrap().clone() {
        v["resume"] = json!({
            "title": tr!("transfer-pick-up", name = r.name.as_str()),
            "desc": tr!("transfer-resume-progress", done = fmt_n(r.searched), total = fmt_n(r.total)),
            "discard": tr!("transfer-discard"), "resume": tr!("transfer-resume"),
        });
    }
    let account = xfer.account.lock().unwrap().clone();
    let library: &[Entry] = match &account {
        Account::SignedIn { library, .. } => library,
        _ => &[],
    };
    let mut s = setup();
    // The pasted link, once looked up, is a choice like the library's.
    let link_entry = {
        if !s.link.trim().is_empty() {
            xfer.look_up(backend, &s.link);
        }
        let link = s.link.trim().to_owned();
        xfer.lookup.lock().unwrap().clone().filter(|(l, _)| *l == link)
    };
    let pasted = link_entry.as_ref().and_then(|(_, r)| r.as_ref()?.as_ref().ok().cloned());
    let chosen: Option<Entry> = match &s.picked {
        Some(p) => library.iter().chain(pasted.iter()).find(|e| &e.source == p).cloned(),
        None => None,
    };
    let chosen = chosen.or_else(|| pasted.clone());
    let is_chosen = |e: &Entry| chosen.as_ref().is_some_and(|c| c.source == e.source);

    let (state, text) = match &account {
        Account::SignedIn { .. } if library.is_empty() => ("empty", tr!("transfer-empty-library")),
        Account::SignedIn { .. } => ("list", ""),
        Account::Unknown | Account::Loading => ("loading", tr!("transfer-loading-library")),
        Account::SignedOut | Account::Failed(_) => ("signedOut", tr!("transfer-spotify-sign-in-desc")),
    };
    v["what"] = json!({
        "heading": small_caps(1, tr!("transfer-step-what")),
        "state": state, "text": text,
        "entries": library.iter().map(|e| entry_json(e, is_chosen(e))).collect::<Vec<_>>(),
        "paste": tr!("transfer-paste-link"), "link": s.link, "hint": "https://open.spotify.com/playlist/…",
        "lookup": match &link_entry {
            Some((_, None)) => json!({ "state": "loading", "text": tr!("transfer-looking-up") }),
            Some((_, Some(Err(e)))) => json!({ "state": "error", "text": e }),
            Some((_, Some(Ok(e)))) => json!({ "state": "found", "entry": entry_json(e, is_chosen(e)) }),
            None => Value::Null,
        },
    });
    v["account"] = json!({ "heading": small_caps(2, tr!("transfer-spotify-account")), "row": account_json(&account, true) });

    // Where to (`destination`): the name follows the picked playlist until it's typed over.
    let src = chosen.as_ref().map(|c| c.source.clone());
    if s.name_for != src {
        if let Some(c) = &chosen {
            s.name = tr!("transfer-from-spotify", name = c.name.as_str());
            s.to_liked = likes_like(c);
        }
        s.name_for = src;
    }
    let liked_offer = chosen.as_ref().is_some_and(likes_like);
    v["dest"] = json!({
        "heading": small_caps(3, if liked_offer { tr!("transfer-step-where") } else { tr!("transfer-step-new-playlist") }),
        "options": if liked_offer {
            json!([
                { "toLiked": true, "title": tr!("transfer-dest-liked"), "desc": tr!("transfer-dest-liked-desc"), "on": s.to_liked },
                { "toLiked": false, "title": tr!("transfer-dest-new"), "desc": tr!("transfer-private-playlist"), "on": !s.to_liked },
            ])
        } else {
            json!([])
        },
        "name": (!liked_offer || !s.to_liked).then(|| json!({
            "label": tr!("dialog-name"), "value": s.name, "hint": tr!("transfer-name-hint"), "note": tr!("dialog-private-desc"),
            // What the name follows: the box starts again when it changes.
            "for": s.name_for.as_ref().map(source_key),
        })),
    });
    // Liked Songs are only readable signed in.
    let needs_sign_in = chosen.as_ref().is_some_and(|c| c.source == Source::Liked) && !matches!(account, Account::SignedIn { .. });
    let estimate = match chosen.as_ref().and_then(|c| c.count) {
        _ if needs_sign_in => tr!("transfer-sign-in-liked").to_owned(),
        Some(n) => tr!("transfer-estimate", time = fmt_secs((n as u64 / 20).max(5)), count = fmt_n(n)),
        None if chosen.is_some() => tr!("transfer-listen-while-running").to_owned(),
        None => tr!("transfer-pick-playlist").to_owned(),
    };
    v["start"] = json!({ "label": tr!("transfer-start"), "ready": chosen.is_some() && !needs_sign_in, "estimate": estimate });
    v
}

/// The entry chosen on the start screen, as `setup_view` finds it.
fn chosen(s: &Setup) -> Option<Entry> {
    let xfer = xfer();
    let library = match &*xfer.account.lock().unwrap() {
        Account::SignedIn { library, .. } => library.clone(),
        _ => Vec::new(),
    };
    let link = s.link.trim().to_owned();
    let pasted = xfer.lookup.lock().unwrap().clone().filter(|(l, _)| *l == link).and_then(|(_, r)| r?.ok());
    let picked = s.picked.as_ref().and_then(|p| library.iter().chain(pasted.iter()).find(|e| &e.source == p).cloned());
    picked.or(pasted)
}

fn duplicates(job: &Job) -> usize {
    let mut seen = std::collections::HashSet::new();
    job.results.iter().filter_map(Search::track).filter(|t| !seen.insert(t.id.as_str())).count()
}

fn stat(value: usize, label: &str, ring: bool) -> Value {
    json!({ "value": fmt_n(value), "label": label, "ring": ring })
}

/// What a YouTube Music song shows beside its title: its artists and album.
fn track_meta(t: &YtTrack) -> String {
    match &t.album {
        Some(a) => format!("{} • {}", t.artist_line(), a.name),
        None => t.artist_line(),
    }
}

fn running_view(backend: &Backend) -> Value {
    let xfer = xfer();
    let guard = xfer.job.lock().unwrap();
    let Some(job) = guard.as_ref() else { return json!({ "kind": "setup" }) };
    let mut s = setup();
    let title = match job.phase {
        Phase::Reading if job.name.is_empty() => tr!("transfer-reading-spotify").to_owned(),
        Phase::Reading => tr!("transfer-reading-name", name = job.name.as_str()),
        Phase::Saving => match &job.dest {
            Dest::Liked => tr!("transfer-adding-liked").to_owned(),
            Dest::Playlist(_) => tr!("transfer-creating-playlist").to_owned(),
        },
        _ => tr!("transfer-copying-name", name = job.name.as_str()),
    };
    // Searching is done and some songs need a look: they wait until the user starts on them.
    let to_check = (job.phase == Phase::Review).then(|| job.doubts.iter().filter(|d| d.decision.is_none()).count());
    let total = job.tracks.len();
    let searched = job.searched();
    let (big, of, frac, eta) = match job.phase {
        Phase::Reading => (fmt_n(job.read.0), progress_of(job.read.1, tr!("transfer-read-from-spotify")), job.read.0 as f32 / job.read.1.max(1) as f32, None),
        Phase::Saving if job.waiting => ("…".to_owned(), tr!("transfer-waiting-for-likes").to_owned(), 0.0, None),
        Phase::Saving if let Some((done, of)) = job.redo => (
            fmt_n(done),
            progress_of(of, tr!("transfer-readding-reason")),
            done as f32 / of.max(1) as f32,
            Some(tr!("transfer-checking-liked").to_owned()),
        ),
        Phase::Saving => (
            fmt_n(job.saving.0),
            match job.dest {
                Dest::Liked => progress_of(job.saving.1, tr!("transfer-liked")),
                Dest::Playlist(_) => progress_of(job.saving.1, tr!("transfer-added")),
            },
            job.saving.0 as f32 / job.saving.1.max(1) as f32,
            None,
        ),
        Phase::Checking => (fmt_n(searched), progress_of(total, tr!("transfer-progress-searching")), 1.0, Some(tr!("transfer-reviewing-doubtful").to_owned())),
        Phase::Review => (fmt_n(searched), progress_of(total, tr!("transfer-progress-searching")), 1.0, None),
        _ => (
            fmt_n(searched),
            progress_of(total, tr!("transfer-progress-searching")),
            searched as f32 / total.max(1) as f32,
            job.eta().map(|s| tr!("transfer-remaining", time = fmt_secs(s))),
        ),
    };
    let eta = if job.paused {
        Some(tr!("transfer-paused").to_owned())
    } else if backend.api().limited() && job.phase.running() {
        // YouTube Music refused requests: everything waits a little, then carries on.
        Some(tr!("transfer-rate-limited").to_owned())
    } else {
        eta
    };
    let steps = [
        (Phase::Reading, match job.read_secs {
            Some(s) => format!("{} · {}", tr!("transfer-read-from-spotify"), tr!("transfer-seconds", count = format!("{s:.1}"))),
            None => tr!("transfer-read-from-spotify").to_owned(),
        }),
        (Phase::Searching, tr!("transfer-search-youtube").to_owned()),
        (Phase::Checking, tr!("transfer-check-doubtful").to_owned()),
        (Phase::Saving, match &job.dest {
            Dest::Liked => tr!("transfer-dest-liked").to_owned(),
            Dest::Playlist(_) => tr!("transfer-create-playlist").to_owned(),
        }),
    ];
    let order = |p: &Phase| match p {
        Phase::Reading => 0,
        Phase::Searching => 1,
        Phase::Checking | Phase::Review => 2,
        _ => 3,
    };
    let at = order(&job.phase);
    let steps: Vec<Value> = steps
        .iter()
        .map(|(p, label)| {
            let k = order(p);
            json!({ "label": label, "state": if k < at { "done" } else if k == at { "now" } else { "later" } })
        })
        .collect();
    let found = job.count(|r| matches!(r, Search::Found(_)));
    let unsure = job.count(|r| matches!(r, Search::Unsure(_)));
    let missing = job.count(|r| *r == Search::Missing);
    let stats = [
        stat(found, tr!("transfer-matched"), false),
        stat(unsure, tr!("transfer-needs-review"), unsure > 0),
        stat(missing, tr!("transfer-not-found-yet"), false),
        stat(duplicates(job), tr!("transfer-duplicates"), false),
    ];
    let tab = s.tab;
    let tabs = [
        (Tab::All, tr!("transfer-all").to_owned()),
        (Tab::Matched, numbered(tr!("transfer-matched"), found)),
        (Tab::Look, numbered(tr!("transfer-needs-review"), unsure)),
        (Tab::Missing, numbered(tr!("transfer-not-found"), missing)),
    ]
    .map(|(t, label)| json!({ "id": t.id(), "label": label, "on": t == tab }));
    let rows: Vec<usize> = (0..total)
        .filter(|&i| match tab {
            Tab::All => true,
            Tab::Matched => matches!(job.results[i], Search::Found(_)),
            Tab::Look => matches!(job.results[i], Search::Unsure(_)),
            Tab::Missing => job.results[i] == Search::Missing,
        })
        .collect();
    s.shown = s.shown.max(ROWS);
    let list: Vec<Value> = rows.iter().take(s.shown).map(|&i| song_row(i, &job.tracks[i], &job.results[i])).collect();
    json!({
        "kind": "running", "title": title,
        "sub": if to_check.is_some() { tr!("transfer-review-ready") } else { tr!("transfer-progress-background-android") },
        "cancel": tr!("ui-cancel"),
        "pause": to_check.is_none().then(|| if job.paused { tr!("transfer-resume") } else { tr!("ui-pause") }),
        "check": to_check.map(|n| tr!("transfer-check-count", count = fmt_n(n))),
        "big": big, "of": of, "frac": frac.clamp(0.0, 1.0), "eta": eta,
        "steps": steps, "stats": stats,
        "tabs": (total > 0).then_some(tabs),
        "header": ["SPOTIFY", "YOUTUBE MUSIC", &tr!("settings-status").to_uppercase()],
        "rows": list, "more": rows.len() > s.shown, "empty": tr!("nav-empty"),
    })
}

fn song_row(i: usize, sp: &Track, result: &Search) -> Value {
    let artist = if sp.local { format!("{} · {}", sp.artist_line(), tr!("transfer-local-file")) } else { sp.artist_line() };
    let (label, tone) = match result {
        Search::Pending => (tr!("transfer-searching"), "pending"),
        Search::Found(_) => (tr!("transfer-matched"), "found"),
        Search::Unsure(_) => (tr!("transfer-needs-review"), "unsure"),
        Search::Missing => (tr!("transfer-not-found"), "missing"),
        Search::Skipped => (tr!("transfer-skipped"), "missing"),
    };
    json!({
        "i": i, "n": fmt_n(i + 1), "name": sp.name, "artist": artist, "thumbs": thumbs(&sp.art),
        "status": label, "tone": tone,
        "match": result.track().map(|t| json!({ "title": t.title, "meta": track_meta(t), "thumbs": t.thumbs })),
        "noResult": match result {
            Search::Pending => None,
            r if r.track().is_none() => Some(tr!("transfer-no-result")),
            _ => None,
        },
    })
}

fn candidate_json(t: &YtTrack, video: bool, current: bool, selected: bool) -> Value {
    let mut meta = t.artist_line();
    if let Some(a) = &t.album {
        meta = format!("{meta} • {}", a.name);
    } else if let Some(p) = t.plays {
        meta = format!("{meta} • {}", tr!("transfer-views", count = crate::backend::compact(p)));
    }
    json!({
        "title": t.title, "meta": meta, "thumbs": t.thumbs,
        "duration": t.duration.map(|d| format!("{}:{:02}", d / 60, d % 60)),
        "tag": if video { tr!("ui-video") } else { tr!("ui-song") }.to_uppercase(), "video": video,
        "current": current.then(|| tr!("transfer-current-pick").to_uppercase()),
        "selected": selected,
    })
}

/// The doubt on screen: one picked, else the first not decided yet.
fn review_at(s: &Setup, job: &Job) -> Option<usize> {
    s.focus.filter(|&k| k < job.doubts.len()).or_else(|| job.current_doubt())
}

/// The choice for the doubt on screen.
struct Choice {
    at: usize,
    /// Its current match, among the candidates.
    current: Option<usize>,
    /// The current match when it isn't among them.
    current_label: Option<YtTrack>,
    /// The candidate picked.
    picked: Option<usize>,
}

fn review_state(s: &Setup, job: &Job) -> Option<Choice> {
    let at = review_at(s, job)?;
    let d = &job.doubts[at];
    let current = job.results[d.index].track().and_then(|t| d.candidates.iter().position(|c| c.id == t.id));
    let current_label = job.results[d.index].track().filter(|_| current.is_none()).cloned();
    let decided_pick = match d.decision {
        Some(Decision::Pick(k)) => Some(k),
        _ => None,
    };
    let picked = s.pick.filter(|(k, _)| *k == at).map(|(_, c)| c).or(decided_pick).or(current);
    Some(Choice { at, current, current_label, picked })
}

fn review_view() -> Value {
    let xfer = xfer();
    let guard = xfer.job.lock().unwrap();
    let s = setup();
    let Some(job) = guard.as_ref() else { return json!({ "kind": "setup" }) };
    let Some(Choice { at, current, current_label, picked }) = review_state(&s, job) else { return json!({ "kind": "setup" }) };
    let total = job.doubts.len();
    let left = job.doubts.iter().filter(|d| d.decision.is_none()).count();
    let d = &job.doubts[at];
    let sp = &job.tracks[d.index];
    let state = d
        .decision
        .map(|decision| match decision {
            Decision::Skip => tr!("transfer-skipped"),
            Decision::Keep => tr!("transfer-review-kept"),
            Decision::Pick(_) => tr!("transfer-review-picked"),
        })
        .map_or_else(String::new, |label| format!(" · {label}"));
    let has_current = current.is_some() || current_label.is_some();
    let main = match picked {
        Some(k) if Some(k) != current => tr!("transfer-use-selected"),
        _ if has_current => tr!("transfer-keep-current"),
        _ => tr!("transfer-leave-out"),
    };
    json!({
        "kind": "review",
        "title": match left {
            0 => tr!("transfer-reviewed").to_owned(),
            n => tr!("transfer-check-count", count = fmt_n(n)),
        },
        "intro": tr!("transfer-review-intro"),
        "keepRest": tr!("transfer-keep-rest"), "allSongs": tr!("transfer-all-songs"),
        "frac": (total - left) as f32 / total.max(1) as f32,
        "head": format!("{}{state}", tr!("transfer-on-spotify-index", current = fmt_n(at + 1), total = fmt_n(total))).to_uppercase(),
        "name": sp.name, "artist": sp.artist_line(), "thumbs": thumbs(&sp.art),
        "local": sp.local.then(|| tr!("transfer-local-file").to_uppercase()),
        "pickHeading": tr!("transfer-pick-youtube-match").to_uppercase(),
        "search": tr!("transfer-search-youtube"),
        // The first search's pick isn't among the new results: shown too.
        "currentLabel": current_label.as_ref().map(|t| candidate_json(t, false, true, false)),
        "loading": d.loading.then(|| tr!("transfer-searching-versions")),
        "none": (!d.loading && d.candidates.is_empty() && current_label.is_none()).then(|| tr!("transfer-no-match")),
        "candidates": d.candidates.iter().enumerate().map(|(k, c)| candidate_json(c, d.videos[k], current == Some(k), picked == Some(k))).collect::<Vec<_>>(),
        "skip": tr!("transfer-skip-song"),
        "previous": (at > 0).then(|| tr!("player-previous-song")),
        "main": main,
    })
}

fn done_view() -> Value {
    let xfer = xfer();
    let guard = xfer.job.lock().unwrap();
    let Some(job) = guard.as_ref() else { return json!({ "kind": "setup" }) };
    let Some(sum) = &job.summary else { return json!({ "kind": "setup" }) };
    let cover: Vec<Thumb> = job.results.iter().find_map(|r| r.track().map(|t| t.thumbs.clone())).unwrap_or_default();
    let liked = job.dest == Dest::Liked;
    let title = match &job.dest {
        Dest::Liked => tr!("nav-liked-songs").to_owned(),
        Dest::Playlist(t) => t.clone(),
    };
    let time = tr!("transfer-finished-time", time = fmt_secs(sum.elapsed.as_secs()));
    let line = match &job.dest {
        Dest::Liked if sum.already > 0 => format!("{} · {} · {time}", numbered(tr!("transfer-liked"), sum.added), numbered(tr!("transfer-already-liked"), sum.already)),
        Dest::Liked => format!("{} · {time}", numbered(tr!("transfer-liked"), sum.added)),
        Dest::Playlist(_) => format!("{} · {} · {time}", numbered(tr!("transfer-private-playlists"), sum.playlists.len()), numbered(tr!("nav-songs"), sum.added)),
    };
    let skipped = job.count(|r| *r == Search::Skipped);
    let missing = job.count(|r| *r == Search::Missing);
    let mut stats = vec![stat(sum.added, if liked { tr!("transfer-liked") } else { tr!("transfer-added") }, false)];
    if liked {
        stats.push(stat(sum.already, tr!("transfer-already-liked"), false));
    }
    stats.extend([stat(sum.duplicates, tr!("transfer-duplicates"), false), stat(skipped, tr!("transfer-skipped-review"), false), stat(missing, tr!("transfer-not-on-youtube"), false)]);
    let missed: Vec<Value> = job
        .tracks
        .iter()
        .zip(&job.results)
        .enumerate()
        .filter_map(|(i, (t, r))| {
            let why = match r {
                Search::Missing => tr!("transfer-not-on-youtube"),
                Search::Skipped => tr!("transfer-skipped-review"),
                _ => return None,
            };
            Some(json!({ "i": i, "name": t.name, "artist": t.artist_line(), "thumbs": thumbs(&t.art), "why": why }))
        })
        .collect();
    json!({
        "kind": "done", "complete": tr!("transfer-complete").to_uppercase(), "title": title, "line": line,
        "liked": liked, "cover": cover,
        "another": tr!("transfer-another"),
        "open": if liked { tr!("transfer-open-liked") } else { tr!("transfer-open-playlist") },
        "stats": stats,
        "missedHeading": numbered(tr!("transfer-not-added"), missed.len()).to_uppercase(),
        "copy": tr!("transfer-copy-list"), "search": tr!("settings-search"),
        "missed": missed,
    })
}

fn failed_view(e: &str) -> Value {
    let xfer = xfer();
    let source = xfer.job.lock().unwrap().as_ref().map(|j| j.source.clone());
    // Only this transfer's own progress (one that failed before saving any has none).
    let resumable = xfer.resumable.lock().unwrap().as_ref().is_some_and(|r| Some(&r.source) == source.as_ref());
    json!({
        "kind": "failed", "title": tr!("transfer-stopped"), "error": tr!("transfer-error"), "text": e,
        "startOver": tr!("transfer-start-over"), "retry": resumable.then(|| tr!("ui-try-again")),
    })
}

// ------------------------------------------------------------------ what's tapped

/// What's left for the core's caller after an act on the page.
#[derive(Default)]
pub(crate) struct Out {
    pub go: Option<Page>,
    /// Settings at this category.
    pub settings: Option<&'static str>,
    pub play: Option<YtTrack>,
    pub copy: Option<String>,
    pub toast: Option<String>,
}

/// Something tapped or typed on the page, as JSON `{"type": …}`.
pub(crate) fn act(json: &str, backend: &Backend) -> anyhow::Result<Out> {
    let v: Value = serde_json::from_str(json)?;
    let kind = v.get("type").and_then(Value::as_str).ok_or_else(|| anyhow::anyhow!("`type` missing"))?;
    let xfer = xfer();
    let mut out = Out::default();
    let int = |key: &str| v.get(key).and_then(Value::as_u64).map(|n| n as usize);
    match kind {
        "Breadcrumb" => out.settings = Some("Connections"),
        "GoSettings" => out.settings = Some("Account"),
        // ---- the start screen
        "Resume" | "Discard" => {
            if let Some(r) = xfer.resumable.lock().unwrap().clone() {
                if kind == "Resume" {
                    xfer.start(backend, r.source, r.dest, true, false);
                } else {
                    xfer.discard_saved(&r.source);
                }
            }
        }
        "Pick" => {
            let key = v.get("key").and_then(Value::as_str).unwrap_or_default();
            let mut s = setup();
            s.picked = Some(if key == "liked" { Source::Liked } else { Source::Playlist(key.trim_start_matches("playlist:").to_owned()) });
        }
        "Link" => {
            let mut s = setup();
            s.link = v.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
            s.picked = None;
        }
        "Name" => setup().name = v.get("text").and_then(Value::as_str).unwrap_or_default().to_owned(),
        "ToLiked" => setup().to_liked = v.get("on").and_then(Value::as_bool).unwrap_or(false),
        "Account" => match v.get("act").and_then(Value::as_str).unwrap_or_default() {
            "signIn" => spotify_sign_in(backend),
            act @ ("signOut" | "change") => {
                xfer.set_cookie(None, backend);
                setup().picked = None;
                // "Change" signs straight in again.
                if act == "change" {
                    spotify_sign_in(backend);
                }
            }
            _ => {}
        },
        "Start" => {
            let go = {
                let s = setup();
                chosen(&s).map(|c| (if s.to_liked && likes_like(&c) { Dest::Liked } else { Dest::Playlist(s.name.trim().to_owned()) }, c.source))
            };
            if let Some((dest, source)) = go {
                xfer.start(backend, source, dest, false, false);
                let mut s = setup();
                s.tab = Tab::All;
                s.shown = ROWS;
                s.pick = None;
                s.focus = None;
                s.seen = None;
            }
        }
        // ---- running
        "Pause" => {
            let paused = xfer.job.lock().unwrap().as_ref().is_some_and(|j| j.paused);
            xfer.set_paused(!paused);
        }
        "Cancel" => {
            xfer.cancel();
            out.toast = Some(tr!("transfer-cancelled").to_owned());
        }
        "Check" => setup().reviewing = true,
        "Tab" => {
            let mut s = setup();
            s.tab = match v.get("id").and_then(Value::as_str).unwrap_or_default() {
                "matched" => Tab::Matched,
                "look" => Tab::Look,
                "missing" => Tab::Missing,
                _ => Tab::All,
            };
            s.shown = ROWS;
        }
        "More" => setup().shown += ROWS,
        "PlayMatch" => {
            out.play = int("i").and_then(|i| xfer.job.lock().unwrap().as_ref()?.results.get(i)?.track().cloned());
        }
        // ---- the review
        "AllSongs" => setup().reviewing = false,
        "KeepRest" => xfer.finish_review(),
        "Candidate" => {
            let guard = xfer.job.lock().unwrap();
            let mut s = setup();
            if let (Some(job), Some(k)) = (guard.as_ref(), int("k"))
                && let Some(at) = review_at(&s, job)
            {
                s.pick = Some((at, k));
            }
        }
        "PlayCandidate" => {
            let guard = xfer.job.lock().unwrap();
            let s = setup();
            if let Some(job) = guard.as_ref()
                && let Some(Choice { at, current_label, .. }) = review_state(&s, job)
            {
                out.play = match int("k") {
                    Some(k) => job.doubts[at].candidates.get(k).cloned(),
                    None => current_label,
                };
            }
        }
        "Skip" | "Decide" | "Previous" => {
            // The job's lock before the setup's, everywhere.
            let guard = xfer.job.lock().unwrap();
            let mut s = setup();
            let decided = {
                let Some(job) = guard.as_ref() else { return Ok(out) };
                let Some(Choice { at, current, current_label, picked }) = review_state(&s, job) else { return Ok(out) };
                let total = job.doubts.len();
                // After deciding, the next song still to check (after this one, then from the top).
                let next = (at + 1..total).chain(0..at).find(|&k| job.doubts[k].decision.is_none());
                let has_current = current.is_some() || current_label.is_some();
                let decision = match kind {
                    "Skip" => Decision::Skip,
                    _ => match picked {
                        Some(k) if Some(k) != current => Decision::Pick(k),
                        _ if has_current => Decision::Keep,
                        _ => Decision::Skip,
                    },
                };
                (at, next, decision)
            };
            let (at, next, decision) = decided;
            s.pick = None;
            s.focus = if kind == "Previous" { at.checked_sub(1) } else { next };
            drop(s);
            drop(guard);
            if kind != "Previous" {
                xfer.decide(at, decision);
            }
        }
        "Search" => {
            let guard = xfer.job.lock().unwrap();
            let mut s = setup();
            if let Some(job) = guard.as_ref()
                && let Some(at) = review_at(&s, job)
            {
                let sp = &job.tracks[job.doubts[at].index];
                let query = match sp.artists.first() {
                    Some(a) if !a.is_empty() => format!("{} {a}", sp.name),
                    _ => sp.name.clone(),
                };
                // The search page picks for this song until it's left.
                s.picking = Some(at);
                s.pick = None;
                s.signed_out_query = Some(query.clone());
                out.go = Some(Page::Search(query));
            }
        }
        // ---- done, stopped
        "Open" => {
            let guard = xfer.job.lock().unwrap();
            if let Some(job) = guard.as_ref() {
                out.go = match (&job.dest, job.summary.as_ref().and_then(|s| s.playlists.first())) {
                    (Dest::Liked, _) => Some(Page::Library(crate::nav::LibTab::Songs)),
                    (_, Some(id)) => Some(Page::Playlist(id.clone())),
                    _ => None,
                };
            }
        }
        "Another" => {
            xfer.dismiss();
            let mut s = setup();
            s.picked = None;
            s.link.clear();
            s.name_for = None;
        }
        "CopyList" => {
            let guard = xfer.job.lock().unwrap();
            if let Some(job) = guard.as_ref() {
                let list: Vec<String> = job
                    .tracks
                    .iter()
                    .zip(&job.results)
                    .filter(|(_, r)| matches!(r, Search::Missing | Search::Skipped))
                    .map(|(t, _)| format!("{} - {}", t.name, t.artist_line()))
                    .collect();
                out.copy = Some(list.join("\n"));
                out.toast = Some(tr!("transfer-list-copied").to_owned());
            }
        }
        "SearchMissed" => {
            let guard = xfer.job.lock().unwrap();
            if let Some(t) = guard.as_ref().zip(int("i")).and_then(|(j, i)| j.tracks.get(i)) {
                let q = format!("{} {}", t.name, t.artist_line());
                setup().signed_out_query = Some(q.clone());
                out.go = Some(Page::Search(q));
            }
        }
        "Retry" => {
            let source = xfer.job.lock().unwrap().as_ref().map(|j| j.source.clone());
            let r = xfer.resumable.lock().unwrap().clone().filter(|r| Some(&r.source) == source.as_ref());
            if let Some(r) = r {
                xfer.dismiss();
                xfer.start(backend, r.source, r.dest, true, false);
            }
        }
        "StartOver" => xfer.dismiss(),
        other => anyhow::bail!("unknown transfer act {other}"),
    }
    crate::content::changed();
    Ok(out)
}

/// Spotify's sign-in page (`App::start_spotify_sign_in`).
fn spotify_sign_in(backend: &Backend) {
    let xfer = xfer().clone();
    if xfer.signing_in.swap(true, Ordering::Relaxed) {
        return;
    }
    let backend = backend.clone();
    crate::login::spawn(crate::login::Site::Spotify, xfer.spotify_profile(), move |outcome| {
        match outcome {
            crate::login::Outcome::Cookie(c) => xfer.set_cookie(Some(c), &backend),
            crate::login::Outcome::Cancelled => {}
            crate::login::Outcome::Failed(e) => backend.report_error(tr!("login-spotify-failed", error = e.as_str())),
        }
        xfer.signing_in.store(false, Ordering::Relaxed);
        crate::content::changed();
    });
}

// ----------------------------------------------------------- the search page's part

/// Whether the search for `q` goes signed out: one a Search button here opened.
pub(crate) fn signed_out(q: &str) -> bool {
    setup().signed_out_query.as_deref() == Some(q)
}

/// A page other than search opened: choosing a match there is over.
pub(crate) fn left_search() {
    let mut s = setup();
    s.picking = None;
    s.signed_out_query = None;
}

/// On the search page while choosing a match (`pick_banner`): which Spotify song it's
/// for, as JSON, or null.
pub(crate) fn pick_banner() -> Value {
    let Some(at) = setup().picking else { return Value::Null };
    let song = {
        let guard = xfer().job.lock().unwrap();
        guard.as_ref().filter(|j| j.phase == Phase::Review).and_then(|j| j.tracks.get(j.doubts.get(at)?.index).cloned())
    };
    let Some(sp) = song else {
        // The review ended meanwhile (cancelled, or finished elsewhere).
        setup().picking = None;
        return Value::Null;
    };
    json!({
        "heading": tr!("transfer-choosing-for").to_uppercase(),
        "song": format!("{} · {}", sp.name, sp.artist_line()),
        "thumbs": thumbs(&sp.art), "hint": tr!("transfer-pick-or-play"), "back": tr!("transfer-back"),
    })
}

/// A song was chosen on the search page: it becomes the match, and the review moves on
/// (`use_pick`). The page to go back to.
pub(crate) fn use_pick(t: YtTrack) -> Option<Page> {
    let at = setup().picking.take()?;
    let xfer = xfer();
    xfer.decide_with(at, t);
    // Back on the next song still to check (after this one, then from the top).
    let focus = xfer.job.lock().unwrap().as_ref().and_then(|j| {
        let n = j.doubts.len();
        (at + 1..n).chain(0..at.min(n)).find(|&k| j.doubts[k].decision.is_none())
    });
    let mut s = setup();
    s.focus = focus;
    s.pick = None;
    Some(Page::Transfer)
}

// ------------------------------------------------------------------ Settings › Import

/// A row of Settings › Connections › Import (`settings_section`).
pub(crate) struct ImportRow {
    pub key: &'static str,
    pub title: String,
    pub desc: String,
    /// Its pills: (label, primary, act).
    pub pills: Vec<(String, bool, &'static str)>,
    /// Signing in: a spinner in place of the pills.
    pub busy: bool,
}

/// Settings › Connections › Import's rows: the transfer, with Open, and the Spotify
/// account; and the line under them while signing in.
pub(crate) fn settings_rows(backend: &Backend) -> (Vec<ImportRow>, Option<String>) {
    let xfer = xfer();
    xfer.ensure_account(backend);
    let account = xfer.account.lock().unwrap().clone();
    let (title, desc, pill, busy) = account_row(&account, false);
    let rows = vec![
        ImportRow { key: "transfer", title: tr!("transfer-title").to_owned(), desc: tr!("transfer-intro").to_owned(), pills: vec![(tr!("settings-open").to_owned(), true, "open")], busy: false },
        ImportRow { key: "spotify", title, desc, pills: pill.into_iter().collect(), busy },
    ];
    (rows, busy.then(|| tr!("settings-sign-in-finish").to_owned()))
}

/// A Settings › Import pill: the transfer page to go to, if any.
pub(crate) fn settings_set(key: &str, act: &str, backend: &Backend) -> Option<Page> {
    match (key, act) {
        ("transfer", _) => return Some(Page::Transfer),
        ("spotify", "signIn") => spotify_sign_in(backend),
        ("spotify", _) => {
            xfer().set_cookie(None, backend);
            setup().picked = None;
        }
        _ => {}
    }
    crate::content::changed();
    None
}

// -------------------------------------------------------- the card above the player

/// How long the "Done" card stays.
const DONE_LINGER: Duration = Duration::from_secs(6);

/// The card that follows the transfer while browsing (`sidebar_card`; the desktop's is in
/// its sidebar, the phone's above the player): while it runs, waits or failed, and for a
/// few seconds after it finishes. As JSON, or null.
pub(crate) fn card() -> Value {
    let Some(xfer) = XFER.get() else { return Value::Null };
    let guard = xfer.job.lock().unwrap();
    let Some(job) = guard.as_ref() else { return Value::Null };
    if job.phase == Phase::Done && setup().card_gone {
        return Value::Null;
    }
    let (frac, status) = match &job.phase {
        Phase::Reading => (0.0, tr!("transfer-reading").to_owned()),
        Phase::Searching => {
            let f = job.searched() as f32 / job.tracks.len().max(1) as f32;
            (f, if job.paused { tr!("transfer-paused").to_owned() } else { format!("{}%", (f * 100.0) as u32) })
        }
        Phase::Checking => (1.0, tr!("transfer-checking").to_owned()),
        Phase::Review => (1.0, tr!("transfer-review").to_owned()),
        Phase::Saving => match job.redo {
            Some((done, of)) => (done as f32 / of.max(1) as f32, tr!("transfer-readding").to_owned()),
            None => (job.saving.0 as f32 / job.saving.1.max(1) as f32, tr!("transfer-adding").to_owned()),
        },
        Phase::Done => (1.0, tr!("ui-done").to_owned()),
        Phase::Failed(_) => (0.0, tr!("transfer-stopped-status").to_owned()),
    };
    json!({ "title": tr!("transfer-short-title"), "status": status, "frac": frac.clamp(0.0, 1.0), "review": job.phase == Phase::Review })
}

// ------------------------------------------------------------------------- polling

/// Between events: tell the user when the transfer needs them or finished (`poll`).
/// Whether the library and liked songs should be read again.
pub(crate) fn poll(on_page: bool) -> bool {
    let Some(xfer) = XFER.get() else { return false };
    let (phase, name, doubts) = match xfer.job.lock().unwrap().as_ref() {
        Some(j) => (Some(j.phase.clone()), j.name.clone(), j.doubts.len()),
        None => (None, String::new(), 0),
    };
    let mut s = setup();
    // The "Done" card leaves: the app draws it once more.
    if phase == Some(Phase::Done) && !s.card_gone && s.done_at.is_some_and(|t| t.elapsed() >= DONE_LINGER) {
        s.card_gone = true;
        drop(s);
        crate::content::changed();
        return false;
    }
    if phase == s.seen {
        return false;
    }
    s.done_at = (phase == Some(Phase::Done)).then(Instant::now);
    s.card_gone = false;
    if phase != Some(Phase::Review) {
        s.reviewing = false;
    }
    s.seen = phase.clone();
    drop(s);
    let toast = |text: String| crate::api::emit(crate::api::Event::Player { json: json!({ "type": "Toast", "text": text }).to_string() });
    match &phase {
        Some(Phase::Review) if !on_page => toast(tr!("transfer-review-notice", count = fmt_n(doubts))),
        Some(Phase::Done) => {
            if !on_page {
                toast(tr!("transfer-complete-notice", name = name.as_str()));
            }
            // Liked Music and the library's playlists changed.
            return true;
        }
        Some(Phase::Failed(_)) if !on_page => toast(tr!("transfer-failed-notice").to_owned()),
        _ => {}
    }
    false
}
