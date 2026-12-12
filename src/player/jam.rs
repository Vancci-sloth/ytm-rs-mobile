//! Listen together, as far as the player goes: the room (`Session`), the host sending
//! its playback to it, guests following the host and asking it for what they'd change,
//! and the order the host keeps the queue in. The connection is `crate::jam`; the page
//! that shows the room is the interface's. The desktop window and the Android app both
//! keep a `Session` beside their player and go through the calls here.

use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::queue::Entry;
use super::{Effect, Player};
use crate::audio::AudioCmd;
use crate::jam::{Cmd, Event, GuestCap, Jam as Conn, Member, QueueEntry, RoomState, Tick};
use crate::model::Track;

/// Guests further than this from the host jump to where the host is.
const MAX_DRIFT: Duration = Duration::from_millis(350);
/// The host re-sends its position this often while playing, so drift gets corrected.
const TICK_EVERY: Duration = Duration::from_secs(15);
/// Songs before / after the current one sent to guests (liked-songs queues are huge).
const BEFORE: usize = 20;
const AFTER: usize = 100;

/// How the host keeps the jam's queue in order (#510).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// As songs come in: people's after the current song, ahead of autoplay's.
    #[default]
    Added,
    /// People's songs take turns, and new ones join the turns as they come in.
    ByListener,
}

#[derive(Default)]
pub struct Session {
    pub conn: Option<Conn>,
    /// We started the room (until the server says who the host is).
    pub created: bool,
    pub welcomed: bool,
    pub reconnecting: bool,
    pub you: String,
    pub host: String,
    pub control: bool,
    /// Guests may add songs.
    pub queue: bool,
    /// Songs one guest may have waiting: the host picks it, guests get it with the state.
    pub guest_waiting: GuestCap,
    pub members: Vec<Member>,
    /// Host: how the queue is kept in order.
    pub order: Order,
    /// Host: the latest Play next, which By listener leaves next.
    next: Option<String>,
    /// The code typed on the page.
    pub code_input: String,
    /// The name others see (saved); empty: the account's name.
    pub name: String,
    pub error: Option<String>,

    // host
    /// Fingerprint of the last state sent, and where playback was then.
    sent_sig: u64,
    sent: Option<(Tick, Instant)>,
    /// Index in our queue of the first song sent (guests' indexes are relative to it).
    sent_from: usize,

    // guest
    /// The host's latest position.
    last: Option<(Tick, Instant)>,
    /// The song we started for the room, and when we asked for it.
    loaded: Option<String>,
    /// The last song reported to YouTube as played, so pauses don't count it twice.
    reported: Option<String>,
    load_started: Option<Instant>,
    /// How long songs take to start here, so they're opened that far ahead.
    load_ms: u64,
    /// Steps of the YTM_JAM_SCRIPT dev hook already run.
    pub script_done: usize,
}

impl Session {
    /// No room yet; `name` is the one others will see (saved).
    pub fn named(name: String) -> Self {
        Session { name, ..Default::default() }
    }

    pub fn active(&self) -> bool {
        self.conn.is_some()
    }

    pub fn is_host(&self) -> bool {
        self.active() && if self.welcomed { self.you == self.host } else { self.created }
    }

    /// In a room someone else hosts: playback follows the host.
    pub fn guest(&self) -> bool {
        self.active() && !self.is_host()
    }

    /// A guest the host hasn't let control playback.
    pub fn guest_without_control(&self) -> bool {
        self.guest() && !self.control
    }

    /// The room's code, once it has let you in.
    pub fn code(&self) -> Option<&str> {
        self.conn.as_ref().filter(|_| self.welcomed).map(|c| c.code.as_str())
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    /// The player plays as the room has it: a guest follows the host.
    pub fn role(&self) -> super::Jam {
        super::Jam { active: self.active(), guest: self.guest() }
    }

    fn leave(&mut self) {
        // is_host() depends on conn still being present.
        let host = self.is_host();
        if let Some(c) = self.conn.take() {
            if host {
                c.end();
            }
            c.leave();
        }
    }

    /// A new session, keeping what the page holds (the typed code, the name).
    fn fresh(&mut self, created: bool) {
        let code_input = std::mem::take(&mut self.code_input);
        let name = std::mem::take(&mut self.name);
        *self = Session { created, code_input, name, queue: true, load_ms: 800, ..Default::default() };
    }

    /// Songs the host adds have their own turn even if a guest queued the same song.
    pub fn host_entry(&mut self, track: Track, next: bool) -> Entry {
        if !self.is_host() || self.you.is_empty() {
            return track.into();
        }
        let jam = QueueEntry::new(self.you.clone(), None);
        if next {
            self.next = Some(jam.id.clone());
        }
        Entry::new(track, Some(jam))
    }

    /// Host: what guests may do (control playback, add songs).
    pub fn set_control(&mut self, on: bool, queue: bool) {
        self.control = on;
        self.queue = queue;
        if let Some(c) = &self.conn {
            c.set_control(on, queue);
        }
    }
}

impl Player {
    fn sync_role(&mut self, s: &Session) {
        self.jam = s.role();
    }

