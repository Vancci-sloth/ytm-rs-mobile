//! Your Recap's own count: how long the phone has played music, and what, year by year,
//! from the day it started counting. YouTube Music keeps the real Recap for its own apps
//! (see `ytm::recap`); this is the part the app can know for itself. Time counts while a
//! song plays (not paused, not loading), and a play counts once a song has been heard for
//! `PLAY_AFTER`, as YouTube counts them. Kept in `listening.json` in the app's files.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::Track;
use crate::player::Player;

/// Heard this long, a song counts as played.
const PLAY_AFTER: f64 = 30.0;
/// A gap between two looks longer than this (the app asleep, the phone busy) counts as
/// no more than it.
const MAX_STEP: Duration = Duration::from_secs(2);
/// How often the count is written while it changes.
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// How many songs and artists the page shows.
const TOP: usize = 5;

/// One year's count.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct Year {
    /// When the count of this year started (Unix seconds): the first song heard in it.
    since: u64,
    seconds: f64,
    plays: u64,
    /// By the song's id.
    songs: HashMap<String, Song>,
    /// By the artist's channel id, or their name when there's none.
    artists: HashMap<String, Artist>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Song {
    /// As it was last heard, to show and play again.
    track: Track,
    seconds: f64,
    plays: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Artist {
    name: String,
    id: Option<String>,
    seconds: f64,
    plays: u64,
}

/// The play being counted: its generation, how long of it has been heard, and whether it
/// has counted as a play yet.
struct Current {
    generation: u64,
    heard: f64,
    counted: bool,
}

pub(crate) struct Listening {
    file: PathBuf,
    years: BTreeMap<i32, Year>,
    current: Option<Current>,
    /// When it last looked, while a song played.
    looked: Option<Instant>,
    dirty: bool,
    saved_at: Instant,
}

impl Listening {
    pub(crate) fn load(file: PathBuf) -> Self {
        let years = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, years, current: None, looked: None, dirty: false, saved_at: Instant::now() }
    }

    /// Count what's played since the last look (often: each of the player's ticks).
    pub(crate) fn sync(&mut self, p: &Player) {
        let now = Instant::now();
        // A song's music video picked on its switch is still that song.
        let heard = p.heard_song().filter(|_| p.playing() && !p.buffering);
        let Some(t) = heard else {
            self.looked = None;
            return;
        };
        let step = self.looked.map_or(Duration::ZERO, |at| now.duration_since(at).min(MAX_STEP));
        self.looked = Some(now);
        if self.current.as_ref().is_none_or(|c| c.generation != p.generation) {
            self.current = Some(Current { generation: p.generation, heard: 0.0, counted: false });
        }
        if !step.is_zero() {
            let c = self.current.as_mut().expect("set above");
            c.heard += step.as_secs_f64();
            let play = !c.counted && c.heard >= PLAY_AFTER;
            c.counted |= play;
            self.add(t, step.as_secs_f64(), play, crate::unix_secs());
        }
        if self.dirty && self.saved_at.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }

    /// Add `seconds` of `t` heard at `at`, and a play of it with `play`.
    fn add(&mut self, t: &Track, seconds: f64, play: bool, at: u64) {
        let year = self.years.entry(year_of(at, crate::ytmapi::utc_offset_minutes())).or_insert_with(|| Year { since: at, ..Year::default() });
        let plays = u64::from(play);
        year.seconds += seconds;
        year.plays += plays;
        let song = year.songs.entry(t.id.clone()).or_insert_with(|| Song { track: t.clone(), seconds: 0.0, plays: 0 });
        song.track = t.clone();
        song.seconds += seconds;
        song.plays += plays;
        // The time goes to each of the song's artists, as a play of it does.
        for a in &t.artists {
            let key = a.id.clone().unwrap_or_else(|| a.name.clone());
            let artist = year.artists.entry(key).or_insert_with(|| Artist { name: a.name.clone(), id: a.id.clone(), seconds: 0.0, plays: 0 });
            artist.name.clone_from(&a.name);
            artist.seconds += seconds;
            artist.plays += plays;
        }
        self.dirty = true;
    }

    /// Write the count, if it changed since it was last written.
    pub(crate) fn save(&mut self) {
        self.saved_at = Instant::now();
        if !self.dirty {
            return;
        }
        let Ok(text) = serde_json::to_string(&self.years) else { return };
        // Written beside it and moved over, so a kill midway leaves the last one whole.
        let tmp = self.file.with_extension("json.tmp");
        match std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, &self.file)) {
            Ok(()) => self.dirty = false,
            Err(e) => log::warn!("couldn't save the listening count: {e}"),
        }
    }

    /// This year's count, for Your Recap: `null` before anything's been heard in it.
    /// `row` writes a song the way the app's song rows take it.
    pub(crate) fn json(&self, row: impl Fn(&Track) -> Value) -> Value {
        let now = crate::unix_secs();
        let this = year_of(now, crate::ytmapi::utc_offset_minutes());
        let Some(y) = self.years.get(&this) else { return Value::Null };
        let minutes = |s: f64| (s / 60.0).floor() as u64;
        let detail = |seconds: f64, plays: u64| crate::tr!("recap-time-plays", minutes = grouped(minutes(seconds)), count = plays, plays = grouped(plays));
        let mut songs: Vec<&Song> = y.songs.values().collect();
        songs.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then(b.plays.cmp(&a.plays)));
        let mut artists: Vec<&Artist> = y.artists.values().collect();
        artists.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then(b.plays.cmp(&a.plays)));
        let total = minutes(y.seconds);
        let stat = |n: u64, label: String| json!({ "value": grouped(n), "label": label });
        json!({
            // Passed as text: Fluent would write the year 2,026.
            "title": crate::tr!("recap-year", year = this.to_string()),
            // Milliseconds, as JavaScript's dates take them, and the language to write it in.
            "since": y.since * 1000,
            "locale": crate::i18n::current(),
            "minutes": stat(total, crate::tr!("recap-minutes", count = total)),
            "stats": [
                stat(y.plays, crate::tr!("recap-plays", count = y.plays)),
                stat(y.songs.len() as u64, crate::tr!("recap-songs", count = y.songs.len() as u64)),
                stat(y.artists.len() as u64, crate::tr!("recap-artists", count = y.artists.len() as u64)),
            ],
            // As song rows, the time and plays where a row says its plays.
            "songs": songs
                .iter()
                .take(TOP)
                .map(|s| {
                    let mut r = row(&s.track);
                    if let Some(o) = r.as_object_mut() {
                        o.insert("playsText".into(), json!(detail(s.seconds, s.plays)));
                    }
                    r
                })
                .collect::<Vec<_>>(),
            "artists": artists.iter().take(TOP).map(|a| json!({ "name": a.name, "id": a.id, "detail": detail(a.seconds, a.plays) })).collect::<Vec<_>>(),
        })
    }
}

