//! A YouTube Music or YouTube link in the search box (the desktop's `shell::link_row`,
//! `actions::open_link` and their answers in `responses`): in place of suggestions, what
//! picking it does, a song's link showing its song; picked, its page opens or it plays,
//! from the time in it.

use std::time::Duration;

use serde_json::{Value, json};

use super::{Content, Outcome};
use crate::backend::{LinkTo, LinkUse, Req};
use crate::link::Link;
use crate::model::{Card, Target, Track};
use crate::nav::Page;
use crate::play::Play;

#[derive(Default)]
pub(super) struct State {
    /// The link last opened, waiting for YouTube Music to say what it is: only its answer is taken.
    pending: Option<Link>,
    /// The song behind the link in the box, or why it isn't shown.
    preview: Option<(Link, Result<Track, String>)>,
    /// Taps on unlinked artist credits so far, to number each one's lookup (`App::link_asks`).
    asks: u64,
}

impl Content {
    /// The box holds `q`: a song's link is looked up to show its song (`responses::tick`).
    pub(super) fn link_typed(&mut self, q: &str) {
        if let Some(link) = crate::link::parse(q)
            && matches!(link, Link::Song { .. })
            && self.link.preview.as_ref().is_none_or(|(l, song)| *l != link || song.is_err())
        {
            self.backend.request(Req::Link { link, to: LinkUse::Preview });
        }
    }

    /// In place of suggestions, the row for the link in `text` (`shell::link_row`):
    /// `{icon, label, line}`, or `{card, line}` once its song is known.
    pub(super) fn link_view(&self, text: &str, hide_explicit: bool) -> Option<Value> {
        let link = crate::link::parse(text.trim())?;
        let preview = self.link.preview.as_ref().filter(|(l, _)| *l == link).map(|(_, song)| song.as_ref());
        if let Some(Ok(t)) = preview
            && !(hide_explicit && t.explicit)
        {
            let card = Card { title: t.title.clone(), subtitle: String::new(), thumbs: t.thumbs.clone(), target: Target::Song(t.clone()), round: false, links: Vec::new(), album: None };
            return Some(json!({ "card": card, "line": t.artist_line() }));
        }
        let (icon, label) = match &link {
            Link::Song { .. } | Link::Page(Target::Song(_)) => ("MUSIC", crate::tr!("link-play-song")),
            Link::Page(Target::Album(_)) => ("DISC_3", crate::tr!("link-open-album")),
            Link::Page(Target::Playlist(_)) => ("LIST_MUSIC", crate::tr!("link-open-playlist")),
            Link::Page(Target::Artist(_)) => ("USER", crate::tr!("link-open-artist")),
            // Only an album row makes these.
            Link::SongArtist { .. } => ("USER", crate::tr!("link-open-artist")),
            Link::Resolve(_) => ("LINK", crate::tr!("link-open")),
            Link::Jam(_) => ("USERS", crate::tr!("nav-listen-together")),
        };
        // Why a song's isn't shown, under it.
        let line = preview.and_then(Result::err).filter(|_| matches!(link, Link::Song { .. }));
        Some(json!({ "icon": icon, "label": label, "line": line }))
    }

    /// The link in `text` picked (`actions::open_link`).
    pub(super) fn open_link(&mut self, text: &str, play: &Play, out: &mut Outcome) -> anyhow::Result<()> {
        let Some(link) = crate::link::parse(text.trim()) else { return Ok(()) };
        let known = self.link.preview.take().filter(|(l, _)| *l == link).and_then(|(_, song)| song.ok());
        // The newest link is the one that's wanted.
        self.link.pending = None;
        match (&link, known) {
            (Link::Page(target), _) => return self.open_target(target.clone(), play, out),
            (Link::Jam(code), _) => {
                self.open_jam(code, play, out);
                return Ok(());
            }
            (Link::Song { list: None, .. }, Some(t)) => return self.play_from_link(&link, play, |c| c.play_linked(t, play, out)),
            (Link::Song { list, .. }, _) => {
                // A whole playlist takes a moment.
                if list.is_some() {
                    super::toast(crate::tr!("status-starting-playback"));
                }
                self.play_pending = None;
            }
            (Link::Resolve(_) | Link::SongArtist { .. }, _) => {}
        }
        self.link.pending = Some(link.clone());
        self.backend.request(Req::Link { link, to: LinkUse::Open });
        Ok(())
    }

    /// An album row's artist credited without a profile, tapped (`widgets::artist_text`):
    /// its profile is looked up from the row's song, and opens once found.
    pub(super) fn open_song_artist(&mut self, video_id: &str, name: &str) {
        let link = Link::SongArtist { video_id: video_id.to_owned(), name: name.to_owned(), ask: 0 };
        // Asked once while it's looked up; another tap later is a new ask.
        let Some(link) = crate::link::ask_song_artist(self.link.pending.as_ref(), link, &mut self.link.asks) else { return };
        self.link.pending = Some(link.clone());
        self.backend.request(Req::Link { link, to: LinkUse::Open });
    }

    /// Another page shown (`App::go`): a page still looked up from a link isn't the newest
    /// place to go any more.
    pub(super) fn link_page_left(&mut self) {
        self.link.pending.take_if(|l| matches!(l, Link::Resolve(_) | Link::SongArtist { .. }));
    }

    /// What YouTube Music said a link is (`responses`, `Resp::Link`): a page it leads to opens.
    pub(super) fn on_link(&mut self, link: Link, to: LinkUse, found: Result<LinkTo, String>, play: &Play) -> anyhow::Result<()> {
        let mut out = Outcome::default();
        let done = self.link_found(link, to, found, play, &mut out);
        if out.go.is_some() {
            self.go = out.go;
        }
        done
    }