    /// What the player has asked of the interface since it was last asked, with what's
    /// the room's done first (a guest's skip asked of the host, the host's queue
    /// replaced): what's left is the interface's.
    pub fn take_effects_with(&mut self, s: &mut Session) -> Vec<Effect> {
        let mut out = Vec::new();
        loop {
            let effects = self.take_effects();
            if effects.is_empty() {
                return out;
            }
            for e in effects {
                match e {
                    Effect::QueueReplaced => self.jam_queue_replaced(s),
                    Effect::QueueCameBack => self.jam_queue_came_back(s),
                    Effect::OrderAsAdded => s.order = Order::Added,
                    Effect::JamRequest(cmd) => self.jam_request(s, cmd),
                    e => out.push(e),
                }
            }
        }
    }

    /// Start a room, with `code` (a new one if none) and `name` as the name others see.
    pub fn jam_start(&mut self, s: &mut Session, code: Option<String>, name: String) {
        self.jam_leave(s);
        s.fresh(true);
        s.conn = Some(Conn::start(&self.backend, code.unwrap_or_else(crate::jam::new_code), true, name));
        self.sync_role(s);
        // Guests get the host's exact upload: a song version standing in for a music video
        // goes back to the video, from the same point.
        self.play_listed_upload();
    }

    /// Join the room `code`, as `name`.
    pub fn jam_join(&mut self, s: &mut Session, code: &str, name: String) {
        let Some(code) = crate::jam::normalize_code(code) else {
            s.error = Some(crate::tr!("jam-code-length").into());
            return;
        };
        if s.conn.as_ref().is_some_and(|c| c.code == code) {
            return;
        }
        self.jam_leave(s);
        // A guest plays at the host's position: where the track playing here was left is noted now.
        self.note_where_left();
        self.left_from = None;
        s.fresh(false);
        s.conn = Some(Conn::start(&self.backend, code, false, name));
        self.sync_role(s);
        self.play_listed_upload();
    }

    /// Leave the room (the host ends it for everyone). Playback carries on locally.
    pub fn jam_leave(&mut self, s: &mut Session) {
        let active = s.active();
        s.leave();
        s.fresh(false);
        self.sync_role(s);
        if active {
            for entry in &mut self.queue.entries {
                entry.jam = None;
            }
            self.effects.push(Effect::ForgetQueueUndo);
        }
        // A guest's queue was the host's: hidden explicit songs leave it.
        self.queue.drop_explicit();
    }

    /// Often (every frame on the desktop): handle what arrived, then (host) send changes
    /// or (guest) catch up.
    pub fn jam_tick(&mut self, s: &mut Session) {
        let Some(conn) = &s.conn else { return };
        let events: Vec<Event> = std::iter::from_fn(|| conn.try_recv()).collect();
        for e in events {
            self.jam_event(s, e);
        }
        self.sync_role(s);
        if !s.welcomed || s.reconnecting {
            return;
        }
        if s.is_host() {
            self.host_send(s);
        } else {
            self.guest_follow(s);
        }
    }

    fn jam_event(&mut self, s: &mut Session, e: Event) {
        match e {
            Event::Welcome { you, host, control, queue, members } => {
                let rejoin = s.welcomed;
                s.welcomed = true;
                s.reconnecting = false;
                s.error = None;
                s.you = you;
                s.host = host;
                s.control = control;
                s.queue = queue;
                s.members = members;
                // Send our state straight away when hosting.
                s.sent_sig = 0;
                if !rejoin && s.created {
                    self.toast(crate::tr!("jam-started"));
                } else if !rejoin {
                    self.toast(crate::tr!("jam-joined"));
                }
            }
            Event::Members { host, members } => {
                let promoted = s.you != s.host && host == s.you;
                s.host = host;
                s.members = members;
                if promoted {
                    s.sent_sig = 0;
                    // The queue is ours now: hidden explicit songs leave it.
                    self.queue.drop_explicit();
                    self.toast(crate::tr!("jam-became-host"));
                }
            }
            Event::Control { on, queue } => {
                s.control = on;
                s.queue = queue;
            }
            Event::State(state, at) => {
                if s.is_host() {
                    return;
                }
                // Kept if we become host, so the room's cap stays as it was.
                s.guest_waiting = state.guest_waiting;
                self.apply_state(s, state, at);
            }
            Event::Tick(t, at) => {
                if s.is_host() {
                    return;
                }
                s.last = Some((t, at));
                self.sync_to_host(s);
            }
            Event::Req { from, name, cmd } => {
                log::info!("jam: {name} asks {cmd:?}");
                self.host_request(s, from, name, cmd);
            }
            Event::Notice(m) => {
                log::info!("jam: {m}");
                self.toast(m);
            }
            Event::Reconnecting => s.reconnecting = true,
            Event::Closed(msg) => {
                let first = !s.welcomed;
                self.jam_leave(s);
                if first {
                    s.error = Some(msg);
                } else {
                    self.toast(msg);
                }
            }
        }
    }