/// `n` with its thousands marked, the way this run's language writes them: "12,345", or
/// "12.345" where a comma is the decimal mark.
fn grouped(n: u64) -> String {
    grouped_with(n, if crate::i18n::decimal("0.5") == "0,5" { '.' } else { ',' })
}

fn grouped_with(n: u64, mark: char) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(d);
    }
    out
}

/// The year, in local time, of Unix time `secs` at `offset` minutes from UTC.
fn year_of(secs: u64, offset: i32) -> i32 {
    let days = (secs as i64 + i64::from(offset) * 60).div_euclid(86_400);
    // Howard Hinnant's days-to-civil, for the year alone.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Link;

    fn link(name: &str, id: Option<&str>) -> Link {
        Link { name: name.into(), id: id.map(str::to_owned) }
    }

    #[test]
    fn years_turn_at_local_midnight() {
        // 2026-12-31 23:30 UTC is still 2026 in Mexico City (UTC-6) and already 2027 in Tokyo.
        let t = 1_798_759_800;
        assert_eq!(year_of(t, 0), 2026);
        assert_eq!(year_of(t, -360), 2026);
        assert_eq!(year_of(t, 540), 2027);
        assert_eq!(year_of(0, 0), 1970);
        assert_eq!(year_of(951_782_400, 0), 2000); // 2000-02-29
    }

    #[test]
    fn groups_thousands() {
        assert_eq!(grouped_with(0, ','), "0");
        assert_eq!(grouped_with(999, ','), "999");
        assert_eq!(grouped_with(199_872, ','), "199,872");
        assert_eq!(grouped_with(1_234_567, '.'), "1.234.567");
    }

    #[test]
    fn counts_time_plays_and_artists() {
        let dir = std::env::temp_dir().join(format!("ytm-listening-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut l = Listening::load(dir.join("listening.json"));
        let song = |id: &str, by: &[(&str, Option<&str>)]| Track { id: id.into(), title: id.into(), artists: by.iter().map(|(n, i)| link(n, *i)).collect(), ..Default::default() };
        let a = song("a", &[("Feid", Some("UCfeid")), ("Young Miko", None)]);
        let b = song("b", &[("Feid", Some("UCfeid"))]);
        let at = crate::unix_secs();
        l.add(&a, 120.0, true, at);
        l.add(&b, 30.0, true, at);
        l.add(&a, 60.0, false, at);
        let v = l.json(|t| json!({ "id": t.id }));
        assert_eq!(v["minutes"]["value"], "3");
        let stats: Vec<&str> = v["stats"].as_array().unwrap().iter().map(|s| s["value"].as_str().unwrap()).collect();
        assert_eq!(stats, ["2", "2", "2"]);
        assert_eq!(v["songs"][0]["id"], "a");
        assert!(v["songs"][0]["playsText"].is_string());
        assert_eq!(v["artists"][0]["name"], "Feid");
        assert_eq!(l.years.values().next().unwrap().artists["UCfeid"].plays, 2);
        assert_eq!(l.years.values().next().unwrap().songs["a"].seconds, 180.0);
        // Kept across launches.
        l.save();
        let again = Listening::load(dir.join("listening.json"));
        assert_eq!(again.years, l.years);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
