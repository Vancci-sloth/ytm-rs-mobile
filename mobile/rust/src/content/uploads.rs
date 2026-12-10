//! Library › Uploads' Upload music (`account::upload_files`): songs picked with the
//! system's picker go up to the account, under the names they had, and how it went
//! comes back as a toast (`responses.rs`, `Resp::Uploaded`).

use std::path::PathBuf;

use serde_json::Value;

use super::Content;
use crate::backend::Req;
use crate::webmusic::UPLOAD_EXTS;

/// Where picked songs wait, under their own names, until they've gone up: the picker's
/// copies have names of its own, and YouTube Music takes the name as the file's.
fn waiting_dir(batch: u64) -> PathBuf {
    crate::data_dir().join("uploading").join(batch.to_string())
}

impl Content {
    /// `files`: `[{uri, name}]` from the picker. Those YouTube Music doesn't take are
    /// left out, as the desktop leaves them; none left says which it takes.
    pub(super) fn upload_files(&mut self, files: &Value) {
        let files: Vec<(PathBuf, String)> = files
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|f| Some((super::edit::file_path(f.get("uri")?.as_str()?), f.get("name")?.as_str()?.to_owned())))
                    .collect()
            })
            .unwrap_or_default();
        let (ok, skipped): (Vec<_>, Vec<_>) = files.into_iter().partition(|(_, name)| {
            std::path::Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| UPLOAD_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        });
        for (path, _) in &skipped {
            let _ = std::fs::remove_file(path);
        }
        if !self.logged_in {
            for (path, _) in &ok {
                let _ = std::fs::remove_file(path);
            }
            return self.toast(crate::tr!("status-sign-in-upload"));
        }
        if ok.is_empty() {
            if !skipped.is_empty() {
                self.toast(crate::tr!("status-upload-formats"));
            }
            return;
        }
        self.upload_batch += 1;
        let dir = waiting_dir(self.upload_batch);
        let _ = std::fs::create_dir_all(&dir);
        let mut paths = Vec::new();
        for (from, name) in ok {
            // Only its last part: a name is never a way out of the folder.
            let name = std::path::Path::new(&name).file_name().map(|n| n.to_owned()).unwrap_or_else(|| "song".into());
            let to = dir.join(name);
            if std::fs::rename(&from, &to).or_else(|_| std::fs::copy(&from, &to).map(|_| ())).is_ok() {
                let _ = std::fs::remove_file(&from);
                paths.push(to);
            }
        }
        if paths.is_empty() {
            return;
        }
        self.uploads_waiting += 1;
        self.toast(crate::tr!("status-uploading", count = paths.len()));
        self.backend.request(Req::Upload(paths));
    }

    /// How an upload went, as the desktop says it; its songs are gone from the phone's
    /// folder once none is still going up.
    pub(super) fn uploaded(&mut self, done: usize, failed: Vec<String>) {
        self.uploads_waiting = self.uploads_waiting.saturating_sub(1);
        if self.uploads_waiting == 0 {
            let _ = std::fs::remove_dir_all(crate::data_dir().join("uploading"));
        }
        self.toast(match (done, failed.len()) {
            (_, 0) => crate::tr!("status-upload-complete", count = done),
            (0, _) => crate::tr!("status-upload-failed", details = failed.join(", ")),
            _ => crate::tr!("status-upload-partial", count = done, details = failed.join(", ")),
        });
    }
}

/// Left over from a launch that ended mid-upload, or an upload that failed outright.
pub(super) fn clear_waiting(backend: &crate::backend::Backend) {
    let _ = std::fs::remove_dir_all(backend.data_dir().join("uploading"));
}