    // -------------------------------------------------------------------- host

    /// The part of the queue the room sees, the playing song's position, and a signature
    /// of what would be sent: it runs often, so the state itself is only built
    /// (`host_state`) when the signature changed.
    fn host_tick(&self, s: &Session) -> (std::ops::Range<usize>, Tick, u64) {
        let index = self.queue.index.unwrap_or(0);
        let from = index.saturating_sub(BEFORE);
        let to = (index + AFTER).min(self.queue.entries.len()).max(from);
        let vid = self.current().map(|t| t.id.clone()).unwrap_or_default();
        let (pos, playing) = match self.resume_at {
            Some(at) => (at, false),
            None => (self.audio.status.position(), self.playing()),
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for entry in self.queue.entries.get(from..to).unwrap_or_default() {
            entry.track.id.hash(&mut h);
            entry.jam.hash(&mut h);
        }
        (index - from).hash(&mut h);
        vid.hash(&mut h);
        playing.hash(&mut h);
        self.generation.hash(&mut h);
        s.guest_waiting.hash(&mut h);
        (from..to, Tick { vid, pos: pos.as_millis() as u64, playing }, h.finish() | 1)
    }

    fn host_send(&mut self, s: &mut Session) {
        let (range, tick, sig) = self.host_tick(s);
        let now = Instant::now();
        let Some(conn) = &s.conn else { return };
        if sig != s.sent_sig {
            let index = self.queue.index.unwrap_or(0) - range.start;
            let state = host_state(self.queue.entries.get(range).unwrap_or_default(), index, &tick, s.guest_waiting);
            log::info!(
                "jam: sending state ({} songs, {} KB, {} at {} ms, playing {})",
                state.queue.len(),
                serde_json::to_vec(&state).map_or(0, |v| v.len() / 1024),
                state.vid,
                state.pos,
                state.playing
            );
            conn.send_state(&state);
            s.sent_sig = sig;
            s.sent_from = self.queue.index.unwrap_or(0).saturating_sub(BEFORE);
            s.sent = Some((tick, now));
            return;
        }
        // A song still loading has no real position yet: send once it plays. Its queue
        // (above) goes straight away, so guests see songs added meanwhile.
        if self.buffering {
            return;
        }
        let Some((sent, at)) = &s.sent else { return };
        // A seek: the position moved away from where it should be.
        let expected = sent.position_at(*at).as_millis() as i64;
        let jumped = (expected - tick.pos as i64).abs() > 1500;
        if jumped || (tick.playing && at.elapsed() >= TICK_EVERY) {
            log::debug!("jam: sending tick at {} ms", tick.pos);
            conn.send_tick(&tick);
            s.sent = Some((tick, now));
        }
    }

    /// The songs after the current one.
    fn upcoming(&self) -> &[Entry] {
        let start = self.queue.index.map_or(0, |i| i + 1);
        self.queue.entries.get(start..).unwrap_or_default()
    }

    fn host_request(&mut self, s: &mut Session, from: String, name: String, cmd: Cmd) {
        if !s.is_host() {
            return;
        }
        self.sync_role(s);
        if let Cmd::Add { track } | Cmd::Next { track } = &cmd {
            // The host's setting decides what the jam plays.
            if self.settings.hide_explicit && track.explicit {
                self.toast(crate::tr!("jam-explicit-skipped", name = name.as_str()));
                return;
            }
            // Their app checks this too; two adds can cross the latest state, though.
            if from != s.you
                && let Some(cap) = cap_reached(self.upcoming(), &from, s.guest_waiting)
            {
                log::info!("jam: {name} already has {cap} songs waiting");
                return;
            }
        }
        match cmd {
            Cmd::Add { track } | Cmd::Next { track } if track.id.is_empty() => {}
            Cmd::Add { track } => {
                self.toast(crate::tr!("jam-guest-added", name = name.as_str(), title = track.title.as_str()));
                let entry = Entry::new(track, Some(QueueEntry::new(from, Some(name))));
                let Some(i) = self.queue.index else {
                    self.queue.enqueue(entry);
                    self.play_current();
                    return;
                };
                // After the current song and the other songs people added, the host's too, ahead
                // of autoplay. In By listener at the end, after their other songs, for the turns
                // to place it.
                let mut at = if s.order == Order::ByListener { self.queue.entries.len() } else { i + 1 };
                while self.queue.entries.get(at).is_some_and(|e| e.jam.is_some()) {
                    at += 1;
                }
                self.queue.insert_at(at, entry);
                self.prefetch_next();
                self.jam_reorder(s);
            }
            Cmd::Next { track } => {
                self.toast(crate::tr!("jam-guest-queued-next", name = name.as_str(), title = track.title.as_str()));
                let jam = QueueEntry::new(from, Some(name));
                s.next = Some(jam.id.clone());
                if self.queue.play_next(Entry::new(track, Some(jam))) {
                    self.play_current();
                } else {
                    self.prefetch_next();
                }
                self.jam_reorder(s);
            }
            // The server only passes these on while guests may control playback.
            Cmd::Toggle => self.toggle(),
            Cmd::Skip => self.next(),
            Cmd::Prev => self.prev(),
            Cmd::Seek { pos } => self.seek_to(Duration::from_millis(pos)),
            Cmd::Jump { index } => {
                if let Some(i) = jump_target(s.sent_from, index, self.queue.entries.len()) {
                    self.queue.index = Some(i);
                    self.queue.drop_explicit();
                    self.play_current();
                }
            }
        }
    }

    /// Host: keep the queue in `order` from now on. As added keeps the order it has. By
    /// listener turns the player's Shuffle off (keeping the order), which would reshuffle
    /// the playlist's next pages and, turned off, put back the order from before.
    pub fn jam_set_order(&mut self, s: &mut Session, order: Order) {
        s.order = order;
        if order == Order::ByListener {
            self.queue.clear_shuffle();
        }
        self.jam_reorder(s);
    }

    /// Host: the songs after the current one shuffled, once, the player's Shuffle off as for
    /// By listener. New songs then go in as added (By listener would only put its turns back).
    pub fn jam_shuffle_once(&mut self, s: &mut Session) {
        let from = self.queue.index.map_or(0, |i| i + 1).min(self.queue.entries.len());
        // The songs to come come back in another order: nothing stays picked.
        self.queue.sel.clear();
        let (done, rest) = self.queue.entries.split_at_mut(from);
        super::shuffle(rest, done, |e| &e.track);
        self.queue.clear_shuffle();
        s.order = Order::Added;
        s.next = None;
        self.prefetch_next();
    }

    /// By listener: the songs after the current one, and after the latest Play next, put in
    /// turns (`by_listener`) from the one after whoever added the song playing.
    pub fn jam_reorder(&mut self, s: &mut Session) {
        let q = &mut self.queue;
        if s.order != Order::ByListener || !s.is_host() {
            return;
        }
        let mut from = q.index.map_or(0, |i| i + 1);
        let after = q.current_entry().and_then(|e| e.jam.as_ref()).map(|j| j.owner.as_str());
        if s.next.is_some() && s.next.as_deref() == q.entries.get(from).and_then(Entry::jam_id) {
            from += 1;
        } else {
            s.next = None;
        }
        let Some(rest) = q.entries.get(from..) else { return };
        let owners: Vec<Option<&str>> = rest.iter().map(|e| e.jam.as_ref().map(|j| j.owner.as_str())).collect();
        let listeners: Vec<&str> = s.members.iter().map(|m| m.id.as_str()).collect();
        let order = by_listener(&owners, &listeners, after);
        if order.iter().enumerate().all(|(i, &j)| i == j) {
            return;
        }
        // The songs to come come back in turns: nothing stays picked.
        q.sel.clear();
        let mut rest: Vec<Option<_>> = q.entries.drain(from..).map(Some).collect();
        q.entries.extend(order.into_iter().filter_map(|j| rest[j].take()));
        self.prefetch_next();
    }

    /// Host: the songs people queued, the host too, that haven't played yet, taken before a
    /// list replaces the queue, for `jam_requeue`.
    pub fn jam_to_come(&self) -> Vec<Entry> {
        if self.jam.active() && !self.jam.guest() { self.queue.jam_to_come() } else { Vec::new() }
    }

    /// Host: a list played in the queue's place goes on after the songs people had queued
    /// (`jam_to_come`), which stay next, as they do for a song clicked (#774). The queue's
    /// replacement (`Effect::QueueReplaced`) then puts them in By listener's turns.
    pub fn jam_requeue(&mut self, queued: Vec<Entry>) {
        if !queued.is_empty() {
            self.queue.add_many(queued, true);
        }
    }

    /// Host: a new queue replaced all or part of the old one. Songs people had queued that
    /// came back after it (`jam_requeue`) go in turns, with the latest Play next left next.
    fn jam_queue_replaced(&mut self, s: &mut Session) {
        if s.is_host() {
            self.jam_reorder(s);
            s.next = None;
            // An undo of the queue from before would bring back songs no one added now.
            self.effects.push(Effect::ForgetQueueUndo);
        }
    }

    /// Host: the queue came back shuffled or not (a playlist's Shuffle, an undo). The player's
    /// Shuffle is an order of the host's own, which By listener would undo, so then the order
    /// goes back to As added; otherwise By listener puts it in turns again.
    pub fn jam_queue_came_back(&mut self, s: &mut Session) {
        if self.queue.shuffled() {
            s.order = Order::Added;
        }
        self.jam_reorder(s);
    }

    // ------------------------------------------------------------------- guest

    fn apply_state(&mut self, s: &mut Session, state: RoomState, at: Instant) {
        self.sync_role(s);
        let tick = Tick { vid: state.vid.clone(), pos: state.pos, playing: state.playing };
        self.queue.fill = None;
        // The host's queue, in the host's order.
        self.queue.clear_shuffle();
        // The host's rows replace the guest's: nothing of theirs stays picked.
        self.queue.sel.clear();
        self.effects.push(Effect::RoomQueue);
        if state.queue.is_empty() {
            self.queue.entries.clear();
            self.queue.index = None;
            s.loaded = None;
            self.audio.send(AudioCmd::Stop);
            s.last = None;
            return;
        }
        self.queue.index = Some(state.index.min(state.queue.len() - 1));
        self.queue.entries = room_entries(state);
        s.last = Some((tick, at));
        self.sync_to_host(s);
    }

    /// Get playback to where the host is.
    fn sync_to_host(&mut self, s: &mut Session) {
        self.sync_role(s);
        let Some((tick, at)) = s.last.clone() else { return };
        if tick.vid.is_empty() {
            return;
        }
        // A tick can name a song before its state arrives: wait for the state then.
        if self.current_id() != Some(tick.vid.as_str()) {
            match self.queue.entries.iter().position(|e| e.track.id == tick.vid) {
                Some(i) => self.queue.index = Some(i),
                None => return,
            }
        }
        let target = tick.position_at(at);
        if s.loaded.as_deref() != Some(tick.vid.as_str()) || self.resume_at.is_some() {
            if tick.playing {
                // Opened a little ahead: by the time it starts, the host is there.
                let ahead = Duration::from_millis(s.load_ms);
                // Joining a song counts as a play; catching up on the same one doesn't.
                let report = s.reported.as_deref() != Some(tick.vid.as_str());
                s.reported = Some(tick.vid.clone());
                s.loaded = Some(tick.vid.clone());
                s.load_started = Some(Instant::now());
                self.play_current_at(target + ahead, report);
            } else if s.loaded.as_deref() != Some(tick.vid.as_str()) || self.resume_at != Some(target) {
                // Paused: show the song at the host's position without loading it.
                self.audio.send(AudioCmd::Stop);
                s.loaded = None;
                self.resume_at = Some(target);
                self.audio.status.position_ms.store(target.as_millis() as u64, Ordering::Relaxed);
                self.audio.status.duration_ms.store(self.current().and_then(|t| t.duration).map_or(0, |d| d as u64 * 1000), Ordering::Relaxed);
                self.request_art();
                if let Some(t) = self.current().cloned() {
                    self.show_in_media(&t);
                }
            }
            return;
        }
        if self.buffering {
            return;
        }
        if tick.playing != self.playing() {
            self.audio.send(if tick.playing { AudioCmd::Resume } else { AudioCmd::Pause });
        }
        let pos = self.audio.status.position_smooth();
        let off = pos.as_millis() as i64 - target.as_millis() as i64;
        log::debug!("jam: {off:+} ms from the host (at {} ms, host {} ms)", pos.as_millis(), target.as_millis());
        if off.unsigned_abs() > MAX_DRIFT.as_millis() as u64 {
            log::info!("jam: {off:+} ms from the host, seeking");
            self.audio.send(if tick.playing { AudioCmd::SeekLive { pos: target, at: Instant::now() } } else { AudioCmd::Seek(target) });
        }
    }

    fn guest_follow(&mut self, s: &mut Session) {
        // A song we started for the room just began: learn how long that took, and
        // line up with the host.
        if let Some(t) = s.load_started
            && !self.buffering
            && self.playing()
        {
            s.load_started = None;
            let took = t.elapsed().as_millis() as u64;
            s.load_ms = ((s.load_ms + took.min(8000)) / 2).max(200);
            if let Some((tick, at)) = &s.last {
                let off = self.audio.status.position().as_millis() as i64 - tick.position_at(*at).as_millis() as i64;
                log::info!("jam: song started after {took} ms, {off:+} ms from the host");
            }
            self.sync_to_host(s);
        }
    }

    /// Ask the host to do something (as a guest).
    pub fn jam_request(&mut self, s: &mut Session, cmd: Cmd) {
        if cmd.is_control() && !s.control {
            self.toast(crate::tr!("jam-host-only-playback"));
            return;
        }
        if !cmd.is_control() && !s.queue {
            self.toast(crate::tr!("jam-adding-off"));
            return;
        }
        if let Cmd::Add { track } | Cmd::Next { track } = &cmd
            && self.explicit_hidden(track)
        {
            return;
        }
        if !cmd.is_control()
            && let Some(cap) = cap_reached(self.upcoming(), &s.you, s.guest_waiting)
        {
            log::info!("jam: {cap} songs already waiting");
            self.toast(crate::tr!("jam-queue-limit", count = cap));
            return;
        }
        match &cmd {
            Cmd::Add { .. } => self.toast(crate::tr!("jam-added")),
            Cmd::Next { .. } => self.toast(crate::tr!("jam-next")),
            _ => {}
        }
        if let Some(c) = &s.conn {
            c.request(cmd);
        }
    }

    /// A guest's play of `tracks` from `i` (a row tapped): the song playing pauses or goes
    /// on, another goes to the host's queue.
    pub fn jam_guest_play(&mut self, s: &mut Session, tracks: Vec<Track>, i: usize) {
        if let Some(t) = tracks.into_iter().nth(i) {
            if self.current_id() == Some(t.id.as_str()) {
                self.jam_request(s, Cmd::Toggle);
            } else {
                self.jam_request(s, Cmd::Add { track: t });
            }
        }
    }
}

fn host_state(rows: &[Entry], index: usize, tick: &Tick, guest_waiting: GuestCap) -> RoomState {
    let queue = rows.iter().map(|e| e.track.clone()).collect();
    let by = rows.iter().filter_map(|e| Some((e.track.id.clone(), e.jam.as_ref()?.by.clone()?))).collect();
    let owner = rows.iter().filter_map(|e| Some((e.track.id.clone(), e.jam.as_ref()?.owner.clone()))).collect();
    let entries = if rows.iter().any(|e| e.jam.is_some()) {
        rows.iter().map(|e| e.jam.as_deref().cloned()).collect()
    } else {
        Vec::new()
    };
    RoomState { queue, index, by, owner, entries, vid: tick.vid.clone(), pos: tick.pos, playing: tick.playing, guest_waiting }
}

/// The cap, when `member` already has that many songs in `upcoming`: they can't add more.
fn cap_reached(upcoming: &[Entry], member: &str, cap: GuestCap) -> Option<u32> {
    cap.limit().filter(|&n| owned_count(upcoming, member) >= n as usize)
}

/// Songs in `entries` that `member` added.
fn owned_count(entries: &[Entry], member: &str) -> usize {
    entries.iter().filter(|e| e.jam.as_ref().is_some_and(|j| j.owner == member)).count()
}

/// By listener's order for songs added by `owners` (member IDs; None for the playlist's
/// and autoplay's): one song from each listener in turn, each one's in the order they
/// were, skipping anyone with none left, then the songs no one added, as they were. The
/// turns go in `listeners`' order, from the one after `after` (whose song plays now);
/// people who left keep a turn, after them (by ID, so in the same order each time),
/// `after` too if they left.
/// Indexes into `owners`.
fn by_listener(owners: &[Option<&str>], listeners: &[&str], after: Option<&str>) -> Vec<usize> {
    let mut left: Vec<&str> = owners.iter().flatten().copied().chain(after).filter(|o| !listeners.contains(o)).collect();
    left.sort_unstable();
    left.dedup();
    let mut turns: Vec<&str> = listeners.to_vec();
    turns.extend(left);
    if let Some(p) = after.and_then(|a| turns.iter().position(|t| *t == a)) {
        turns.rotate_left(p + 1);
    }
    let mut songs = vec![std::collections::VecDeque::new(); turns.len()];
    let mut unowned = Vec::new();
    for (i, o) in owners.iter().enumerate() {
        match o.and_then(|o| turns.iter().position(|t| *t == o)) {
            Some(t) => songs[t].push_back(i),
            None => unowned.push(i),
        }
    }
    let mut out = Vec::with_capacity(owners.len());
    while out.len() + unowned.len() < owners.len() {
        out.extend(songs.iter_mut().filter_map(|s| s.pop_front()));
    }
    out.extend(unowned);
    out
}

/// Where a guest's jump goes in the host's queue: `index` counts from the first song the
/// guests were sent (`sent_from`). None past the queue's end, including for an index too
/// large to add, which a guest's app can send as it likes.
fn jump_target(sent_from: usize, index: usize, len: usize) -> Option<usize> {
    sent_from.checked_add(index).filter(|&i| i < len)
}

fn room_entries(state: RoomState) -> Vec<Entry> {
    let RoomState { queue, entries, by, owner, .. } = state;
    if entries.len() == queue.len() {
        return queue.into_iter().zip(entries).map(|(track, jam)| Entry::new(track, jam)).collect();
    }
    // Older hosts only provided one attribution per song.
    queue.into_iter().map(|track| {
        let by = by.get(&track.id).cloned();
        let owner = owner.get(&track.id).cloned();
        let jam = (by.is_some() || owner.is_some()).then(|| QueueEntry::new(owner.unwrap_or_default(), by));
        Entry::new(track, jam)
    }).collect()
}

#[cfg(test)]
mod order_tests {
    use super::{Entry, GuestCap, QueueEntry, RoomState, Tick, Track, by_listener, host_state, owned_count, room_entries};

