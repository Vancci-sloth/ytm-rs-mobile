//! The search box's suggestions (the desktop's `shell::suggestions`): search terms for
//! what's typed, the account's past searches first (each removable from its history), and
//! the songs, videos, artists and albums it most likely means. Signed in, an empty box
//! shows the recent searches.

use serde_json::{Value, json};

use super::Content;
use crate::backend::Req;
use crate::model::{Card, Target};
use crate::ytm::Suggestion;

#[derive(Default)]
pub(super) struct State {
    /// What's in the box, as last told.
    text: String,
    /// The suggestions shown: for what query, its terms, its hits.
    shown: (String, Vec<Suggestion>, Vec<Card>),
    /// Asked for with each new text, so stale answers are dropped.
    round: u64,
    /// Removals still on their way: the list is asked for again once they're done.
    forgets_pending: u32,
}

impl Content {
    /// The box's text changed, or it was focused (`suggest_due`): its suggestions are asked
    /// for. The app waits for typing to pause first.
    pub(crate) fn suggest(&mut self, text: &str) {
        let q = text.trim().to_owned();
        self.suggest.text = q.clone();
        if self.suggest.shown.0 != q {
            self.suggest.shown = Default::default();
        }
        self.suggest.round += 1;
        // A link isn't searched for: its song shows instead. An empty box signed in shows
        // the recent searches.
        if crate::link::parse(&q).is_some() {
            self.link_typed(&q);
        } else if !q.is_empty() || self.logged_in {
            self.backend.request(Req::Suggest { query: q, round: self.suggest.round });
        }
        self.changed();
    }

    pub(super) fn on_suggest(&mut self, query: String, round: u64, terms: Vec<Suggestion>, mut hits: Vec<Card>, hide_explicit: bool) {
        if round != self.suggest.round || self.suggest.text != query {
            return;
        }
        // Explicit songs stay out while those are hidden.
        hits.retain(|c| !matches!(&c.target, Target::Song(t) if hide_explicit && t.explicit));
        self.suggest.shown = (query, terms, hits);
    }

    /// A past search removed from the account's history: gone from the list at once.
    pub(super) fn forget_search(&mut self, token: String) {
        self.suggest.shown.1.retain(|s| s.forget.as_deref() != Some(token.as_str()));
        self.suggest.round += 1;
        self.suggest.forgets_pending += 1;
        self.backend.request(Req::ForgetSearch(token));
    }

    /// One removal is done: once they all are, the list is asked for again, as replies
    /// dropped meanwhile left it behind what's typed.
    pub(super) fn on_search_forgotten(&mut self) {
        self.suggest.forgets_pending = self.suggest.forgets_pending.saturating_sub(1);
        if self.suggest.forgets_pending == 0 {
            let text = self.suggest.text.clone();
            self.suggest(&text);
        }
    }

    /// Signed in or out: the last account's past searches go.
    pub(super) fn suggest_reset(&mut self) {
        self.suggest.shown = Default::default();
        self.suggest.round += 1;
    }

    /// What's in the box, as last told.
    pub(super) fn suggest_text(&self) -> &str {
        &self.suggest.text
    }

    /// The suggestions for `text`, as JSON for the app: `{terms: [{text, bold, forget}],
    /// hits: [{card, line}], link}`, `bold` the length of what's typed that each term starts
    /// with; `link`, in their place, what picking a link in the box does (`link_view`).
    pub(crate) fn suggestions_view(&self, text: &str, hide_explicit: bool) -> Value {
        if let Some(link) = self.link_view(text, hide_explicit) {
            return json!({ "terms": [], "hits": [], "link": link });
        }
        let (query, terms, hits) = &self.suggest.shown;
        if *query != text.trim() {
            return json!({ "terms": [], "hits": [] });
        }
        json!({
            "terms": terms.iter().map(|s| json!({ "text": s.text, "bold": bold(&s.text, query), "forget": s.forget })).collect::<Vec<_>>(),
            "hits": hits.iter().map(|c| json!({ "card": c, "line": hit_line(c) })).collect::<Vec<_>>(),
        })
    }
}

/// How many of a term's characters show bold: what's typed, when it starts with that, as
/// on music.youtube.com (`shell::suggestion_text`). In UTF-16 units, as the app counts.
fn bold(text: &str, typed: &str) -> usize {
    let n = text.chars().zip(typed.chars()).take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase())).count();
    if n == typed.chars().count() { text.chars().take(n).map(char::len_utf16).sum() } else { 0 }
}

/// A hit's line under its title (`shell::hit_line`).
fn hit_line(c: &Card) -> String {
    match &c.target {
        Target::Artist(_) if c.subtitle.is_empty() || c.subtitle == "Artist" => crate::tr!("ui-artist").to_string(),
        Target::Artist(_) => format!("{} • {}", crate::tr!("ui-artist"), c.subtitle),
        _ => c.subtitle.clone(),
    }
}
