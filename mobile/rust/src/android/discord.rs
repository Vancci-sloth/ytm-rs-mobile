//! Discord Rich Presence needs the Discord desktop app, so Android has none. This keeps
//! the one type the backend shares with it: an artist's picture for the status.

#[derive(Clone, Debug, PartialEq)]
pub struct Badge {
    pub name: String,
    pub url: String,
}
