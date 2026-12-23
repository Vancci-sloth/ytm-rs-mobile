//! What a launch picks up from the last one (the queue, the song and where it was, where
//! long tracks and playlists were left) in files of its own. It moves on all the time while
//! a song plays, and `app.ron`, which holds every setting too, is written whole each time
//! anything in it changes.
//!
//! Two files: the queue is by far the most of it and stays the same for songs on end, so
//! where the playing has got to goes in a small one beside it.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::player::resume::{Lists, Points};

const SESSION: &str = "session.json";
const PLACE: &str = "session_place.json";

/// `app.ron` had all of it, under these.
const IN_SETTINGS: [&str; 3] = [SESSION_KEY, POINTS_KEY, LISTS_KEY];
const SESSION_KEY: &str = "session";
const POINTS_KEY: &str = "resume_points";
const LISTS_KEY: &str = "playlist_left_at";

/// The parts of the session that move on as its queue plays: which song, and where in it.
const PLACE_KEYS: [&str; 5] = ["index", "position_ms", "duration_ms", "listened_at", "playing_as"];

/// The last launch's.
#[derive(Default)]
pub struct Last {
    /// As `Player::restore_session` takes it.
    pub session: Option<String>,
    pub resume: Points,
    pub left_lists: Lists,
}

/// The files, and the write under way.
pub struct Files {
    dir: PathBuf,
    written: Arc<Mutex<Written>>,
    writing: Option<JoinHandle<()>>,
}

/// What the files hold, so each is written only when that changes.
#[derive(Default)]
struct Written {
    /// Tells the queues saved apart: a place counts only for the one it's in.
    rev: u64,
    /// The session but for [`PLACE_KEYS`].
    queue: Option<Map<String, Value>>,
    place: Option<Map<String, Value>>,
}

impl Files {
    /// Reads them from `dir`, or `get` (the settings) for what isn't there yet.
    pub fn load(dir: &Path, get: &dyn Fn(&str) -> Option<String>) -> (Self, Last) {
        let (written, last) = Written::load(dir, get);
        (Self { dir: dir.to_owned(), written: Arc::new(Mutex::new(written)), writing: None }, last)
    }

    /// Writes what changed, off the UI thread. No `session` (nothing in the queue) leaves
    /// the last one as it was.
    pub fn save(&mut self, session: Option<String>, resume: &Points, left_lists: &Lists) {
        // One at a time, in order. The last save was half a minute ago: it's long done.
        self.finish();
        let points = serde_json::to_value(resume).unwrap_or_default();
        let lists = serde_json::to_value(left_lists).unwrap_or_default();
        let (dir, written) = (self.dir.clone(), self.written.clone());
        self.writing = Some(std::thread::spawn(move || {
            let mut written = written.lock().unwrap_or_else(|e| e.into_inner());
            let mut done = written.save(&dir, session.as_deref(), &points, &lists);
            if done.is_err() {
                // Something else (an antivirus) had the file open. As the app closes there's
                // no next save.
                std::thread::sleep(Duration::from_millis(100));
                done = written.save(&dir, session.as_deref(), &points, &lists);
            }
            if let Err(e) = done {
                log::warn!("couldn't save the session: {e}");
            }
        }));
    }

    /// Waits for the write under way: the app is closing.
    pub fn finish(&mut self) {
        if let Some(w) = self.writing.take() {
            let _ = w.join();
        }
    }

    /// Takes out of the settings what the files hold by now. Before a save, not after: it
    /// would wait for the write.
    pub fn moved_out(&self, storage: &mut dyn eframe::Storage) {
        let written = self.written.lock().unwrap_or_else(|e| e.into_inner());
        for key in IN_SETTINGS {
            let held = if key == SESSION_KEY { written.queue.is_some() } else { written.place.is_some() };
            // Removing one that isn't there would have the settings written for nothing.
            if held && storage.get_string(key).is_some() {
                storage.remove_string(key);
            }
        }
    }
}

