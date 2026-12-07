//! What the Google and Spotify sign-ins are, wherever their page shows: the desktop's
//! webview window (`login.rs`) or the phone's WebView. Where each starts, where it lands
//! once signed in, and what of the browser's cookies the app takes from there.

/// Which sign-in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// youtube.com, for YouTube Music.
    Google,
    /// open.spotify.com, for the Spotify transfer.
    Spotify,
}

impl Site {
    /// The window's title.
    pub fn title(self) -> &'static str {
        match self {
            Site::Google => crate::tr!("login-youtube"),
            Site::Spotify => crate::tr!("transfer-sign-in-spotify"),
        }
    }

    pub fn start(self) -> &'static str {
        match self {
            Site::Google => "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F",
            Site::Spotify => "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
        }
    }

    /// Where the flow lands once signed in.
    pub fn home(self) -> &'static str {
        match self {
            Site::Google => "https://music.youtube.com/",
            Site::Spotify => "https://open.spotify.com/",
        }
    }

    /// The cookie that only a signed-in session has.
    fn session_cookie(self) -> &'static str {
        match self {
            Site::Google => "SAPISID",
            Site::Spotify => "sp_dc",
        }
    }

    /// What the app takes from the cookies the browser would send to `home`, once a page
    /// there has loaded: Google's as a `Cookie` header value for youtube.com, Spotify's
    /// `sp_dc` alone. None while signed out: landing there signed out also happens, and
    /// only a signed-in session has the session cookie (SAPISID, sp_dc).
    pub fn signed_in<'a>(self, cookies: impl IntoIterator<Item = (&'a str, &'a str)> + Clone) -> Option<String> {
        let (_, session) = cookies.clone().into_iter().find(|(name, _)| *name == self.session_cookie())?;
        Some(match self {
            Site::Spotify => session.to_owned(),
            Site::Google => cookies.into_iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; "),
        })
    }
}

pub enum Outcome {
    /// Google: the `Cookie` header value for youtube.com. Spotify: the `sp_dc` cookie's value.
    Cookie(String),
    Cancelled,
    Failed(String),
}

/// A `Cookie` header value's pairs (`a=1; b=2`), as the phone's WebView gives them.
#[cfg_attr(not(ytm_mobile), allow(dead_code))]
pub fn header_pairs(header: &str) -> Vec<(&str, &str)> {
    header.split(';').filter_map(|kv| kv.trim().split_once('=')).filter(|(name, _)| !name.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::{Site, header_pairs};

    #[test]
    fn only_a_signed_in_session_signs_in_and_each_site_takes_its_own() {
        let out = header_pairs("PREF=f6=40; VISITOR_INFO1_LIVE=x");
        assert_eq!(Site::Google.signed_in(out.iter().copied()), None);
        let google = header_pairs("SID=a; SAPISID=b/c=; __Secure-3PSID=d");
        assert_eq!(Site::Google.signed_in(google.iter().copied()).as_deref(), Some("SID=a; SAPISID=b/c=; __Secure-3PSID=d"));
        let spotify = header_pairs("sp_t=1;sp_dc=token ; sp_key=2");
        assert_eq!(Site::Spotify.signed_in(spotify.iter().copied()).as_deref(), Some("token"));
        assert_eq!(Site::Spotify.signed_in(google.iter().copied()), None);
    }
}
