//! The playing song's lyrics as the desktop window asks for them and lets them be changed:
//! asked for once they're due (`ui::lyrics_ask`), Now playing's lyrics options
//! (`nowplaying::lyric_options`: the source, translation, romanization and this song's
//! timing), and Search lyrics (`dialogs::ManualLyrics`): searched for by hand, a file
//! imported, or back to the automatic ones. The app draws the options and the search page
//! from `view`, sends what's tapped to `act`, and reads `view` again on the player's
//! `{"type": "Lyrics"}`.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use serde_json::{Value, json};

use super::{Play, Sung, show_roman, show_trans, toast};
use crate::api::{Event, emit};
use crate::backend::Req;
use crate::lyrics::{Lyrics, LyricsSet, Provider, SyncKind};
use crate::model::Track;
use crate::ui::lyric_prefs::Prefs;
use crate::ui::lyrics_ask::{Due, Held, LyricEdits, LyricsAsk, Seen};

/// When the lyrics are asked for and the edits made to them (the desktop's `lyrics_ask`
/// and `lyric_edits`), and Search lyrics while it's open.
#[derive(Default)]
pub(crate) struct Asking {
    ask: LyricsAsk,
    edits: LyricEdits,
    /// The app is in the background (the desktop's `window_hidden`): the phone's locked,
    /// or another app is in front.
    hidden: bool,
    search: Option<Search>,
    /// Counts the searches made (`manual_lyrics_gen`): an answer to an older one is left out.
    searches: u64,
}

/// Search lyrics (`dialogs::ManualLyrics`), for the song it was opened on.
struct Search {
    video_id: String,
    /// What its fields start with: the song's own.
    title: String,
    artist: String,
    album: String,
    duration: String,
    /// The song's length, which an imported file's last line ends by.
    song_ms: i32,
    /// Counts the times it was opened: the app's fields start over for each.
    opened: u64,
    searching: bool,
    generation: u64,
    results: Option<Result<LyricsSet, String>>,
    /// A picked file being read.
    importing: bool,
    import_error: Option<String>,
}

impl Sung {
    /// The source shown (`lyric_choice`): the song's pick, then the listener's order; lyrics
    /// picked or imported for the song show even from a source that's off.
    pub(crate) fn shown(&self, prefs: &Prefs) -> Option<Provider> {
        let (id, set) = self.lyrics.as_deref()?;
        prefs.choose(id, set).or_else(|| self.custom.then(|| set.sources.first().map(|l| l.provider)).flatten())
    }

    /// The lyrics shown, with the song they're for.
    pub(crate) fn chosen(&self, prefs: &Prefs) -> Option<(&str, &Lyrics)> {
        let (id, set) = self.lyrics.as_deref()?;
        Some((id.as_str(), set.get(self.shown(prefs)?)?))
    }

    /// What the lyrics view is drawn from, by its count: drawn again when it changes.
    pub(crate) fn drawn(&self) -> u64 {
        self.changes
    }

    /// The lyrics view starts over (the desktop's `lyric_view.reset()`).
    fn restart(&mut self) {
        self.revision += 1;
        self.changes += 1;
    }
}

/// A sync type, as the settings' lyrics sources name it.
fn sync_key(k: SyncKind) -> &'static str {
    match k {
        SyncKind::Syllable => "syllable",
        SyncKind::Word => "word",
        SyncKind::Line => "line",
        SyncKind::Unsynced => "plain",
    }
}

/// A sync type, as Now playing says it (`nowplaying::sync_label`).
fn sync_label(k: SyncKind) -> &'static str {
    match k {
        SyncKind::Syllable => crate::tr!("player-sync-syllable"),
        SyncKind::Word => crate::tr!("player-sync-word"),
        SyncKind::Line => crate::tr!("player-sync-line"),
        SyncKind::Unsynced => crate::tr!("player-sync-none"),
    }
}

/// The picker's `file://` URL as a path (a plain path stays as it is).
fn file_path(uri: &str) -> std::path::PathBuf {
    url::Url::parse(uri).ok().filter(|u| u.scheme() == "file").and_then(|u| u.to_file_path().ok()).unwrap_or_else(|| std::path::PathBuf::from(uri))
}

/// This song's timing, as the desktop's options menu says it: ‹ +0.1s ›.
fn timing_label(off: f32) -> String {
    format!("{off:+.1}s").replace("+0.0", "0.0")
}

