//! Now playing's menu (`nowplaying::options_menu`), also the player bar's (`shell::player_bar`'s
//! song menu, from a long press): the song heard, its like going to the song version
//! standing in for a music video as the player's thumb does, Remove from playlist for a
//! song played from your own, then what the player does for it: the video's quality
//! while one shows, the sleep timer, Speed and effects, and stopping an A-B loop.

use serde_json::{Value, json};

use super::{Content, item};
use crate::play::Play;
use crate::player::Sleep;

/// A row with what it's set to at its end (`submenu_row`'s value).
fn valued(glyph: &str, label: &str, value: &str, act: Value) -> Value {
    let mut v = item(Some(glyph), label, act);
    v["value"] = value.into();
    v
}

/// A row that opens `choices` (`sleep_menu`, `quality_menu`) as a sheet of their own under
/// `title`, with what's set now under it: a phone has no submenus.
fn opens(choices: Value, title: &str, now: &str) -> Value {
    json!({ "type": "Items", "items": choices, "head": { "title": title, "sub": now } })
}

/// One of a sheet's choices, ticked when it's the one set: a player command.
fn choice(label: &str, on: bool, cmd: Value) -> Value {
    json!({ "glyph": on.then_some("CHECK"), "label": label, "act": { "type": "Player", "cmd": cmd }, "choice": true })
}

fn minutes(m: u64) -> String {
    crate::tr!("player-sleep-minutes", minutes = m)
}

/// What the sleep timer is at (`sleep_row`): off, the minutes left, or the song's end.
fn sleep_left(sleep: Option<Sleep>) -> String {
    match sleep {
        None => crate::tr!("player-sleep-off").to_owned(),
        Some(Sleep::SongEnd) => crate::tr!("player-sleep-song-end").to_owned(),
        Some(Sleep::At(at)) => minutes(at.saturating_duration_since(std::time::Instant::now()).as_secs().div_ceil(60)),
    }
}

impl Content {
    pub(crate) fn player_menu(&self, play: &Play) -> Value {
        let pending = self.pending_unlikes();
        let (heard, index, liked, video, jam, guest, sleep, looping) = play.read(|p| {
            let liked = [p.playing_as(), p.current()].into_iter().flatten().any(|t| self.song_ratings.is_liked(&t.id, &self.liked) && !pending.contains(&t.id));
            (p.playing_as().or_else(|| p.current()).cloned(), p.queue.index, liked, p.shown_video().is_some(), p.jam.active(), p.jam.guest(), p.sleep, p.ab_loop().is_some())
        });
        let Some(heard) = heard else { return Value::Array(Vec::new()) };
        let remove = self.remove_act(None, index, play);
        let Value::Array(mut items) = self.song_menu(&heard, None, None, remove) else { return Value::Array(Vec::new()) };
        // Its like is for what's heard, as the player's thumb.
        if let Some(first) = items.first_mut() {
            *first = item(Some("HEART"), if liked { crate::tr!("ui-unlike") } else { crate::tr!("ui-like-song") }, json!({ "type": "Like", "track": heard, "like": !liked }));
        }
        // A video's quality while one shows (`quality_rows`).
        if video {
            let at = format!("{}p", crate::play::video_quality());
            let title = crate::tr!("settings-video-quality");
            items.push(valued("SETTINGS", title, &at, opens(quality_menu(), title, &at)));
        }
        // Not in a jam: pausing would pause everyone in it.
        if !jam {
            let left = sleep_left(sleep);
            let title = crate::tr!("player-sleep-timer");
            items.push(valued("HISTORY", title, &left, opens(sleep_menu(sleep), title, &left)));
        }
        // The player bar's speed button, there while Settings › Playback has it on, with
        // what's off normal as its tooltip has it.
        if crate::settings::flag("tempo", false) {
            let (title, act) = (crate::tr!("settings-playback-speed"), json!({ "type": "Tempo" }));
            let parts = crate::settings::tempo_parts();
            items.push(if parts.is_empty() { item(Some("SLIDERS_HORIZONTAL"), title, act) } else { valued("SLIDERS_HORIZONTAL", title, &parts.join(" · "), act) });
        }
        if looping && !guest {
            items.push(item(Some("X"), crate::tr!("ui-loop-stop"), json!({ "type": "Player", "cmd": { "type": "LoopClear" } })));
        }
        Value::Array(items)
    }
}

/// The sleep timer's choices (`sleep_row`): off, 15 to 60 minutes, or the song's end.
fn sleep_menu(sleep: Option<Sleep>) -> Value {
    let mut rows = vec![choice(crate::tr!("player-sleep-off"), sleep.is_none(), json!({ "type": "Sleep" }))];
    for m in [15, 30, 45, 60] {
        rows.push(choice(&minutes(m), false, json!({ "type": "Sleep", "minutes": m })));
    }
    rows.push(choice(crate::tr!("player-sleep-song-end"), sleep == Some(Sleep::SongEnd), json!({ "type": "Sleep", "songEnd": true })));
    Value::Array(rows)
}

/// The video's qualities (`quality_rows`), as full screen's menu has them.
fn quality_menu() -> Value {
    let at = crate::play::video_quality();
    crate::video::QUALITIES.iter().map(|&h| choice(&format!("{h}p"), h == at, json!({ "type": "VideoQuality", "height": h }))).collect()
}

/// A long press on Now playing's seek line (`ab_loop::loop_menu`): a loop from or to the
/// point `secs` held, and stopping one that's set. Nothing for a jam's guests, whose
/// playback is the host's.
pub(crate) fn loop_menu(play: &Play, secs: f64) -> Value {
    let (guest, looping) = play.read(|p| (p.jam.guest(), p.ab_loop().is_some()));
    if guest {
        return Value::Array(Vec::new());
    }
    let cmd = |kind: &str| json!({ "type": "Player", "cmd": { "type": kind, "secs": secs } });
    let mut rows = vec![item(Some("REPEAT"), crate::tr!("ui-loop-start"), cmd("LoopStart")), item(Some("REPEAT"), crate::tr!("ui-loop-end"), cmd("LoopEnd"))];
    if looping {
        rows.push(item(Some("X"), crate::tr!("ui-loop-stop"), cmd("LoopClear")));
    }
    Value::Array(rows)
}