    #[test]
    fn moving_and_playing_a_duplicate_only_changes_its_own_listener_count() {
        let mut queue = super::super::queue::Queue::new(super::super::queue::Repeat::Off);
        let song = Track { id: "same-song".into(), ..Default::default() };
        queue.enqueue(song.clone());
        for (owner, name) in [("a", "Alice"), ("b", "Bob")] {
            queue.enqueue(Entry::new(song.clone(), Some(QueueEntry::new(owner.into(), Some(name.into())))));
        }
        queue.enqueue(song);
        assert!(queue.move_track(2, 1));
        assert_eq!(owned_count(&queue.entries[1..], "a"), 1);
        assert_eq!(owned_count(&queue.entries[1..], "b"), 1);
        assert!(queue.advance());
        assert_eq!(queue.current_entry().and_then(|e| e.jam.as_ref()).unwrap().by.as_deref(), Some("Bob"));
        assert_eq!(queue.entries[2].jam.as_ref().unwrap().by.as_deref(), Some("Alice"));
        assert_eq!(owned_count(&queue.entries[2..], "a"), 1);
        assert_eq!(owned_count(&queue.entries[2..], "b"), 0);
        assert!(queue.entries[3].jam.is_none());
    }

    #[test]
    fn room_state_keeps_each_occurrence_and_reads_legacy_hosts() {
        let song = Track { id: "dQw4w9WgXcQ".into(), ..Default::default() };
        let a = QueueEntry::new("a".into(), Some("Alice".into()));
        let b = QueueEntry::new("b".into(), Some("Bob".into()));
        let entries = [
            Entry::new(song.clone(), Some(a.clone())),
            Entry::from(song.clone()),
            Entry::new(song.clone(), Some(b.clone())),
        ];
        let tick = Tick { vid: song.id.clone(), pos: 0, playing: true };
        let state = host_state(&entries, 0, &tick, GuestCap::default());
        assert_eq!(state.queue, vec![song; 3]);
        let wire = serde_json::to_vec(&state).unwrap();
        let queue = room_entries(serde_json::from_slice(&wire).unwrap());
        assert_eq!(queue[0].jam.as_deref(), Some(&a));
        assert!(queue[1].jam.is_none());
        assert_eq!(queue[2].jam.as_deref(), Some(&b));
        assert_ne!(a.id, b.id);

        let legacy = RoomState { entries: vec![], ..state };
        let wire = serde_json::to_vec(&legacy).unwrap();
        let queue = room_entries(serde_json::from_slice(&wire).unwrap());
        assert!(queue.iter().all(|e| e.jam.as_ref().is_some_and(|j| j.owner == "b" && j.by.as_deref() == Some("Bob"))));
    }

