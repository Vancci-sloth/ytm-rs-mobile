//! When a play is told to Last.fm and ListenBrainz: "now playing" as it starts, and a
//! scrobble once it has played half its length or 4 minutes (songs under 30 s don't
//! count). Looked at often (each frame on the desktop), for both apps.

use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::audio::AudioStatus;
use crate::backend::Backend;
use crate::player::Player;

#[derive(Default)]
pub struct Scrobbling {
    /// The play last told about (its generation), and whether it's been scrobbled.
    at: Option<(u64, bool)>,
}

impl Scrobbling {
    /// Forget the play told about: the next one is told again (an account connected
    /// while nothing else listened, or the last one disconnected).
    pub fn reset(&mut self) {
        self.at = None;
    }

    /// Play `from` goes on as play `to` (`Effect::PlayContinues`): it's the same play.
    pub fn play_continues(&mut self, from: u64, to: u64) {
        if let Some((g, _)) = &mut self.at
            && *g == from
        {
            *g = to;
        }
    }

    /// Tell what's heard as it starts, and scrobble it once it's due, to the services
    /// connected.
    pub fn sync(&mut self, player: &Player, status: &AudioStatus, backend: &Backend, lastfm: bool, listenbrainz: bool) {
        if !lastfm && !listenbrainz {
            return;
        }
        // A song's music video picked on its switch is still that song.
        let Some(t) = player.heard_song().filter(|_| player.playing() && !player.buffering) else { return };
        // A song with no artist to name isn't told about.
        if t.artists.first().is_none_or(|a| a.name.is_empty()) {
            return;
        }
        let pos = status.position();
        let dur = Duration::from_millis(status.duration_ms.load(Ordering::Relaxed));
        let due = dur >= Duration::from_secs(30) && pos >= (dur / 2).min(Duration::from_secs(240));
        let starts = self.at.is_none_or(|(g, _)| g != player.generation);
        // Most frames there's nothing to tell: what's sent is made only when it's sent.
        if !starts && !(due && self.at.is_some_and(|(_, done)| !done)) {
            return;
        }
        let now = crate::unix_secs() as i64;
        let play = crate::lastfm::Scrobble {
            artist: t.artists.first().map(|a| a.name.clone()).unwrap_or_default(),
            track: t.title.clone(),
            album: t.album.as_ref().map(|a| a.name.clone()),
            duration: (!dur.is_zero()).then_some(dur.as_secs() as u32),
            // When it started, in real time.
            timestamp: now - (pos.as_secs_f64() / status.speed() as f64) as i64,
        };
        let listen = crate::listenbrainz::Listen {
            artist: t.artist_line(),
            track: play.track.clone(),
            album: play.album.clone(),
            duration: play.duration,
            timestamp: play.timestamp,
            video_id: t.id.clone(),
        };
        let http = backend.http();
        if starts {
            // A play that starts past the mark (last session's song picked up, a long track
            // where it was left) was counted when it got there before.
            self.at = Some((player.generation, due));
            if lastfm {
                backend.spawn(crate::lastfm::now_playing(&http, &play));
            }
            if listenbrainz {
                backend.spawn(crate::listenbrainz::now_playing(&http, &listen));
            }
            return;
        }
        if due && self.at.is_some_and(|(_, done)| !done) {
            self.at = Some((player.generation, true));
            if lastfm {
                backend.spawn(crate::lastfm::scrobble(&http, play));
            }
            if listenbrainz {
                backend.spawn(crate::listenbrainz::listen(&http, listen));
            }
        }
    }
}