impl Play {
    /// `playing`'s lyrics are the ones to show, asked for when `ask_lyrics` says (the
    /// desktop's `want_lyrics`). The same song again keeps what it has, loaded or on its
    /// way; an empty answer is asked for again. Search lyrics for another song closes.
    pub(super) fn want_lyrics(&self, playing: &Track) {
        {
            let mut s = self.sung.lock().unwrap();
            let held = match s.lyrics.as_deref() {
                Some((id, set)) if *id == playing.id => {
                    if set.sources.is_empty() { Held::Empty } else { Held::Lyrics }
                }
                _ => Held::Nothing,
            };
            let mut a = self.asking.lock().unwrap();
            if a.ask.want(playing.clone(), held, Instant::now()) {
                *s = Sung { revision: s.revision, changes: s.changes, extras_gen: s.extras_gen + 1, ..Sung::default() };
            }
            s.restart();
            // Not once another song plays (`lyrics_search_stays`).
            if a.search.as_ref().is_some_and(|x| x.video_id != playing.id) {
                a.search = None;
            }
        }
        lyrics_changed();
    }

    /// Every tick: the playing song's lyrics asked for once they're due (the desktop's
    /// `ask_lyrics`). On screen means Now playing's lyrics showing, or the line over its
    /// video; with the app in the background nothing is, and nothing's asked for until
    /// it's back.
    pub(crate) fn ask_lyrics(&self) {
        let now = Instant::now();
        let (playing, current, video) = {
            let p = self.player.lock().unwrap();
            (p.playing() && !p.buffering, p.current().is_some(), p.shown_video().is_some())
        };
        #[cfg(target_os = "android")]
        let surface = crate::stage::lyrics_shown();
        #[cfg(not(target_os = "android"))]
        let surface = false;
        let np_open = self.np_open.load(Ordering::Relaxed);
        let position = self.audio.status.position();
        let (due, edit) = {
            let mut a = self.asking.lock().unwrap();
            // Stalled midway (the download fell behind): not heard.
            let heard = a.ask.moving(playing, position, now);
            let on_screen = !a.hidden && current && (surface || (np_open && video));
            let seen = Seen { on_screen, hidden: a.hidden, playing: heard };
            match a.ask.poll(now, seen) {
                Due::Now(track) => {
                    log::debug!("lyrics: asking for {} (on screen: {}, playing: {})", track.id, seen.on_screen, seen.playing);
                    let edit = a.edits.of(&track.id);
                    (Some(track), edit)
                }
                Due::After(_) | Due::Wait => (None, 0),
            }
        };
        if let Some(track) = due {
            self.backend.request(Req::Lyrics { track, edit });
        }
    }

    /// Ask for `track`'s lyrics now, outside the usual wait (Settings, as a source is
    /// switched on): it isn't asked for a second time when it's due or wanted again.
    pub(super) fn ask_lyrics_now(&self, track: Track) {
        let edit = {
            let mut a = self.asking.lock().unwrap();
            a.ask.asked_elsewhere(&track.id, Instant::now());
            a.edits.of(&track.id)
        };
        self.backend.request(Req::Lyrics { track, edit });
    }

    /// A song's lyrics came. A look already on its way when custom lyrics were saved or
    /// reset comes back from before: it doesn't replace what was picked or reset.
    pub(super) fn on_lyrics(&self, video_id: String, lyrics: LyricsSet, custom: bool, edit: u64) {
        let current = {
            let mut a = self.asking.lock().unwrap();
            a.ask.got(&video_id);
            a.edits.current(&video_id, edit)
        };
        if !current || self.player.lock().unwrap().playing_id() != Some(video_id.as_str()) {
            return;
        }
        let shown = self.lyric_prefs.lock().unwrap().choose(&video_id, &lyrics);
        log::info!("lyrics: showing {}", shown.map_or("nothing", |p| p.key()));
        {
            let mut s = self.sung.lock().unwrap();
            s.lyrics = Some(Arc::new((video_id, lyrics)));
            s.custom = custom;
            s.changes += 1;
        }
        self.request_lyric_extras();
        lyrics_changed();
        // Whether the Lyrics chip is on.
        self.with(|_| ());
    }

    /// Romanization and translation came, for the lyrics shown when they were asked for.
    pub(super) fn on_lyric_extras(&self, video_id: String, source: String, target: String, extras: crate::translate::Extras, generation: u64) {
        if self.player.lock().unwrap().playing_id() != Some(video_id.as_str()) {
            return;
        }
        let mut s = self.sung.lock().unwrap();
        // The lyrics may have been picked anew (or reset) while these were on their way.
        if generation == s.extras_gen {
            s.extras = Some(Arc::new((video_id, source, target, extras)));
            s.changes += 1;
        }
    }