    /// The owners in By listener's order.
    fn turns<'a>(owners: &[Option<&'a str>], listeners: &[&str], after: Option<&str>) -> Vec<Option<&'a str>> {
        by_listener(owners, listeners, after).into_iter().map(|i| owners[i]).collect()
    }

    #[test]
    fn listeners_take_turns_and_those_out_of_songs_are_skipped() {
        let (a, b, c) = (Some("a"), Some("b"), Some("c"));
        assert_eq!(turns(&[a, a, a, b, c, c], &["a", "b", "c"], None), [a, b, c, a, c, a]);
        // Each one's songs stay in their order.
        assert_eq!(by_listener(&[a, a, b, a], &["a", "b"], None), [0, 2, 1, 3]);
    }

    #[test]
    fn turns_start_after_whoever_added_the_song_playing() {
        let (a, b, c) = (Some("a"), Some("b"), Some("c"));
        assert_eq!(turns(&[a, b, c], &["a", "b", "c"], Some("a")), [b, c, a]);
        // Also when they have nothing waiting.
        assert_eq!(turns(&[a, c], &["a", "b", "c"], Some("b")), [c, a]);
        // Someone who left, with nothing waiting: from the one after them.
        assert_eq!(turns(&[b, a], &["a", "b"], Some("x")), [a, b]);
        let y = Some("y");
        assert_eq!(turns(&[y, a, b], &["a", "b"], Some("x")), [y, a, b]);
    }

    #[test]
    fn songs_no_one_added_go_after_in_their_order() {
        let (a, b) = (Some("a"), Some("b"));
        assert_eq!(by_listener(&[None, a, None, a, b, None], &["a", "b"], None), [1, 4, 3, 0, 2, 5]);
        assert_eq!(by_listener(&[None, None], &["a"], None), [0, 1]);
        assert!(by_listener(&[], &["a"], None).is_empty());
    }

    #[test]
    fn someone_who_left_keeps_a_turn_after_those_here() {
        let (a, b, gone) = (Some("a"), Some("b"), Some("gone"));
        assert_eq!(turns(&[gone, gone, a, b], &["a", "b"], None), [a, b, gone, gone]);
        // Those who left go by ID, however their songs are placed now.
        let (x, y) = (Some("x"), Some("y"));
        assert_eq!(turns(&[y, x, a], &["a", "b"], None), [a, x, y]);
        assert_eq!(turns(&[x, y, a], &["a", "b"], None), [a, x, y]);
        assert_eq!(turns(&[y, a, x], &["a", "b"], Some("x")), [y, a, x]);
    }
}

