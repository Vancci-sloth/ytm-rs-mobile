//! "Sign in with Google" and "Sign in to Spotify" on Android: the service's normal
//! sign-in page in a WebView of the app's own (SignInActivity) in place of the desktop's
//! webview window. The page tells the core each address that loads in it, with the
//! cookies the browser would send to the site (HttpOnly ones included); the core decides,
//! as the desktop's window does, when that's a signed-in session (`signin.rs`). This keeps
//! the desktop module's interface, so the callers are the desktop's.

use std::path::PathBuf;
use std::sync::Mutex;

pub use crate::signin::{Outcome, Site};

type Done = Box<dyn FnOnce(Outcome) + Send>;

/// The sign-in open, and who waits for it.
static OPEN: Mutex<Option<(Site, Done)>> = Mutex::new(None);

/// Show the sign-in page; `done` is called exactly once.
pub fn spawn(site: Site, _profile_dir: PathBuf, done: impl FnOnce(Outcome) + Send + 'static) {
    // One page at a time: one left open (the app ended under it) is given up.
    let old = OPEN.lock().unwrap().replace((site, Box::new(done)));
    if let Some((_, old)) = old {
        old(Outcome::Cancelled);
    }
    crate::api::emit(crate::api::Event::SignIn { title: site.title().to_owned(), start: site.start().to_owned(), home: site.home().to_owned() });
}

/// A page finished loading in the sign-in page: `url`, with `cookies` the `Cookie` header
/// the browser would send to the site's home. Whether the sign-in is over (the page closes).
pub fn page_loaded(url: &str, cookies: &str) -> bool {
    let mut open = OPEN.lock().unwrap();
    let Some((site, _)) = open.as_ref() else { return true };
    if !url.starts_with(site.home()) {
        return false;
    }
    let pairs = crate::signin::header_pairs(cookies);
    let Some(cookie) = site.signed_in(pairs.iter().copied()) else { return false };
    let Some((_, done)) = open.take() else { return true };
    drop(open);
    done(Outcome::Cookie(cookie));
    true
}

/// The sign-in page closed before it was over (Back, its close button), or couldn't show.
pub fn closed(error: Option<String>) {
    let open = OPEN.lock().unwrap().take();
    if let Some((_, done)) = open {
        done(error.map_or(Outcome::Cancelled, Outcome::Failed));
    }
}

/// Delete a sign-in profile folder, as the desktop does after signing in and out. The
/// WebView keeps no profile of its own: the sign-in page clears its cookies as it opens
/// and once signed in, so the next sign-in starts fresh, as the desktop's does.
pub fn forget(profile_dir: &std::path::Path) {
    match std::fs::remove_dir_all(profile_dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => log::warn!("couldn't delete the sign-in profile {}: {e}", profile_dir.display()),
    }
}
