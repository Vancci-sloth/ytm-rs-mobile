//! The media controls' cover as a file of the app's own, so the lock screen and the
//! notification show it offline too. Android's media session fetches an `https://` cover
//! itself, which it can't do offline: the controls go black. A downloaded song's cover
//! comes from its own file, any other's is fetched once through our client (as the
//! desktop's `fetch_media_cover`), and both are kept for the next time the song plays.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::backend::Backend;

/// Covers kept, the most recently shown ones: plenty for a long run offline, a few MB.
const KEEP: usize = 300;

/// A cover that has just become a file: the song's id and the file's `file://` URI.
pub(super) type Ready = Arc<Mutex<Option<(String, String)>>>;

/// Cleared with the rest of the cache (`crate::cache`).
fn dir() -> PathBuf {
    crate::data_dir().join("media-covers")
}

/// A song's ID as a file name: only letters, digits, `-` and `_`, so one that isn't a
/// YouTube ID can't point outside the folder.
fn file_for(dir: &Path, id: &str) -> PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    dir.join(format!("{safe}.img"))
}

fn uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// `id`'s cover, if it's been made a file already. Touched, so trimming keeps it.
pub(super) fn kept(id: &str) -> Option<String> {
    let path = file_for(&dir(), id);
    let file = std::fs::File::options().write(true).open(&path).ok()?;
    let _ = file.set_modified(std::time::SystemTime::now());
    Some(uri(&path))
}

/// Make `id`'s cover a file, from the song's own file if it's downloaded, else from
/// `url`; then leave it in `ready` and wake the core.
pub(super) fn fetch(backend: &Backend, ready: Ready, id: String, url: Option<String>) {
    let b = backend.clone();
    backend.spawn(async move {
        let dir = dir();
        let path = file_for(&dir, &id);
        let made = async {
            let saved = {
                let id = id.clone();
                tokio::task::spawn_blocking(move || crate::downloads::cover(&id)).await?
            };
            let bytes = match saved {
                Some(bytes) => bytes,
                None => {
                    let Some(url) = url else { anyhow::bail!("the song has no cover") };
                    b.http().get(&url).send().await?.error_for_status()?.bytes().await?.to_vec()
                }
            };
            let path = path.clone();
            tokio::task::spawn_blocking(move || {
                std::fs::create_dir_all(&dir)?;
                // Whole or not at all: the media session may be reading the last copy.
                let part = path.with_extension("part");
                std::fs::write(&part, &bytes)?;
                std::fs::rename(&part, &path)?;
                trim(&dir);
                anyhow::Ok(())
            })
            .await?
        }
        .await;
        match made {
            Ok(()) => {
                *ready.lock().unwrap() = Some((id, uri(&path)));
                b.wake();
            }
            Err(e) => log::debug!("media cover for {id}: {e:#}"),
        }
    });
}

/// Keep the `KEEP` covers shown last.
fn trim(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if files.len() <= KEEP {
        return;
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    for (_, path) in files.drain(KEEP..) {
        let _ = std::fs::remove_file(path);
    }
}
