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

/// Signing in by pasting browser cookies, when the sign-in page doesn't work: the Cookie
/// header as pasted from the browser's developer tools, without an optional `Cookie:`
/// prefix or outer quotes. Cookies hold no spaces, and a one-line paste box turns line
/// breaks into spaces, so a header copied over several lines is put back together at each
/// space: with `; ` where a new cookie (`name=…`) starts, and as is where it broke inside one.
pub fn normalize_cookie_header(raw: &str) -> String {
    let mut header = unquote(raw.trim());
    if let Some((name, rest)) = header.split_once(':')
        && name.trim().eq_ignore_ascii_case("cookie")
    {
        header = unquote(rest.trim());
    }
    let mut out = String::new();
    for part in header.split(char::is_whitespace).filter(|p| !p.is_empty()) {
        let new_cookie = part.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)));
        if new_cookie && !out.is_empty() && !out.ends_with(';') {
            out.push(';');
        }
        if out.ends_with(';') {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

/// `s` without a pair of outer quotes (a lone quote stays).
fn unquote(s: &str) -> &str {
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).map_or(s, str::trim)
}

/// Spotify's pasted sign-in: a raw `sp_dc` value, or a `sp_dc=…` / full `Cookie:` header snippet.
pub fn normalize_spotify_sp_dc(raw: &str) -> String {
    let header = normalize_cookie_header(raw);
    if let Some(val) = header.split(';').find_map(|part| part.trim().strip_prefix("sp_dc=")) {
        return val.trim().to_owned();
    }
    header
}

#[cfg(test)]
mod tests {
    use super::{Site, header_pairs, normalize_cookie_header, normalize_spotify_sp_dc};

    #[test]
    fn cookie_header_strips_optional_header_prefix() {
        assert_eq!(normalize_cookie_header("  SAPISID=abc; SID=xyz  "), "SAPISID=abc; SID=xyz");
        assert_eq!(normalize_cookie_header("Cookie: SAPISID=abc; SID=xyz"), "SAPISID=abc; SID=xyz");
        assert_eq!(normalize_cookie_header("cookie:  SAPISID=abc "), "SAPISID=abc");
    }

    #[test]
    fn cookie_header_pasted_over_several_lines_is_joined() {
        assert_eq!(normalize_cookie_header("SAPISID=abc\nSID=def"), "SAPISID=abc; SID=def");
        // As the one-line paste box hands it over: line breaks turned into spaces.
        assert_eq!(normalize_cookie_header("SAPISID=abc SID=def"), "SAPISID=abc; SID=def");
        assert_eq!(normalize_cookie_header("SAPISID=ab cd;  SID=def ; X=1"), "SAPISID=abcd; SID=def; X=1");
        assert_eq!(normalize_cookie_header("SAPISID=abc;\r\nSID=def;\n__Secure-1PAPISID=ghi"), "SAPISID=abc; SID=def; __Secure-1PAPISID=ghi");
        assert_eq!(normalize_cookie_header("Cookie:\n  SAPISID=abc\n\n  SID=def\n"), "SAPISID=abc; SID=def");
        // A line break inside a value or before a `;` joins as is.
        assert_eq!(normalize_cookie_header("SAPISID=ab\ncd; SID=def"), "SAPISID=abcd; SID=def");
        assert_eq!(normalize_cookie_header("SAPISID=abc\n; SID=def"), "SAPISID=abc; SID=def");
    }

    #[test]
    fn cookie_header_drops_only_a_pair_of_outer_quotes() {
        assert_eq!(normalize_cookie_header("\"SAPISID=abc; SID=def\""), "SAPISID=abc; SID=def");
        assert_eq!(normalize_cookie_header("Cookie: \"SAPISID=abc\""), "SAPISID=abc");
        assert_eq!(normalize_cookie_header("SAPISID=abc; X=\"q\""), "SAPISID=abc; X=\"q\"");
        assert_eq!(normalize_cookie_header("X=\"q"), "X=\"q");
    }

    #[test]
    fn spotify_sp_dc_accepts_raw_value_or_cookie_header() {
        assert_eq!(normalize_spotify_sp_dc("  aqc123  "), "aqc123");
        assert_eq!(normalize_spotify_sp_dc("sp_dc=aqc123"), "aqc123");
        assert_eq!(normalize_spotify_sp_dc("Cookie: sp_t=foo; sp_dc=aqc123; sp_landing=bar"), "aqc123");
    }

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