impl Written {
    fn load(dir: &Path, get: &dyn Fn(&str) -> Option<String>) -> (Self, Last) {
        let read = |name: &str| std::fs::read(dir.join(name)).ok().and_then(|b| serde_json::from_slice::<Map<String, Value>>(&b).ok());
        let rev = |m: &Map<String, Value>| m.get("rev").and_then(Value::as_u64).unwrap_or_default();
        let (kept, place) = (read(SESSION), read(PLACE));
        let of_place = place.as_ref().map(&rev);
        let mut written = Written { rev: of_place.unwrap_or_default(), queue: None, place: None };
        let mut last = Last::default();
        if let Some(mut kept) = kept
            && let Some(Value::Object(mut session)) = kept.remove("session")
        {
            written.rev = written.rev.max(rev(&kept));
            // Older than the queue (the app was killed between the two writes), it's another
            // queue's place: this one starts where it was when it was saved.
            if let Some(place) = place.as_ref().filter(|_| of_place == Some(rev(&kept))) {
                for key in PLACE_KEYS {
                    session.remove(key);
                    if let Some(v) = place.get(key) {
                        session.insert(key.to_owned(), v.clone());
                    }
                }
            }
            last.session = serde_json::to_string(&session).ok();
            for key in PLACE_KEYS {
                session.remove(key);
            }
            // Written again unless its number is the last one given.
            written.queue = (rev(&kept) == written.rev).then_some(session);
        } else {
            last.session = get(SESSION_KEY);
        }
        match &place {
            Some(p) => {
                last.resume = p.get(POINTS_KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                last.left_lists = p.get(LISTS_KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            }
            None => {
                last.resume = get(POINTS_KEY).and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
                last.left_lists = get(LISTS_KEY).and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
            }
        }
        written.place = place;
        (written, last)
    }

    fn save(&mut self, dir: &Path, session: Option<&str>, points: &Value, lists: &Value) -> io::Result<()> {
        let mut place = Map::new();
        if let Some(json) = session
            && let Ok(mut queue) = serde_json::from_str::<Map<String, Value>>(json)
        {
            for key in PLACE_KEYS {
                if let Some(v) = queue.remove(key) {
                    place.insert(key.to_owned(), v);
                }
            }
            if self.queue.as_ref() != Some(&queue) {
                let rev = self.rev + 1;
                // Whole, its place included: all there is to go by until the other's written.
                write(&dir.join(SESSION), format!(r#"{{"rev":{rev},"session":{json}}}"#).as_bytes())?;
                (self.rev, self.queue) = (rev, Some(queue));
            }
        } else if let Some(was) = &self.place {
            for key in PLACE_KEYS {
                if let Some(v) = was.get(key) {
                    place.insert(key.to_owned(), v.clone());
                }
            }
        }
        place.insert("rev".to_owned(), self.rev.into());
        place.insert(POINTS_KEY.to_owned(), points.clone());
        place.insert(LISTS_KEY.to_owned(), lists.clone());
        if self.place.as_ref() != Some(&place) {
            write(&dir.join(PLACE), &serde_json::to_vec(&place)?)?;
            self.place = Some(place);
        }
        Ok(())
    }
}

/// The whole file or none of it: written beside it, then put in its place.
fn write(path: &Path, json: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("ytm-session-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn load(&self) -> (Files, Last) {
            Files::load(&self.0, &|_| None)
        }

        fn queue_file(&self) -> Vec<u8> {
            std::fs::read(self.0.join(SESSION)).unwrap()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[derive(Default)]
    struct Settings(HashMap<String, String>, usize);

    impl eframe::Storage for Settings {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
            self.1 += 1;
        }
        fn flush(&mut self) {}
    }

    fn session(songs: &[&str], index: usize, position: u64) -> String {
        serde_json::json!({ "queue": songs, "index": index, "position_ms": position, "duration_ms": 200_000, "listened_at": 1_700_000_000u64 + position }).to_string()
    }

    fn same(a: Option<&str>, b: &str) -> bool {
        a.and_then(|a| serde_json::from_str::<Value>(a).ok()) == serde_json::from_str(b).ok()
    }

    fn points() -> Points {
        serde_json::from_str(r#"[["mix",1500]]"#).unwrap()
    }

    fn lists() -> Lists {
        serde_json::from_str(r#"[["PL1","b"]]"#).unwrap()
    }

    #[test]
    fn a_session_comes_back_as_it_was_saved() {
        let dir = Dir::new("round-trip");
        let (mut files, last) = dir.load();
        assert!(last.session.is_none());
        files.save(Some(session(&["a", "b"], 0, 5_000)), &points(), &lists());
        files.finish();
        let (_, last) = dir.load();
        assert!(same(last.session.as_deref(), &session(&["a", "b"], 0, 5_000)));
        assert_eq!(last.resume.at("mix"), Some(Duration::from_secs(1500)));
        assert_eq!(last.left_lists.at("PL1"), Some("b"));
    }

    #[test]
    fn playing_on_writes_the_place_and_not_the_queue() {
        let dir = Dir::new("place");
        let (mut files, _) = dir.load();
        files.save(Some(session(&["a", "b"], 0, 5_000)), &points(), &lists());
        files.finish();
        let queue = dir.queue_file();
        // Further on, and into the next song.
        files.save(Some(session(&["a", "b"], 1, 35_000)), &points(), &lists());
        files.finish();
        assert_eq!(dir.queue_file(), queue);
        // Another launch goes on from it without writing the queue either.
        let (mut files, last) = dir.load();
        assert!(same(last.session.as_deref(), &session(&["a", "b"], 1, 35_000)));
        files.save(Some(session(&["a", "b"], 1, 65_000)), &points(), &lists());
        files.finish();
        assert_eq!(dir.queue_file(), queue);
        assert!(same(dir.load().1.session.as_deref(), &session(&["a", "b"], 1, 65_000)));
        // Another queue is another file.
        files.save(Some(session(&["c"], 0, 0)), &points(), &lists());
        files.finish();
        assert_ne!(dir.queue_file(), queue);
        assert!(same(dir.load().1.session.as_deref(), &session(&["c"], 0, 0)));
    }

    #[test]
    fn a_place_in_another_queue_doesnt_count() {
        let dir = Dir::new("killed");
        let (mut files, _) = dir.load();
        files.save(Some(session(&["a", "b"], 1, 35_000)), &points(), &lists());
        files.finish();
        let place = std::fs::read(dir.0.join(PLACE)).unwrap();
        files.save(Some(session(&["c"], 0, 1_000)), &points(), &lists());
        files.finish();
        // As if the app had been killed before the second place was written.
        std::fs::write(dir.0.join(PLACE), place).unwrap();
        let (_, last) = dir.load();
        assert!(same(last.session.as_deref(), &session(&["c"], 0, 1_000)));
        assert_eq!(last.left_lists.at("PL1"), Some("b"));
    }

    #[test]
    fn an_empty_queue_keeps_the_last_one() {
        let dir = Dir::new("empty");
        let (mut files, _) = dir.load();
        files.save(Some(session(&["a", "b"], 1, 35_000)), &points(), &lists());
        files.save(None, &Points::default(), &lists());
        files.finish();
        let (_, last) = dir.load();
        assert!(same(last.session.as_deref(), &session(&["a", "b"], 1, 35_000)));
        assert_eq!(last.resume.at("mix"), None);
    }

    #[test]
    fn it_moves_out_of_the_settings_once_its_files_are_written() {
        let dir = Dir::new("moves-out");
        let was = session(&["a", "b"], 1, 35_000);
        let mut settings = Settings::default();
        for (key, value) in [(SESSION_KEY, was.as_str()), (POINTS_KEY, r#"[["mix",1500]]"#), (LISTS_KEY, r#"[["PL1","b"]]"#), ("volume", "1")] {
            eframe::Storage::set_string(&mut settings, key, value.to_owned());
        }
        let get = |s: &Settings, k: &str| eframe::Storage::get_string(s, k);
        // Nothing of its own yet: the settings' are read, and stay until there is.
        let (mut files, last) = Files::load(&dir.0, &|k| get(&settings, k));
        assert_eq!(last.session.as_deref(), Some(was.as_str()));
        assert_eq!(last.resume.at("mix"), Some(Duration::from_secs(1500)));
        assert_eq!(last.left_lists.at("PL1"), Some("b"));
        files.moved_out(&mut settings);
        assert_eq!(settings.0.len(), 4);
        files.save(Some(session(&["a", "b"], 1, 60_000)), &last.resume, &last.left_lists);
        files.finish();
        files.moved_out(&mut settings);
        assert_eq!(settings.0.keys().collect::<Vec<_>>(), ["volume"]);
        // Nothing more to take out: the settings aren't touched.
        files.moved_out(&mut settings);
        assert_eq!(settings.1, 3);
        // Its own files are the ones read from here on, whatever the settings say.
        eframe::Storage::set_string(&mut settings, SESSION_KEY, was);
        let (_, last) = Files::load(&dir.0, &|k| get(&settings, k));
        assert!(same(last.session.as_deref(), &session(&["a", "b"], 1, 60_000)));
    }

    #[test]
    fn a_broken_file_is_as_good_as_none() {
        let dir = Dir::new("broken");
        std::fs::write(dir.0.join(SESSION), b"{\"rev\":1,\"sess").unwrap();
        std::fs::write(dir.0.join(PLACE), b"").unwrap();
        let was = session(&["a"], 0, 1_000);
        let (mut files, last) = Files::load(&dir.0, &|k| (k == SESSION_KEY).then(|| was.clone()));
        assert_eq!(last.session.as_deref(), Some(was.as_str()));
        files.save(last.session, &last.resume, &last.left_lists);
        files.finish();
        assert!(same(dir.load().1.session.as_deref(), &was));
    }
}
