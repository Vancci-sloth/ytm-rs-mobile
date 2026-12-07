//! Sign-in on Android happens in the Expo app's WebView, which hands the cookies to
//! `api::sign_in`. This keeps the desktop module's interface the shared modules use.

use std::path::PathBuf;

/// Which sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Google,
    Spotify,
}

pub enum Outcome {
    /// Google: the `Cookie` header value for youtube.com. Spotify: the `sp_dc` cookie's value.
    Cookie(String),
    Cancelled,
    Failed(String),
}

/// Delete a sign-in profile folder, as the desktop does after signing in and out. The
/// WebView's own cookies are cleared by the app.
pub fn forget(profile_dir: &std::path::Path) {
    match std::fs::remove_dir_all(profile_dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("couldn't delete the sign-in profile {}: {e}", profile_dir.display()),
    }
}

#[allow(dead_code)]
pub fn profile(dir: PathBuf) -> PathBuf {
    dir
}
