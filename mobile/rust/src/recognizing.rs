//! Recognize song as the desktop's `ui/recognize.rs` runs it: the card above the player
//! bar while it listens, here through the microphone, and for a while with what Shazam
//! heard. Our own playback pauses meanwhile (not in a Listen together room, where that
//! would pause everyone), and when it did, what it found plays instead; the search for it
//! opens either way.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::api::{Event, emit};
use crate::audio::{AudioCmd, AudioHandle};
use crate::model::Track;
use crate::play::Play;
use crate::recognize::{Phase, Problem, Recognizer};

/// Our own pause fading out, and the speaker's delay: not worth recording.
const PAUSE_SETTLES: Duration = Duration::from_millis(400);
/// How long an answer stays up.
const HOLD: Duration = Duration::from_secs(8);
/// After Play or Add to playlist: up this long, then it fades (the app's fade).
const ACTED_HOLD: Duration = Duration::from_millis(3400);

pub(crate) struct Recognizing {
    recognize: Arc<Recognizer>,
    local: Mutex<Local>,
}

#[derive(Default)]
struct Local {
    /// Our playback, paused to listen past it.
    paused: Option<Paused>,
    /// When the answer came.
    answered: Option<Instant>,
    /// When Play or Add to playlist was tapped: it goes a little later.
    acted: Option<Instant>,
    /// What the app was last told (`view`).
    told: String,
}

struct Paused {
    id: String,
    /// The player has stopped: from then on, playing again is the listener's doing.
    settled: bool,
}

/// What `tick` leaves for the frame: a search to open.
pub(crate) struct Go(pub String);

impl Recognizing {
    pub(crate) fn new() -> Self {
        Self { recognize: Recognizer::new(), local: Mutex::default() }
    }

    /// It's listening, asking or answering, or a song of ours waits for it to be over.
    pub(crate) fn under_way(&self) -> bool {
        self.recognize.phase().is_some() || self.local.lock().unwrap().paused.is_some()
    }

    /// The headphones button: starts listening, or stops what's under way.
    pub(crate) fn toggle(&self, play: &Play, backend: &crate::backend::Backend, audio: &AudioHandle) {
        if self.recognize.busy() {
            self.recognize.close();
        } else {
            self.start(play, backend, audio);
        }
        self.tell(play);
    }

    fn start(&self, play: &Play, backend: &crate::backend::Backend, audio: &AudioHandle) {
        let (current, playing) = play.current_playing();
        let mut l = self.local.lock().unwrap();
        // Canceled and started again before a tick went by: still ours, paused.
        let kept = l.paused.take().filter(|p| current.as_deref() == Some(p.id.as_str()));
        let pause = kept.is_none() && playing && !play.jam_active();
        let settling = pause || kept.as_ref().is_some_and(|p| !p.settled);
        let told = std::mem::take(&mut l.told);
        *l = Local { paused: kept, told, ..Default::default() };
        let skip = if settling { PAUSE_SETTLES } else { Duration::ZERO };
        if !self.recognize.start(backend, skip) {
            return;
        }
        if let Some(id) = current.filter(|_| pause) {
            l.paused = Some(Paused { id, settled: false });
            audio.send(AudioCmd::Pause);
        }
    }

    /// The card's buttons: Play (`Some`, the song to play), Add to playlist and close.
    pub(crate) fn act(&self, kind: &str, play: &Play) -> Option<Track> {
        let track = match self.recognize.phase() {
            Some(Phase::Found(t)) => Some(*t),
            _ => None,
        };
        match kind {
            "Close" => self.recognize.close(),
            "Play" | "Playlist" if track.is_some() => {
                let mut l = self.local.lock().unwrap();
                l.acted.get_or_insert_with(Instant::now);
            }
            _ => {}
        }
        self.tell(play);
        track
    }

    /// What the events loop does every tick: takes the answer, and puts it away once it
    /// has been up long enough.
    pub(crate) fn tick(&self, play: &Play, audio: &AudioHandle) -> Option<Go> {
        let go = self.follow(play, audio);
        self.tell(play);
        go
    }

    fn follow(&self, play: &Play, audio: &AudioHandle) -> Option<Go> {
        let (current, playing) = play.current_playing();
        let mut guard = self.local.lock().unwrap();
        let l = &mut *guard;
        let Some(phase) = self.recognize.phase() else {
            // Canceled while listening: our song again, if still paused as we left it (or
            // the pause isn't through yet: this comes after it).
            if l.paused.take().is_some_and(|p| current.as_deref() == Some(p.id.as_str()) && (!p.settled || !playing)) {
                audio.send(AudioCmd::Resume);
            }
            (l.answered, l.acted) = (None, None);
            return None;
        };
        // Another song, or ours again once the pause has settled: the listener's doing.
        let changed = l.paused.as_ref().is_some_and(|p| current.as_deref() != Some(p.id.as_str()));
        if let Some(p) = &mut l.paused {
            if changed || (p.settled && playing) {
                l.paused = None;
            } else if !playing {
                p.settled = true;
            }
        }
        match l.answered {
            _ if matches!(phase, Phase::Listening { .. } | Phase::Identifying) => None,
            None => {
                l.answered = Some(Instant::now());
                let ours = l.paused.take().is_some() && !play.jam_active();
                Some(self.answer(phase, ours, play, audio))
            }
            Some(_) if l.acted.is_some_and(|at| at.elapsed() > ACTED_HOLD) => {
                self.recognize.close();
                None
            }
            Some(at) if l.acted.is_none() && at.elapsed() > HOLD => {
                self.recognize.close();
                None
            }
            Some(_) => None,
        }
    }

