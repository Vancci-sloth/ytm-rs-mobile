//! The Android app's core. It is the desktop app: the modules below are the files in
//! `../../src`, compiled as they are, so playback, the YouTube Music API, lyrics, Listen
//! together and the rest behave exactly as on the desktop. Only what needs a desktop
//! (webview windows, Discord, opening links) is replaced by the files in `android/`,
//! which keep the desktop module's interface.
//!
//! `api` is what the Expo app calls, through UniFFI.

uniffi::setup_scaffolding!();

// The shared modules sit in an inline module whose path is the desktop's `src/`, so each
// file's own submodules (`audio/tempo.rs`, `hls/transport.rs`…) resolve as they do there,
// and are re-exported at the crate root so their `crate::backend`-style paths do too.
#[path = "../../../src"]
#[allow(dead_code, unused_imports, clippy::all)]
mod shared {
    // First: its tr! is used everywhere after.
    #[macro_use]
    pub mod i18n;
    pub mod airplay;
    pub mod art;
    pub mod bidi;
    pub mod audio;
    pub mod autostart;
    pub mod cache;
    pub mod comments;
    pub mod backend;
    pub mod canvas;
    pub mod chromecast;
    pub mod deeplink;
    pub mod destination;
    pub mod downloads;
    pub mod find;
    pub mod hls;
    pub mod innertube;
    pub mod jam;
    pub mod jsc;
    pub mod lastfm;
    pub mod link;
    pub mod lists;
    pub mod listenbrainz;
    pub mod locale;
    pub mod lyrics;
    pub mod lyrics_cache;
    pub mod m4a;
    pub mod model;
    pub mod nav;
    pub mod opus;
    pub mod packed;
    // A playlist's Export: its file picker is the desktop's, the phone saves the text
    // through Android's own (content/export.rs).
    pub mod playlist_export;
    // The player without a window: queue, shuffle, what plays next, session restore (see
    // docs/mobile/PLAN.md, milestone 2).
    pub mod player;
    pub mod preset;
    pub mod proxy;
    // Recognize song, off the microphone.
    pub mod recognize;
    pub mod scrobble_store;
    pub mod scrobbling;
    #[cfg(test)]
    pub mod scrobble_tests;
    pub mod scene;
    // Settings › Advanced › Settings file: what one holds and how it's checked.
    pub mod settings_file;
    pub mod shader;
    pub mod signin;
    pub mod song_ratings;
    pub mod sponsorblock;
    pub mod stream;
    pub mod theme;
    pub mod transfer;
    pub mod translate;
    pub mod update;
    pub mod vault;
    pub mod video;
    pub mod webmusic;
    pub mod ytm;
    pub mod ytmapi;
    // The desktop window's lyrics, drawn on a surface of the core's (stage.rs).
    pub mod ui {
        pub mod karaoke;
        pub mod loader;
        pub mod lyric_prefs;
        // When the playing song's lyrics are asked for (`play/lyrics.rs`).
        pub mod lyrics_ask;
        pub mod saved;
        // The icons the icon font hasn't got, drawn as the desktop draws them.
        pub mod vector;
        /// The desktop's middle-click autoscroll, which a phone hasn't: no scroll is its probe.
        pub mod autoscroll {
            pub(super) fn probing(_: &egui::Context) -> bool {
                false
            }
        }
    }
    pub mod ytdlp;
    pub mod node;

    // Android's own versions of the desktop-only modules.
    #[path = "../mobile/rust/src/android/appicon.rs"]
    pub mod appicon;
    #[path = "../mobile/rust/src/android/discord.rs"]
    pub mod discord;
    #[path = "../mobile/rust/src/android/login.rs"]
    pub mod login;
    #[path = "../mobile/rust/src/android/open.rs"]
    pub mod open;
    #[path = "../mobile/rust/src/android/turnstile.rs"]
    pub mod turnstile;
}
#[allow(unused_imports)]
pub(crate) use shared::*;

pub mod api;
#[cfg(target_os = "android")]
mod android_context;
mod cast_tls;
mod comments_view;
mod content;
mod listening;
mod look;
mod play;
mod play_on;
mod recognizing;
mod settings;
mod shell;
#[cfg(target_os = "android")]
mod stage;
mod transfer_view;
mod wire;

use std::path::PathBuf;
use std::sync::OnceLock;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The app's private files folder, set by the app at start (`api::start`).
pub fn data_dir() -> PathBuf {
    DATA_DIR.get().cloned().expect("api::start sets the data folder first")
}

/// Milliseconds since 1970, by the system clock.
pub fn unix_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Seconds since 1970, by the system clock.
pub fn unix_secs() -> u64 {
    unix_ms() / 1000
}

/// winit (pulled in by eframe, which the theme and shader modules use) links Android's
/// activity glue, which looks for this entry point. The app's activity is React Native's,
/// so it never runs.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(_app: winit::platform::android::activity::AndroidApp) {}
