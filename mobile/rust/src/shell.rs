//! The app's frame, as the desktop window keeps it (`ui::App::go`, `nav_back`): the page
//! shown and the way back to it (`crate::nav`), Settings open over it, and Now playing
//! with its tab. What's kept across launches (whether Now playing shows just the artwork,
//! the time shown) goes in `shell.json`, as the desktop's in app.ron.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::nav::{History, NpTab, Page, opened, start_choice, start_page};

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Kept {
    /// Settings › General › Window › Open on, by its key (`nav::START_PAGES`), as it was
    /// kept before Settings kept it (`settings.rs`).
    start_page: String,
    /// Now playing showed just the artwork.
    np_art: bool,
    /// The time shows what's left of the song (the desktop's `time_left`, toggled by
    /// tapping it). Settings come over in milestone 9; until then it's kept here.
    time_left: bool,
}

pub(crate) struct Shell {
    page: Page,
    trail: History,
    /// Settings, over the page (not a page of the history), and the category shown: none
    /// for the list of them (the desktop's narrow window, `settings_page`).
    settings_open: bool,
    settings_tab: Option<String>,
    np_open: bool,
    np_tab: NpTab,
    kept: Kept,
    file: PathBuf,
    /// Pages visited, so the app knows to start a page's transition.
    visits: u64,
    /// The page shown asked for again, so the app reloads it in place.
    refreshes: u64,
}

impl Shell {
    pub(crate) fn new(data_dir: &Path, logged_in: bool) -> Self {
        let file = data_dir.join("shell.json");
        let kept: Kept = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // Settings › General › Open on, kept here before Settings kept it.
        let choice = crate::settings::get("start_page").unwrap_or_else(|| kept.start_page.clone());
        let page = start_page(&start_choice(&choice), logged_in, crate::settings::podcasts());
        Self {
            page,
            trail: History::default(),
            settings_open: false,
            settings_tab: None,
            np_open: false,
            np_tab: if kept.np_art { NpTab::Art } else { NpTab::Lyrics },
            kept,
            file,
            visits: 0,
            refreshes: 0,
        }
    }

    pub(crate) fn page(&self) -> &Page {
        &self.page
    }

    /// Pages visited and refreshes asked for so far.
    pub(crate) fn counts(&self) -> (u64, u64) {
        (self.visits, self.refreshes)
    }

    /// Now playing or Settings is over the page: Back closes that first.
    pub(crate) fn over_page(&self) -> bool {
        self.np_open || self.settings_open
    }

    /// Now playing is open.
    pub(crate) fn np_open(&self) -> bool {
        self.np_open
    }

    /// Go to `page`, as a link on a page does.
    pub(crate) fn go_to(&mut self, page: Page) {
        self.go(page);
    }

    /// How the frame stands, for the app.
    pub(crate) fn state(&self) -> Value {
        json!({
            "page": self.page,
            "canGoBack": self.trail.can_go_back(),
            "settingsOpen": self.settings_open,
            "settingsTab": self.settings_tab,
            "settingsTitle": crate::settings::title(self.settings_tab.as_deref()),
            "npOpen": self.np_open,
            // Comments shows only with Settings › Content › Show comments on: off, Now
            // playing shows the artwork in its place.
            "npTab": if self.np_tab == NpTab::Comments && !crate::settings::flag("comments", false) { NpTab::Art } else { self.np_tab },
            "showComments": crate::settings::flag("comments", false),
            "timeLeft": self.kept.time_left,
            "visits": self.visits,
            "refreshes": self.refreshes,
        })
    }

    /// A command from the app, as JSON. `current`: a song is current (Now playing opens
    /// only then). Answers whether it did something: Back with nothing to go back to
    /// doesn't, and Android takes it then.
    pub(crate) fn command(&mut self, json: &str, current: bool) -> anyhow::Result<bool> {
        let v: Value = serde_json::from_str(json)?;
        let kind = v.get("type").and_then(Value::as_str).ok_or_else(|| anyhow::anyhow!("`type` missing"))?;
        match kind {
            "Go" => self.go(serde_json::from_value(v["page"].clone())?),
            "Back" => return Ok(self.back()),
            // Another tab of the same page (Library's): in place, not a page of the history.
            "Swap" => {
                self.page = opened(serde_json::from_value(v["page"].clone())?);
                self.visits += 1;
            }
            // Settings at a category (`settings_open`), or at the list of them (null).
            "SettingsTab" => {
                self.settings_tab = v["tab"].as_str().map(str::to_owned);
                if v["open"].as_bool() == Some(true) {
                    self.np_open = false;
                    self.settings_open = true;
                }
            }
            "OpenNowPlaying" => {
                if current {
                    self.np_open = v["open"].as_bool().unwrap_or(true);
                }
            }
            // A tab's chip: that tab, or the artwork alone when it's the one showing.
            "PickNpTab" => {
                let chip: NpTab = serde_json::from_value(v["tab"].clone())?;
                self.np_tab = self.np_tab.picked(chip);
                self.keep_np_art();
            }
            // The time tapped: the time so far, or what's left (`widgets::time_toggle`).
            "ToggleTimeLeft" => {
                self.kept.time_left = !self.kept.time_left;
                self.keep();
            }
            other => anyhow::bail!("unknown shell command {other}"),
        }
        Ok(true)
    }

    /// As the desktop's `go`: any navigation closes Now playing; Settings opens over the
    /// page; the page shown refreshes.
    fn go(&mut self, page: Page) {
        let page = opened(page);
        self.np_open = false;
        if page == Page::Settings {
            self.settings_open = true;
            self.settings_tab = None;
            return;
        }
        self.settings_open = false;
        if self.trail.visit(&mut self.page, page) {
            self.visits += 1;
        } else {
            self.refreshes += 1;
        }
    }

    /// As the desktop's `nav_back`: Now playing closes first, then Settings, then the page
    /// before. (Full screen and a search's Show all come with their screens.)
    fn back(&mut self) -> bool {
        if self.np_open {
            self.np_open = false;
        } else if self.settings_open && self.settings_tab.is_some() {
            // A category goes back to the list of them, as its header's back does.
            self.settings_tab = None;
        } else if self.settings_open {
            self.settings_open = false;
        } else if self.trail.back(&mut self.page) {
            self.visits += 1;
        } else {
            return false;
        }
        true
    }

    fn keep_np_art(&mut self) {
        let art = self.np_tab == NpTab::Art;
        if art != self.kept.np_art {
            self.kept.np_art = art;
            self.keep();
        }
    }

    fn keep(&self) {
        if let Ok(text) = serde_json::to_string(&self.kept)
            && let Err(e) = std::fs::write(&self.file, text)
        {
            log::warn!("couldn't keep the frame: {e}");
        }
    }
}