#[cfg(test)]
mod cap_tests {
    use super::{Entry, GuestCap, QueueEntry, RoomState, Tick, Track, cap_reached, host_state};

    fn read(extra: &str) -> RoomState {
        serde_json::from_str(&format!(r#"{{"queue":[],"index":0,"vid":"","pos":0,"playing":false{extra}}}"#)).unwrap()
    }

    #[test]
    fn the_cap_reads_as_five_from_older_hosts_and_null_as_unlimited() {
        assert_eq!(read("").guest_waiting, GuestCap::songs(5));
        assert_eq!(read(r#","guest_waiting":null"#).guest_waiting, GuestCap::UNLIMITED);
        assert_eq!(read(r#","guest_waiting":20"#).guest_waiting, GuestCap::songs(20));
    }

    #[test]
    fn the_hosts_cap_reaches_guests_including_unlimited() {
        let tick = Tick { vid: "dQw4w9WgXcQ".into(), pos: 0, playing: true };
        for cap in [GuestCap::songs(5), GuestCap::songs(20), GuestCap::UNLIMITED] {
            let wire = serde_json::to_string(&host_state(&[], 0, &tick, cap)).unwrap();
            assert_eq!(serde_json::from_str::<RoomState>(&wire).unwrap().guest_waiting, cap, "{wire}");
        }
    }

    /// Upcoming songs: `n` that `guest` added, one someone else added, one nobody added.
    fn queued(n: usize) -> Vec<Entry> {
        let song = Track { id: "dQw4w9WgXcQ".into(), ..Default::default() };
        let added = |owner: &str| Entry::new(song.clone(), Some(QueueEntry::new(owner.into(), None)));
        std::iter::repeat_with(|| added("guest")).take(n).chain([added("other"), Entry::from(song.clone())]).collect()
    }

    #[test]
    fn a_guest_adds_until_their_waiting_songs_reach_the_hosts_cap() {
        let five = GuestCap::songs(5);
        let ten = GuestCap::songs(10);
        assert_eq!(cap_reached(&queued(4), "guest", five), None);
        assert_eq!(cap_reached(&queued(5), "guest", five), Some(5));
        assert_eq!(cap_reached(&queued(5), "guest", ten), None);
        assert_eq!(cap_reached(&queued(9), "guest", ten), None);
        assert_eq!(cap_reached(&queued(10), "guest", ten), Some(10));
        // Only their own songs count.
        assert_eq!(cap_reached(&queued(5), "other", five), None);
    }

    #[test]
    fn unlimited_never_refuses_and_a_lower_cap_waits_for_songs_to_play() {
        assert_eq!(cap_reached(&queued(100), "guest", GuestCap::UNLIMITED), None);
        // The cap went from 20 to 5 with 12 waiting: no more until they're under 5.
        assert_eq!(cap_reached(&queued(12), "guest", GuestCap::songs(5)), Some(5));
    }
}

#[cfg(test)]
mod jump_tests {
    #[test]
    fn a_jump_lands_in_the_queue_or_nowhere() {
        assert_eq!(super::jump_target(3, 2, 10), Some(5));
        assert_eq!(super::jump_target(3, 7, 10), None);
        assert_eq!(super::jump_target(3, usize::MAX, 10), None);
    }
}

#[cfg(test)]
mod leave_tests {
    use super::*;
    use serde_json::{Value, json};

    fn connected(created: bool, welcomed: bool, host: &str) -> (Session, impl FnMut() -> Vec<Value>) {
        let (conn, commands) = Conn::test_connection();
        (Session { conn: Some(conn), created, welcomed, you: "me".into(), host: host.into(), ..Default::default() }, commands)
    }

    #[test]
    fn a_host_ends_the_room_before_leaving_including_after_promotion() {
        for created in [false, true] {
            let (mut session, mut commands) = connected(created, true, "me");
            session.leave();
            let commands = commands();
            assert!(!session.active());
            assert_eq!(commands.first(), Some(&json!({ "t": "end" })));
            assert!(commands.len() > 1);
            assert!(commands[1..].iter().all(|m| m == &json!({ "t": "bye" })));
        }
    }

    #[test]
    fn a_guest_only_leaves_even_if_they_originally_created_the_room() {
        for created in [false, true] {
            let (mut session, mut commands) = connected(created, true, "other");
            session.leave();
            let commands = commands();
            assert!(!session.active());
            assert!(!commands.is_empty());
            assert!(commands.iter().all(|m| m == &json!({ "t": "bye" })));
        }
    }

    #[test]
    fn leaving_before_welcome_uses_the_created_role() {
        for created in [false, true] {
            let (mut session, mut commands) = connected(created, false, "");
            session.leave();
            let commands = commands();
            assert_eq!(commands.iter().any(|m| m["t"] == "end"), created);
            assert_eq!(commands.last(), Some(&json!({ "t": "bye" })));
        }
    }

    #[test]
    fn leaving_an_inactive_session_does_not_send_more_commands() {
        let (mut session, mut commands) = connected(true, true, "me");
        session.leave();
        assert!(!commands().is_empty());
        session.leave();
        assert!(commands().is_empty());
        Session::default().leave();
    }

    #[test]
    fn dropping_a_connection_does_not_end_the_room() {
        let (session, mut commands) = connected(true, true, "me");
        drop(session);
        assert_eq!(commands(), vec![json!({ "t": "bye" })]);
    }
}
