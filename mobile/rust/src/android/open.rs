//! Opening a link or folder: the Expo app does it (an Android intent), told through the
//! event stream (`api::Event::OpenUrl`).

use std::ffi::OsStr;

pub fn url(target: impl AsRef<OsStr>) -> std::io::Result<()> {
    let target = target.as_ref().to_string_lossy().into_owned();
    crate::api::emit(crate::api::Event::OpenUrl { url: target });
    Ok(())
}