    /// Lyrics picked from Search lyrics, or a file's, were kept for `video_id`.
    pub(super) fn on_custom_lyrics(&self, video_id: String, lyrics: LyricsSet, edit: u64) {
        // A reset or save made after this one stands.
        if !self.asking.lock().unwrap().edits.current(&video_id, edit) {
            return;
        }
        if self.player.lock().unwrap().playing_id() == Some(video_id.as_str()) {
            {
                let mut s = self.sung.lock().unwrap();
                s.lyrics = Some(Arc::new((video_id, lyrics)));
                s.custom = true;
                // They may share a source with what showed before: their romanization and
                // translation are asked for anew, and an answer about the old ones is left out.
                s.extras = None;
                s.asked = None;
                s.extras_gen += 1;
                s.restart();
            }
            self.request_lyric_extras();
            lyrics_changed();
            self.with(|_| ());
        }
        toast(crate::tr!("toast-lyrics-saved").to_owned());
    }

    /// Search lyrics' results came, for the search still open if it's that one.
    pub(super) fn on_lyrics_search(&self, video_id: String, generation: u64, results: Result<LyricsSet, String>) {
        {
            let mut a = self.asking.lock().unwrap();
            let Some(s) = a.search.as_mut().filter(|s| s.video_id == video_id && s.generation == generation) else { return };
            s.searching = false;
            s.results = Some(results);
        }
        lyrics_changed();
    }

    /// Who submitted a song's saved Unison lyrics, found after they were shown.
    pub(super) fn on_unison_credit(&self, video_id: String, credits: Vec<(Provider, crate::lyrics::UnisonCredit)>) {
        let mut s = self.sung.lock().unwrap();
        let Some(sung) = s.lyrics.clone().filter(|l| l.0 == video_id) else { return };
        let (id, mut set) = (*sung).clone();
        for (provider, credit) in credits {
            if let Some(l) = set.sources.iter_mut().find(|l| l.provider == provider && l.unison.as_ref().is_some_and(|c| c.submitter.is_none())) {
                l.unison = Some(credit);
            }
        }
        s.lyrics = Some(Arc::new((id, set)));
        s.changes += 1;
    }

