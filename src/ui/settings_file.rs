//! Settings › Advanced › Export settings and Import settings, as the window picks the
//! file. What a settings file holds and how it's checked is `crate::settings_file`, which
//! the phone shares: never the sign-in, account, cookies, tokens or anything else from the
//! vault, and not what belongs to this computer.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::App;
pub use crate::settings_file::{Bad, export, read};

/// What a picker's thread hands over.
pub enum Picked {
    /// Where to export to.
    Export(PathBuf),
    /// A file's preferences, read and checked.
    Import(Result<BTreeMap<String, String>, Bad>),
}

impl App {
    /// Settings › Advanced › Export: where to, picked on its own thread.
    pub(super) fn pick_settings_export(&self, ctx: &egui::Context) {
        let (slot, ctx) = (self.settings_file.clone(), ctx.clone());
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().set_title(crate::tr!("settings-export-settings-title")).set_file_name("ytm-rs settings.json").add_filter("JSON", &["json"]);
            if let Some(path) = super::picking(|| dialog.save_file()) {
                *slot.lock().unwrap() = Some(Picked::Export(path));
                ctx.request_repaint();
            }
        });
    }

    /// Settings › Advanced › Import: the file picked and read on its own thread.
    pub(super) fn pick_settings_import(&self, ctx: &egui::Context) {
        let (slot, ctx) = (self.settings_file.clone(), ctx.clone());
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().set_title(crate::tr!("settings-import-settings-title")).add_filter("JSON", &["json"]);
            if let Some(path) = super::picking(|| dialog.pick_file()) {
                *slot.lock().unwrap() = Some(Picked::Import(read(&path)));
                ctx.request_repaint();
            }
        });
    }

    /// Export to, or import from, the file a picker handed over. An import that's
    /// fine is saved and the app starts again with it; anything wrong with the file
    /// changes nothing and says why.
    pub(super) fn settings_file_picked(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let Some(picked) = self.settings_file.lock().unwrap().take() else { return };
        let Some(storage) = frame.storage_mut() else { return };
        match picked {
            Picked::Export(path) => {
                // What's on screen now, not what was last saved.
                eframe::App::save(self, storage);
                let text = export(|k| storage.get_string(k));
                match std::fs::write(&path, text) {
                    Ok(()) => self.toast(crate::tr!("status-settings-exported")),
                    Err(e) => {
                        log::warn!("settings: couldn't export: {e}");
                        self.toast(crate::tr!("status-settings-export-failed", error = e.to_string()));
                    }
                }
            }
            Picked::Import(Err(bad)) => self.toast(bad.say()),
            Picked::Import(Ok(settings)) => {
                for (k, v) in &settings {
                    storage.set_string(k, v.clone());
                }
                storage.flush();
                // Saving again as the app closes mustn't put the old ones back.
                self.imported = Some(settings);
                self.toast(crate::tr!("status-settings-imported"));
                self.restart(ctx);
            }
        }
    }
}
