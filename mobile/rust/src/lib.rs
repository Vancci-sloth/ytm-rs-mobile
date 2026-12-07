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
    pub mod audio;
    pub mod autostart;
    pub mod backend;
    pub mod canvas;
    pub mod chromecast;
    pub mod deeplink;
    pub mod destination;
    pub mod downloads;
    pub mod hls;
    pub mod innertube;
    pub mod jam;
    pub mod jsc;
    pub mod lastfm;
    pub mod link;
    pub mod listenbrainz;
    pub mod locale;
    pub mod lyrics;
    pub mod lyrics_cache;
    pub mod m4a;
    pub mod model;
    pub mod opus;
    pub mod preset;
    pub mod proxy;
    pub mod scrobble_store;
    #[cfg(test)]
    pub mod scrobble_tests;
    pub mod shader;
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
    pub mod ytdlp;
    pub mod node;

    // The parts of the desktop interface that are app logic, not drawing (no egui): the
    // queue and shuffle, shared as they are (see docs/mobile/PLAN.md, milestone 2).
    pub mod ui {
        pub mod queue;
        pub mod shuffle;
        pub use shuffle::{shuffle, shuffle_to_play};
    }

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