    /// Now playing's lyrics options and Search lyrics, as JSON: `{id, loaded, custom, shown,
    /// sources, trans, transLabel, roman, timing, search}`.
    pub(crate) fn lyrics_view(&self) -> Value {
        let playing = self.player.lock().unwrap().playing_id().map(str::to_owned);
        let sung = self.sung();
        let prefs = self.lyric_prefs.lock().unwrap();
        let ours = sung.lyrics.as_deref().filter(|(id, _)| Some(id) == playing.as_ref());
        let shown = ours.and(sung.shown(&prefs));
        let source = |p: Provider| json!({ "key": p.key(), "name": p.name(), "sync": sync_key(p.sync()), "syncLabel": sync_label(p.sync()) });
        let sources: Vec<Value> = ours.map(|(_, set)| prefs.available(set)).unwrap_or_default().into_iter().map(source).collect();
        let timing = ours.zip(shown).map(|((id, _), p)| {
            let off = prefs.song_offset(id, p);
            json!({ "label": timing_label(off), "zero": off == 0.0 })
        });
        let name = crate::i18n::lyrics_name(&prefs.target);
        let trans_label = crate::tr!("player-translation-language", language = name.as_ref());
        drop(prefs);
        let a = self.asking.lock().unwrap();
        let search = a.search.as_ref().map(|s| {
            let results = match &s.results {
                Some(Ok(set)) => Some(
                    set.sources
                        .iter()
                        .map(|l| {
                            let count = crate::lyrics::sung_lines(l).count();
                            let sync = l.provider.sync();
                            json!({
                                "name": l.provider.name(),
                                "sync": sync_key(sync),
                                "meta": format!("{} · {}", sync_label(sync), crate::tr!("dialog-lyrics-lines", count = count)),
                                "preview": crate::lyrics::sung_lines(l).take(2).collect::<Vec<_>>(),
                            })
                        })
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            };
            json!({
                "opened": s.opened,
                "title": s.title,
                "artist": s.artist,
                "album": s.album,
                "duration": s.duration,
                "searching": s.searching,
                "importing": s.importing,
                "importError": s.import_error,
                "error": s.results.as_ref().and_then(|r| r.as_ref().err()),
                "empty": matches!(&s.results, Some(Ok(set)) if set.sources.is_empty()),
                "results": results,
            })
        });
        json!({
            "id": playing,
            "loaded": ours.is_some(),
            "custom": ours.is_some() && sung.custom,
            "shown": shown.map(source),
            "sources": sources,
            "trans": show_trans(),
            "transLabel": trans_label,
            "roman": show_roman(),
            "timing": timing,
            "search": search,
        })
    }

    /// Now playing's ⋮ on a song (not a video) adds Search lyrics…, and Reset to automatic
    /// lyrics for lyrics picked or imported (`lyric_options`).
    pub(crate) fn lyric_menu_rows(&self) -> Vec<Value> {
        let row = |glyph: &str, label: &str, cmd: Value| json!({ "glyph": glyph, "label": label, "act": { "type": "Lyrics", "cmd": cmd } });
        let mut rows = vec![row("SEARCH", crate::tr!("player-search-lyrics"), json!({ "type": "Search" }))];
        let custom = {
            let playing = self.player.lock().unwrap().playing_id().map(str::to_owned);
            let s = self.sung.lock().unwrap();
            s.custom && s.lyrics.as_deref().is_some_and(|(id, _)| Some(id) == playing.as_ref())
        };
        if custom {
            rows.push(row("ROTATE_CW", crate::tr!("player-reset-lyrics"), json!({ "type": "Reset" })));
        }
        rows
    }

    /// Something tapped or typed on the lyrics options or Search lyrics, as JSON:
    /// `{type: "Source", key}`, `Translation`/`Romanization` `{on}`, `Timing` `{by: 1, -1,
    /// or 0 to reset}`, `Search` (opens it), `CloseSearch`, `Find` `{title, artist, album,
    /// duration}`, `Import` `{uri}`, `Pick` `{index}`, `Reset`, and `AppShown` `{shown}`.
    pub(crate) fn lyrics_act(&self, v: &Value) -> anyhow::Result<()> {
        let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
        let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_owned();
        let on = v.get("on").and_then(Value::as_bool).unwrap_or(false);
        match kind {
            "AppShown" => {
                self.asking.lock().unwrap().hidden = !v.get("shown").and_then(Value::as_bool).unwrap_or(true);
                return Ok(());
            }
            "Source" => self.pick_lyrics(&text("key")),
            "Translation" | "Romanization" => {
                crate::settings::put_flag(if kind == "Translation" { "show_trans" } else { "show_roman" }, on);
                crate::look::changed();
                self.request_lyric_extras();
            }
            "Timing" => {
                let by = v.get("by").and_then(Value::as_i64).unwrap_or(0);
                let sung = self.sung();
                let shown = self.lyric_prefs(|p| sung.shown(p));
                if let (Some((id, _)), Some(p)) = (sung.lyrics.as_deref(), shown) {
                    crate::settings::change_lyrics(self, |prefs| {
                        let off = if by == 0 { 0.0 } else { prefs.song_offset(id, p) + by as f32 * 0.1 };
                        prefs.set_song_offset(id, p, off);
                    });
                }
            }
            "Search" => self.open_lyrics_search(),
            "CloseSearch" => self.asking.lock().unwrap().search = None,
            "Find" => {
                let title = text("title");
                let mut a = self.asking.lock().unwrap();
                if a.search.is_none() || title.is_empty() {
                    return Ok(());
                }
                a.searches += 1;
                let generation = a.searches;
                let Some(s) = a.search.as_mut() else { return Ok(()) };
                s.generation = generation;
                s.searching = true;
                s.import_error = None;
                s.results = None;
                let album = text("album");
                self.backend.request(Req::ManualLyricsSearch {
                    video_id: s.video_id.clone(),
                    title,
                    artist: text("artist"),
                    album: (!album.is_empty()).then_some(album),
                    duration: crate::lyrics::parse_duration_input(&text("duration")),
                    generation,
                });
            }
            "Import" => self.import_lyrics(file_path(&text("uri"))),
            "Pick" => {
                let index = v.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                let mut a = self.asking.lock().unwrap();
                let picked = a.search.as_ref().and_then(|s| match &s.results {
                    Some(Ok(set)) => set.sources.get(index).map(|l| (s.video_id.clone(), l.clone())),
                    _ => None,
                });
                let Some((video_id, lyrics)) = picked else { return Ok(()) };
                // Done once one's picked, as the desktop's dialog is.
                a.search = None;
                let edit = a.edits.begin(&video_id);
                self.backend.request(Req::SaveCustomLyrics { video_id, lyrics, edit });
            }
            "Reset" => self.reset_lyrics(),
            _ => anyhow::bail!("unknown lyrics act {kind:?}"),
        }
        lyrics_changed();
        Ok(())
    }

    /// The song's lyrics from another of the sources that have them (`lyric_options`).
    fn pick_lyrics(&self, key: &str) {
        let sung = self.sung();
        let Some((id, set)) = sung.lyrics.as_deref() else { return };
        let (available, shown) = self.lyric_prefs(|p| (p.available(set), sung.shown(p)));
        let Some(p) = available.iter().copied().find(|p| p.key() == key).filter(|p| Some(*p) != shown) else { return };
        crate::settings::change_lyrics(self, |prefs| prefs.pick(id, set, p));
        crate::downloads::lyrics_picked(id);
        log::info!("lyrics: showing {} ({}/{}) by choice", p.key(), available.iter().position(|x| *x == p).map_or(0, |i| i + 1), available.len());
        self.sung.lock().unwrap().restart();
    }

    /// Search lyrics opened on the song playing, its fields filled in from it
    /// (`open_manual_lyrics_dialog`).
    fn open_lyrics_search(&self) {
        let (track, secs) = {
            let p = self.player.lock().unwrap();
            let Some(track) = p.playing_track().cloned() else { return };
            let secs = track.duration.or_else(|| self.audio.status.duration().map(|d| d.as_secs() as u32).filter(|&s| s > 0));
            (track, secs)
        };
        let (duration, song_ms) = crate::lyrics::search_duration(secs);
        let mut a = self.asking.lock().unwrap();
        let opened = a.search.as_ref().map_or(0, |s| s.opened) + 1;
        a.search = Some(Search {
            video_id: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist_line(),
            album: track.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            duration,
            song_ms,
            opened,
            searching: false,
            generation: 0,
            results: None,
            importing: false,
            import_error: None,
        });
    }

    /// A lyrics file picked on Search lyrics, read off this thread (the picker's copy of it
    /// goes after): kept as the song's lyrics, or the search says why it couldn't be.
    fn import_lyrics(&self, path: std::path::PathBuf) {
        let (video_id, song_ms) = {
            let mut a = self.asking.lock().unwrap();
            let Some(s) = a.search.as_mut() else { return };
            s.importing = true;
            s.import_error = None;
            (s.video_id.clone(), s.song_ms)
        };
        std::thread::spawn(move || {
            let read = crate::lyrics::import_file(&path, song_ms);
            let _ = std::fs::remove_file(&path);
            let Some(play) = crate::api::play() else { return };
            {
                let mut a = play.asking.lock().unwrap();
                let Some(s) = a.search.as_mut().filter(|s| s.video_id == video_id) else { return };
                s.importing = false;
                match read {
                    Ok(lyrics) => {
                        a.search = None;
                        let edit = a.edits.begin(&video_id);
                        play.backend.request(Req::SaveCustomLyrics { video_id, lyrics, edit });
                    }
                    Err(msg) => s.import_error = Some(msg),
                }
            }
            lyrics_changed();
        });
    }

    /// Back to the song's automatic lyrics (`lyric_options`' Reset to automatic lyrics).
    fn reset_lyrics(&self) {
        let Some(track) = self.player.lock().unwrap().playing_track().cloned() else { return };
        {
            let mut s = self.sung.lock().unwrap();
            if !s.custom {
                return;
            }
            *s = Sung { revision: s.revision, changes: s.changes, extras_gen: s.extras_gen + 1, ..Sung::default() };
            s.restart();
        }
        let edit = {
            let mut a = self.asking.lock().unwrap();
            // Its answer is the song's lyrics: not asked for again meanwhile.
            a.ask.asked_elsewhere(&track.id, Instant::now());
            a.edits.begin(&track.id)
        };
        self.backend.request(Req::ClearCustomLyrics { track, edit });
        self.with(|_| ());
    }
}

/// The app reads the lyrics options and Search lyrics again.
fn lyrics_changed() {
    emit(Event::Player { json: json!({ "type": "Lyrics" }).to_string() });
}
