//! "Play on" (`pages::play_on_menu`): where the music plays, this phone or speakers on the
//! network (AirPlay, Chromecast), with Settings › Sound › Find speakers on your network.
//! A phone has one way out of its own, so there's no list of sound cards: "This phone" is
//! the desktop's "Windows default".

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::audio::{AudioCmd, AudioHandle, RemoteState};
use crate::destination::{self, Destination};
use crate::settings::{flag, get, put, put_flag};
use crate::theme::icon;
use crate::tr;

/// Lucide's smartphone (ISC), as path data in its 24-unit box: the font hasn't got it.
const SMARTPHONE: &str = "M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2zM12 18h.01";

/// How long after it's opened (or the search turned on) the menu says it's looking.
const LOOKING: Duration = Duration::from_secs(8);

struct State {
    /// What's picked (`output_device`), and its name when picked (`output_device_name`),
    /// for while it isn't found.
    to: Destination,
    name: String,
    /// When speakers began to be looked for, to say so for a while: they answer in seconds.
    since: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = STATE.lock().unwrap();
    let s = s.get_or_insert_with(|| State {
        to: Destination::parse(&get("output_device").unwrap_or_default()),
        name: get("output_device_name").unwrap_or_default(),
        since: None,
    });
    f(s)
}

/// Settings › Sound › Find speakers on your network.
pub(crate) fn local_network() -> bool {
    flag("local_network", false)
}

/// Where to play as the core starts, with looking for speakers allowed or not, as the
/// desktop's window opens.
pub(crate) fn at_start() -> Destination {
    let on = local_network();
    destination::set_allowed(on);
    hold_multicast(on);
    with(|s| s.to.clone())
}

/// Applies Find speakers on your network (`set_local_network`): on, speakers are looked
/// for; off, they're forgotten, and ones playing hand the music back to this phone.
pub(crate) fn set_local_network(on: bool, audio: &AudioHandle) {
    put_flag("local_network", on);
    destination::set_allowed(on);
    hold_multicast(on);
    if on {
        destination::discover();
        with(|s| s.since = Some(Instant::now()));
    } else if with(|s| s.to.is_remote()) {
        pick(Destination::default(), String::new(), audio);
    }
}

/// Plays there from now on (`play_on_menu`'s pick), kept for next time.
fn pick(to: Destination, name: String, audio: &AudioHandle) {
    audio.send(AudioCmd::SetDestination(to.clone()));
    put("output_device", to.key());
    put("output_device_name", name.clone());
    with(|s| {
        s.to = to;
        s.name = name;
    });
}

/// Picks this phone (`id` empty) or the network speaker `id`, from the menu.
pub(crate) fn pick_id(id: &str, audio: &AudioHandle) {
    if id.is_empty() {
        return pick(Destination::default(), String::new(), audio);
    }
    if let Some(r) = destination::receivers().into_iter().find(|r| r.id == id) {
        pick(Destination::speaker(&r), r.name.clone(), audio);
    }
}

/// Where the music plays, by name (`destination_label`): the speakers', saying so if
/// they're not there. Speakers are found in the background, so this is read afresh.
pub(crate) fn label() -> String {
    with(|s| match &s.to {
        Destination::Local(_) => tr!("settings-this-phone").to_owned(),
        Destination::Remote { members, .. } => match destination::find_all(members) {
            Some(found) => found.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", "),
            None => {
                let name = if s.name.is_empty() { "?" } else { s.name.as_str() };
                tr!("settings-not-connected", name = name)
            }
        },
    })
}

/// Now playing's "Play on" button (the player bar's on the desktop): the speakers' kind,
/// its name saying which, lit only while the music goes (or is on its way) to them. Not
/// found yet, or let go of while nothing plays, they're only what's picked.
pub(crate) fn button(audio: &AudioHandle) -> Value {
    let Some(kind) = with(|s| s.to.kind()) else {
        return json!({ "glyph": icon::CAST.to_string(), "lit": false, "label": tr!("settings-output-device") });
    };
    let to = label();
    let to = to.as_str();
    let (lit, text) = match audio.remote_state() {
        RemoteState::Connecting => (true, tr!("settings-connecting-to", name = to)),
        RemoteState::Playing => (true, tr!("settings-playing-on", name = to)),
        RemoteState::Failed(_) => (false, tr!("settings-couldnt-play-on-android", name = to)),
        RemoteState::Idle => (false, tr!("settings-play-on-picked", name = to)),
    };
    json!({ "glyph": kind.icon().to_string(), "lit": lit, "label": text })
}

/// The menu (`play_on_menu`), as JSON: this phone, then speakers on the network with the
/// switch that looks for them. `opened`, it's just been opened: speakers are looked for
/// again, so ones that just came on turn up.
pub(crate) fn view(opened: bool, audio: &AudioHandle) -> Value {
    let on = local_network();
    if opened && on {
        destination::discover();
        with(|s| s.since = Some(Instant::now()));
    }
    let to = with(|s| s.to.clone());
    let phone = json!({ "label": tr!("settings-this-phone"), "path": SMARTPHONE, "picked": !to.is_remote() });
    let switch = json!({ "label": tr!("settings-local-network"), "glyph": icon::AIRPLAY.to_string(), "on": on });
    let mut out = json!({ "phone": phone, "network": tr!("settings-on-your-network"), "switch": switch, "speakers": [], "note": null });
    if !on {
        return out;
    }
    let found = destination::receivers();
    let state = audio.remote_state();
    let speakers: Vec<Value> = found
        .iter()
        .map(|r| {
            let picked = to.has(&r.id);
            let kind = r.best();
            json!({
                "id": r.id,
                "name": r.name,
                "kind": kind.label(),
                "glyph": kind.icon().to_string(),
                "picked": picked,
                "connecting": picked && state == RemoteState::Connecting,
                "failed": match &state {
                    RemoteState::Failed(why) if picked => Some(why.as_str()),
                    _ => None,
                },
            })
        })
        .collect();
    // Looking, for `LOOKING` after it's opened; then nothing, or that there's none.
    let looking = with(|s| s.since).is_some_and(|t| t.elapsed() < LOOKING);
    let note = match (looking, found.is_empty()) {
        (true, true) => Some(tr!("settings-airplay-searching")),
        (true, false) => Some(tr!("settings-speakers-searching-more")),
        (false, true) => Some(tr!("settings-speakers-none")),
        (false, false) => None,
    };
    out["speakers"] = json!(speakers);
    out["note"] = note.map_or(Value::Null, |text| json!({ "text": text, "looking": looking }));
    out
}

/// Android drops multicast packets meant for other apps unless one holds this lock, and
/// speakers answer the search by multicast: held while they're looked for.
#[cfg(target_os = "android")]
fn hold_multicast(on: bool) {
    if let Err(e) = crate::android_context::multicast_lock(on) {
        log::warn!("multicast lock: {e}");
    }
}

#[cfg(not(target_os = "android"))]
fn hold_multicast(_: bool) {}
