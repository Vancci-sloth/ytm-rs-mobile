//! Files saved through Android's own save dialog: a playlist's Export (the desktop's
//! `Req::ExportPlaylist`, from its More menu) and Settings › Advanced › Settings file's
//! Export. The core makes the text and the app asks Android where it goes
//! (`saveTextDocument`), then says how it went (`Saved`) for the toast the desktop shows.

use serde_json::{Value, json};

use super::{Content, str_of};
use crate::api::{Event, emit};
use crate::playlist_export::Format;

impl Content {
    /// More › Export › Save as CSV…/JSON… on a playlist, and the app's word on a save.
    pub(super) fn export_act(&mut self, kind: &str, v: &Value) -> anyhow::Result<bool> {
        match kind {
            "ExportPlaylist" => {
                let format = match str_of(v, "format")? {
                    "json" => Format::Json,
                    _ => Format::Csv,
                };
                self.export_playlist(str_of(v, "id")?.to_owned(), str_of(v, "title")?.to_owned(), format);
            }
            "Saved" => self.saved(v),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The whole list fetched as the desktop's Export does, even while its page is still
    /// filling or hiding rows, then handed to the app to save. Signed in as someone else
    /// meanwhile: neither this account's list nor its error belongs to the other one.
    fn export_playlist(&mut self, id: String, title: String, format: Format) {
        self.toast(crate::tr!("status-exporting-playlist", title = title.as_str()));
        let api = self.backend.api();
        let me = self.backend.is_logged_in();
        let epoch = api.epoch();
        self.backend.spawn(async move {
            let fetched = crate::playlist_export::fetch(&api, &id, me, epoch).await;
            if api.epoch() != epoch {
                return;
            }
            let made = fetched.and_then(|mut playlist| {
                if playlist.title.is_empty() {
                    playlist.title = title;
                }
                Ok((format.text(&playlist)?, playlist.title))
            });
            match made {
                Ok((text, title)) => {
                    let back = json!({ "type": "Saved", "what": "playlist", "title": title });
                    let save = json!({ "name": format.file_name(&title), "mime": format.mime(), "text": text, "back": back });
                    emit(Event::Player { json: json!({ "type": "SaveText", "save": save }).to_string() });
                }
                Err(e) => super::toast(export_failed(&format!("{e:#}"))),
            }
        });
    }

    /// The app saved a file (`ok`), or Android couldn't (`error`). Cancelled, it says nothing.
    fn saved(&mut self, v: &Value) {
        let ok = v.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let error = v.get("error").and_then(Value::as_str).unwrap_or_default();
        let msg = match v.get("what").and_then(Value::as_str) {
            Some("settings") if ok => crate::tr!("status-settings-exported").to_owned(),
            Some("settings") => crate::tr!("status-settings-export-failed", error = error),
            _ if ok => crate::tr!("status-playlist-exported", title = v.get("title").and_then(Value::as_str).unwrap_or_default()),
            _ => export_failed(error),
        };
        self.toast(msg);
    }
}

/// A playlist's Export that failed, worded as the desktop's (`Req::label`).
fn export_failed(error: &str) -> String {
    crate::tr!("backend-error", operation = crate::tr!("dialog-export-playlist"), error = error)
}