    fn link_found(&mut self, link: Link, to: LinkUse, found: Result<LinkTo, String>, play: &Play, out: &mut Outcome) -> anyhow::Result<()> {
        match (to, found) {
            (LinkUse::Preview, found) => {
                if crate::link::parse(self.suggest_text()).as_ref() == Some(&link) {
                    self.link.preview = match found {
                        Ok(LinkTo::Song(t)) => Some((link, Ok(t))),
                        Ok(_) => None,
                        Err(e) => Some((link, Err(crate::api::without_urls(e)))),
                    };
                    self.changed();
                }
            }
            // Never asked for here: a phone has no Shift+Enter.
            (LinkUse::Queue, _) => {}
            (_, found) => {
                // Unless something else was asked for meanwhile.
                if self.link.pending.take_if(|l| *l == link).is_none() {
                    return Ok(());
                }
                match found {
                    Err(e) => self.toast(e),
                    Ok(LinkTo::Page(target)) => self.open_target(target, play, out)?,
                    Ok(LinkTo::Song(t)) => self.play_from_link(&link, play, |c| c.play_linked(t, play, out))?,
                    // Someone else's jam takes just the song.
                    Ok(LinkTo::InList(_, mut tracks, i)) if play.jam_guest() => self.play_linked(tracks.swap_remove(i), play, out)?,
                    Ok(LinkTo::InList(source, tracks, i)) => self.play_from_link(&link, play, |_| {
                        play.set_source(Some(source));
                        play.with(|p| p.play_list(tracks, i));
                        Ok(())
                    })?,
                }
            }
        }
        Ok(())
    }

    /// A play of something else asked for: a song's link still being looked up is dropped
    /// (`playback::drop_pending_play`).
    pub(super) fn drop_link_play(&mut self) {
        self.link.pending.take_if(|l| matches!(l, Link::Song { .. }));
    }

    /// Signed in or out: what was looked up was the last account's.
    pub(super) fn link_reset(&mut self) {
        self.link = State::default();
    }

    /// A jam's link: Listen together, its code typed in (`jam::open_link`).
    fn open_jam(&mut self, code: &str, play: &Play, out: &mut Outcome) {
        out.go = Some(Page::Jam);
        let normalized = crate::jam::normalize_code(code);
        let joined = play.with_room(|_, s| {
            if normalized.is_some() && s.conn.as_ref().map(|c| Some(&c.code)) == Some(normalized.as_ref()) {
                return None;
            }
            s.code_input = normalized.clone().unwrap_or_else(|| code.to_owned());
            s.error = None;
            Some(s.conn.is_some())
        });
        if joined == Some(true) {
            self.toast(crate::tr!("jam-leave-before-joining"));
        }
    }

    /// Play what `link` led to with `play_it`, its song starting where the link says (#597).
    fn play_from_link(&mut self, link: &Link, play: &Play, play_it: impl FnOnce(&mut Self) -> anyhow::Result<()>) -> anyhow::Result<()> {
        // Someone else's jam plays at the host's position.
        if let Link::Song { id, start: Some(s), .. } = link
            && !play.jam_guest()
        {
            play.with(|p| {
                p.link_start = Some((id.clone(), Duration::from_secs((*s).into())));
                // Last session's song, not loaded yet: it starts there, not where it was left.
                if p.resume_at.is_some() {
                    seek_to_link_start(p);
                }
            });
        }
        let done = play_it(self);
        // Not started over, as it was on already: it goes there instead.
        play.with(|p| {
            seek_to_link_start(p);
            p.link_start = None;
        });
        done
    }

    /// A link's song: it plays as a song tapped does, and a paused one goes on (`actions::play_linked`).
    fn play_linked(&mut self, t: Track, play: &Play, out: &mut Outcome) -> anyhow::Result<()> {
        let hidden = play.hide_explicit() && t.explicit;
        let paused = !hidden && !play.jam_guest() && play.with(|p| !p.playing() && playing_song(p, &t.id));
        self.play_pending = None;
        self.drop_link_play();
        self.open_target(Target::Song(t), play, out)?;
        if paused {
            play.with(|p| p.toggle());
        }
        Ok(())
    }

    fn open_target(&mut self, target: Target, play: &Play, out: &mut Outcome) -> anyhow::Result<()> {
        self.act_value(json!({ "type": "Open", "target": target }), play, out)
    }

    /// An act from here, as the app would send it; where it goes is this one's.
    fn act_value(&mut self, v: Value, play: &Play, out: &mut Outcome) -> anyhow::Result<()> {
        let o = self.act(&v.to_string(), play)?;
        if o.go.is_some() {
            out.go = o.go;
        }
        Ok(())
    }
}

/// The song playing is `id`, as listed or standing in for it (`playback::playing_song`).
fn playing_song(p: &crate::player::Player, id: &str) -> bool {
    p.current_id() == Some(id) || p.playing_as().is_some_and(|t| t.id == id)
}

/// The song a link named is on: it goes to the link's time (`actions::seek_to_link_start`).
fn seek_to_link_start(p: &mut crate::player::Player) {
    if let Some((id, _)) = &p.link_start
        && playing_song(p, id)
    {
        let (id, length) = (id.clone(), p.playing_track().and_then(|t| t.duration));
        if let Some(at) = p.link_start(&id, length) {
            p.seek_to(at);
        }
    }
}
