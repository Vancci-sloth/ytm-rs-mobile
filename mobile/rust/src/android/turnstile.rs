//! Cloudflare Turnstile for the Better Lyrics API. On the desktop its challenge page runs
//! in a webview window; on Android the Expo app runs it in a hidden WebView when asked
//! (`api::Event::TurnstileNeeded`) and answers with `api::turnstile_token`.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

static WAITING: Mutex<Option<crossbeam_channel::Sender<Result<String, String>>>> = Mutex::new(None);

/// Ask the app for a token and wait for it (on a blocking thread, as on the desktop).
pub fn obtain(_profile_dir: PathBuf) -> anyhow::Result<String> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    *WAITING.lock().unwrap() = Some(tx);
    crate::api::emit(crate::api::Event::TurnstileNeeded);
    match rx.recv_timeout(Duration::from_secs(90)) {
        Ok(Ok(token)) => Ok(token),
        Ok(Err(e)) => anyhow::bail!(e),
        Err(_) => anyhow::bail!("the challenge didn't finish"),
    }
}

/// The app's answer to `TurnstileNeeded`.
pub fn answer(result: Result<String, String>) {
    if let Some(tx) = WAITING.lock().unwrap().take() {
        let _ = tx.send(result);
    }
}