    /// What it found plays, if it paused ours (and no room started meanwhile); else ours
    /// plays again. A guess doesn't play: the card shows what Shazam named, with a search
    /// for it. The search opens either way; nothing to search for without an answer.
    fn answer(&self, phase: Phase, ours: bool, play: &Play, audio: &AudioHandle) -> Go {
        let (search, found) = match phase {
            Phase::Found(t) => {
                let search = format!("{} {}", t.title, t.artist_line());
                // Explicit ones hidden: it wouldn't play, so ours does.
                (Some(search), Some(t).filter(|t| !(play.hide_explicit() && t.explicit)))
            }
            Phase::Unsure(h) => (Some(format!("{} {}", h.title, h.artist)), None),
            _ => (None, None),
        };
        match found {
            Some(t) if ours => {
                if let Err(e) = play.command(&json!({ "type": "PlayList", "tracks": [*t], "start": 0 }).to_string()) {
                    log::warn!("recognize: {e:#}");
                }
            }
            _ if ours => audio.send(AudioCmd::Resume),
            _ => {}
        }
        Go(search.unwrap_or_default())
    }

    /// What it hears now, 0 to 1 from low to high, for the card's meter.
    pub(crate) fn bars(&self) -> Vec<f32> {
        self.recognize.bars().to_vec()
    }

    /// Tells the app how the card stands, when that changed.
    fn tell(&self, play: &Play) {
        let view = self.view(play).to_string();
        let mut l = self.local.lock().unwrap();
        if l.told != view {
            l.told.clone_from(&view);
            drop(l);
            emit(Event::Player { json: json!({ "type": "Recognize", "card": serde_json::from_str::<Value>(&view).unwrap_or(Value::Null) }).to_string() });
        }
    }

    /// The card: null when there's none.
    fn view(&self, play: &Play) -> Value {
        let Some(phase) = self.recognize.phase() else { return Value::Null };
        let track = match &phase {
            Phase::Found(t) => Some((**t).clone()),
            _ => None,
        };
        let (title, line): (String, String) = match (&phase, &track) {
            // What Play and Add to playlist would take, not what Shazam named.
            (_, Some(t)) => (t.title.clone(), t.artist_line()),
            (Phase::Unsure(h), _) => (h.title.clone(), h.artist.clone()),
            (Phase::Listening { hearing: false }, _) => (crate::tr!("recognize-waiting").into(), crate::tr!("recognize-waiting-line-phone").into()),
            (Phase::Listening { hearing: true }, _) => (crate::tr!("recognize-listening").into(), crate::tr!("recognize-listening-line").into()),
            (Phase::Identifying, _) => (crate::tr!("recognize-identifying").into(), crate::tr!("recognize-identifying-line").into()),
            (Phase::Failed(p), _) => (crate::tr!("recognize-failed").into(), problem(p)),
            _ => (crate::tr!("recognize-no-match").into(), crate::tr!("recognize-no-match-line").into()),
        };
        // Rings out from the badge, this many a second, while it hears something.
        let pulse = match phase {
            Phase::Listening { hearing: true } => Some(1.1),
            Phase::Identifying => Some(1.8),
            _ => None,
        };
        json!({
            "title": title,
            "line": line,
            "pulse": pulse,
            "failed": matches!(phase, Phase::Failed(_) | Phase::NoMatch),
            "busy": matches!(phase, Phase::Listening { .. } | Phase::Identifying),
            // It's the song in the player: no Play.
            "played": track.as_ref().is_some_and(|t| play.plays(&t.id)),
            // Explicit ones hidden: it wouldn't play.
            "playable": track.as_ref().is_some_and(|t| !(play.hide_explicit() && t.explicit)),
            "acted": self.local.lock().unwrap().acted.is_some(),
            "track": track,
        })
    }
}

/// What went wrong, as a phone has it: the microphone, not the computer's sound output.
fn problem(p: &Problem) -> String {
    match p {
        Problem::Unsupported => crate::tr!("recognize-unsupported-phone").into(),
        Problem::NoDevice | Problem::HeadsetOutput => crate::tr!("recognize-no-microphone").into(),
        Problem::NothingPlaying => crate::tr!("recognize-nothing-heard").into(),
        Problem::DeviceChanged => crate::tr!("recognize-microphone-stopped").into(),
        Problem::Offline => crate::tr!("recognize-offline").into(),
        Problem::NoAnswer => crate::tr!("recognize-no-answer").into(),
        Problem::RateLimited(until) => crate::tr!("recognize-rate-limited", secs = until.saturating_duration_since(Instant::now()).as_secs().max(1)),
    }
}

/// The app was told no for the microphone.
pub(crate) fn denied() {
    emit(Event::Player { json: json!({ "type": "Toast", "text": crate::tr!("recognize-microphone-denied") }).to_string() });
}
