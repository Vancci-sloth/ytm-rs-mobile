//! App-side data types, parsed from YouTube Music's responses in `ytm.rs`.

#[derive(Clone, Debug, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Thumb {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

impl Thumb {
    /// UV rect that shows a centred square of this image, trimming the letterboxing of
    /// 4:3 video thumbnails and the sides of 16:9 ones.
    pub fn square_uv(&self) -> egui::Rect {
        use egui::{pos2, Rect};
        let ratio = if self.height > 0 { self.width as f32 / self.height as f32 } else { 1.0 };
        if ratio > 1.6 {
            let w = 1.0 / ratio;
            Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
        } else if ratio > 1.2 {
            // 16:9 picture inside a 4:3 frame: content is the middle 75% vertically.
            let w = 0.75 / ratio;
            Rect::from_min_max(pos2(0.5 - w / 2.0, 0.125), pos2(0.5 + w / 2.0, 0.875))
        } else {
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Link {
    pub name: String,
    /// Browse id (artist channel / album) when the name is clickable.
    pub id: Option<String>,
}

/// Whether another credit in the row has the same name as credit `i`: a name lookup
/// for it could answer with the other one's profile.
pub fn has_namesake(links: &[Link], i: usize) -> bool {
    let key = |l: &Link| l.name.trim().to_lowercase();
    let name = key(&links[i]);
    links.iter().enumerate().any(|(j, l)| j != i && key(l) == name)
}

/// A description's closing credit, as YouTube Music writes one under text that's
/// Wikipedia's: "From Wikipedia (https://…) under Creative Commons … (http://…)". Returns
/// the text above that line, and the line itself in pieces: each run of words with the
/// address that followed it in brackets, if one did. No pieces when there's no such line.
pub fn split_credit(text: &str) -> (&str, Vec<(&str, Option<&str>)>) {
    let text = text.trim_end();
    let start = text.rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    if !line.contains("wikipedia.org/") {
        return (text, Vec::new());
    }
    let mut parts = Vec::new();
    let mut rest = line;
    while let Some(open) = ["(https://", "(http://"].iter().filter_map(|p| rest.find(p)).min() {
        // An article's address can have brackets of its own ("Prince_(musician)").
        let mut depth = 0usize;
        let close = rest[open..].char_indices().find_map(|(i, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(open + i)
        });
        let Some(close) = close else { break };
        parts.push((rest[..open].trim(), Some(&rest[open + 1..close])));
        rest = &rest[close + 1..];
    }
    if parts.is_empty() {
        return (text, parts);
    }
    if !rest.trim().is_empty() {
        parts.push((rest.trim(), None));
    }
    (text[..start].trim_end(), parts)
}

#[cfg(test)]
mod wiki_credit_tests {
    use super::split_credit;

    #[test]
    fn wikipedia_credit_comes_off_the_end_in_pieces() {
        let d = "A singer.\nBorn in 1977.\n\nFrom Wikipedia (https://en.wikipedia.org/wiki/Shakira) under Creative Commons Attribution CC-BY-SA 3.0 (http://creativecommons.org/licenses/by-sa/3.0/legalcode)\n";
        let (body, parts) = split_credit(d);
        assert_eq!(body, "A singer.\nBorn in 1977.");
        assert_eq!(
            parts,
            vec![
                ("From Wikipedia", Some("https://en.wikipedia.org/wiki/Shakira")),
                ("under Creative Commons Attribution CC-BY-SA 3.0", Some("http://creativecommons.org/licenses/by-sa/3.0/legalcode")),
            ]
        );
    }

    #[test]
    fn an_address_with_brackets_stays_whole() {
        let (body, parts) = split_credit("Bio\n\nFrom Wikipedia (https://en.wikipedia.org/wiki/Prince_(musician)) under CC (http://c.org/x).");
        assert_eq!(body, "Bio");
        assert_eq!(parts[0], ("From Wikipedia", Some("https://en.wikipedia.org/wiki/Prince_(musician)")));
        assert_eq!(parts[2], (".", None));
    }

    #[test]
    fn text_without_a_credit_is_left_alone() {
        assert_eq!(split_credit("Shaggy aka Mr. Boombastic O.D."), ("Shaggy aka Mr. Boombastic O.D.", Vec::new()));
        // A link to Wikipedia in someone's own words isn't the credit line.
        let own = "Read more at wikipedia.org/wiki/Me";
        assert_eq!(split_credit(own), (own, Vec::new()));
        // Nor is a line cut off before its address closed.
        let cut = "Bio\nFrom Wikipedia (https://en.wikipedia.org/wiki/Sh";
        assert_eq!(split_credit(cut), (cut, Vec::new()));
    }
}

#[cfg(test)]
mod artist_link_tests {
    use super::Link;

    #[test]
    fn an_unlinked_namesake_of_a_linked_credit_is_not_looked_up() {
        let link = |name: &str, id: Option<&str>| Link { name: name.into(), id: id.map(Into::into) };
        let row = [link("Nova", Some("UCnova")), link("Ash", None), link(" nova ", None)];
        assert!(super::has_namesake(&row, 2), "the unlinked Nova would open the linked one's profile");
        assert!(!super::has_namesake(&row, 1), "a name of its own is still looked up");
        assert!(!super::has_namesake(&[link("Nova", None)], 0));
    }
}

#[derive(Clone, Debug, Default, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artists: Vec<Link>,
    pub album: Option<Link>,
    /// Seconds; unknown for some home-feed items until playback reports it.
    pub duration: Option<u32>,
    pub thumbs: Vec<Thumb>,
    pub track_nr: Option<u16>,
    /// Play count, as YouTube Music shows it on artist pages and in search.
    pub plays: Option<u64>,
    /// An official music video (not the song), which plays its song version instead
    /// when one is found and that's switched on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub music_video: bool,
    /// A video to show, not a song: an official music video or any other upload (a
    /// channel's own video of a song, a live performance).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub video: bool,
    /// Marked explicit (the "E" badge), which can be hidden.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explicit: bool,
    /// The video this song stands in for: a video liked on YouTube shows in Liked Music
    /// as the song YouTube Music matched it to, and the like is the video's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands_for: Option<String>,
}

impl Track {
    pub fn artist_line(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// Whether there's a video to show. Saved before `video` was, an official music video
    /// only says `music_video`.
    pub fn has_video(&self) -> bool {
        self.video || self.music_video
    }

    pub fn first_artist_id(&self) -> Option<&str> {
        self.artists.iter().find_map(|a| a.id.as_deref())
    }
}

/// Smallest thumbnail at least `min_px` wide (falls back to the largest).
pub fn pick_thumb(thumbs: &[Thumb], min_px: u32) -> Option<&Thumb> {
    let square_side = |t: &&Thumb| square_crop_px(t.width, t.height).map_or(t.width, |(_, _, side)| side);
    thumbs.iter().filter(|t| square_side(t) >= min_px).min_by_key(square_side).or_else(|| thumbs.iter().max_by_key(square_side))
}

/// The square region of a `w × h` image that [`Thumb::square_uv`] shows, as
/// `(x, y, side)` in pixels: `None` when the image already is that square (or close
/// enough that nothing shows). Image work that doesn't run through a texture's UV —
/// the backdrop's colours — crops with this first, so what it reads matches the
/// sleeve the sleeve crops in flight.
pub fn square_crop_px(w: u32, h: u32) -> Option<(u32, u32, u32)> {
    let ratio = if h > 0 { w as f32 / h as f32 } else { 1.0 };
    let side = if ratio > 1.6 {
        // A 16:9 picture: its middle square, the sides off.
        h
    } else if ratio > 1.2 {
        // 16:9 picture inside a 4:3 frame: content is the middle 75% vertically.
        (h as f32 * 0.75) as u32
    } else {
        return None;
    };
    Some(((w - side) / 2, (h - side) / 2, side.max(1)))
}

/// The size to fetch an image at for `px` pixels: rounded up to a few fixed steps, so
/// resizing the window doesn't fetch a new size every frame and small covers (rows,
/// sidebar, player bar) share one download.
pub fn fetch_px(px: u32) -> u32 {
    const STEPS: [u32; 9] = [60, 120, 180, 240, 360, 544, 720, 960, 1200];
    STEPS.into_iter().find(|&s| s >= px).unwrap_or(1200)
}

pub fn pick(thumbs: &[Thumb], min_px: u32) -> Option<&str> {
    pick_thumb(thumbs, min_px).map(|t| t.url.as_str())
}

/// A YouTube video thumbnail's largest size (1280×720), for one listed smaller. Not every
/// video has one that big: it fails to load, and the one listed stays.
pub fn ytimg_max(url: &str) -> Option<String> {
    let id = url.split_once("i.ytimg.com/vi/")?.1.split('/').next().filter(|id| !id.is_empty())?;
    Some(format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg"))
}

/// Ask Google's image CDN for a specific size (`=w226-h226…` / `=s120` suffixes), so
/// thumbnails are sharp at the size drawn without downloading huge originals.
pub fn sized(url: &str, px: u32) -> String {
    if (url.contains("googleusercontent.com") || url.contains("ggpht.com"))
        && let Some(i) = url.rfind('=')
    {
        // A square one that asked to be cropped to fill (`-p`, `-c`; artist photos are
        // often portrait) keeps that, or it comes back its own shape and is drawn
        // stretched into the square.
        let crop = square_crop(&url[i + 1..]);
        return format!("{}=w{px}-h{px}{}-l90-rj", &url[..i], if crop { "-p" } else { "" });
    }
    url.to_owned()
}

/// Whether image options like `w120-h120-p-l90-rj` or `s120-c-k-no` ask for a square crop.
fn square_crop(opts: &str) -> bool {
    let parts: Vec<&str> = opts.split('-').collect();
    if !parts.iter().any(|p| *p == "p" || *p == "c") {
        return false;
    }
    let num = |prefix: char| parts.iter().find_map(|p| p.strip_prefix(prefix)?.parse::<u32>().ok());
    parts.iter().any(|p| p.strip_prefix('s').is_some_and(|n| n.parse::<u32>().is_ok())) || matches!((num('w'), num('h')), (Some(w), Some(h)) if w == h)
}

#[cfg(test)]
mod sized_tests {
    use super::{pick_thumb, sized, ytimg_max, Thumb};

    #[test]
    fn pick_thumb_uses_the_square_crop_size() {
        let thumbs = [
            Thumb { url: "small-square".into(), width: 480, height: 480 },
            Thumb { url: "large-wide".into(), width: 1280, height: 720 },
        ];
        assert_eq!(pick_thumb(&thumbs, 600).map(|t| t.url.as_str()), Some("large-wide"));
    }

    #[test]
    fn a_video_thumbnail_has_a_biggest_size() {
        let listed = "https://i.ytimg.com/vi/3JBKp0YbSEc/hq720.jpg?sqp=-oaymwEKCNUGEN8DIABIWg&rs=AMzJL3mWm";
        assert_eq!(ytimg_max(listed).as_deref(), Some("https://i.ytimg.com/vi/3JBKp0YbSEc/maxresdefault.jpg"));
        assert_eq!(ytimg_max("https://lh3.googleusercontent.com/abc=w544-h544"), None);
    }

    #[test]
    fn square_crops_stay_cropped() {
        let base = "https://yt3.ggpht.com/abc";
        assert_eq!(sized(&format!("{base}=w120-h120-p-l90-rj"), 544), format!("{base}=w544-h544-p-l90-rj"));
        assert_eq!(sized(&format!("{base}=s88-c-k-c0x00ffffff-no-rj"), 544), format!("{base}=w544-h544-p-l90-rj"));
        // Album art doesn't ask, and a wide banner isn't squared.
        assert_eq!(sized("https://lh3.googleusercontent.com/x=w120-h120-l90-rj", 544), "https://lh3.googleusercontent.com/x=w544-h544-l90-rj");
        assert_eq!(sized("https://lh3.googleusercontent.com/x=w1440-h600-p-l90-rj", 544), "https://lh3.googleusercontent.com/x=w544-h544-l90-rj");
    }
}

/// What a card or shelf item opens.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    Song(Track),
    Album(String),
    Playlist(String),
    Artist(String),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Card {
    pub title: String,
    pub subtitle: String,
    pub thumbs: Vec<Thumb>,
    pub target: Target,
    /// Artists are shown as circles.
    pub round: bool,
    /// Artists named in the subtitle; clicking one opens their page.
    pub links: Vec<Link>,
    /// A song card's album, from its menu: the card's own text doesn't name it, so its
    /// song doesn't have it (an album without a name would show blank wherever it went).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ShelfKind {
    /// Square/round cards in one horizontal row.
    Cards(Vec<Card>),
    /// Song rows laid out in columns of `rows` (Quick picks).
    Songs { tracks: Vec<Track>, rows: usize },
}

/// How YouTube Music's own app lays a shelf of cards out, where there's a look for it (a
/// phone's Home). Told by what the shelf is, not by its title, which comes in the language
/// asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ShelfLook {
    /// Cards in one row.
    #[default]
    Row,
    /// Speed dial: squares in pages of nine, their names on them.
    Dial,
    /// Playlists, each a panel with its first songs (From your library, From the community).
    Panels,
    /// Daily discover: pictures the width of the screen, their names on them.
    Wide,
}

/// What a shelf's heading offers beside its title.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ShelfMore {
    /// Play all: what the shelf holds, in order.
    PlayAll,
    /// The whole of it, on a page of its own.
    Library,
    NewReleases,
    /// A Moods & genres category, by its browse params.
    Mood(String),
    Artist(String),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shelf {
    pub title: String,
    /// Small line above the title ("GRAPE JUICE" on Listen again).
    pub strapline: Option<String>,
    pub strap_thumb: Option<String>,
    /// Listen again: its thumbnail is the account's own channel. Told by that, not the
    /// title, which comes in the language asked for.
    #[serde(default)]
    pub own: bool,
    #[serde(default)]
    pub look: ShelfLook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<ShelfMore>,
    /// The speed dial shelf (Listen again): told by its More button or its title opening
    /// `FEmusic_listen_again`, or by coming as the newer grid of squares (`look` is then
    /// `Dial`), not the title, which comes translated. The desktop draws it in two rows
    /// when it arrives as cards.
    #[serde(default)]
    pub speed_dial: bool,
    pub kind: ShelfKind,
}

/// Which of Home's shelves is Quick picks: by its title in English (`hl`, Settings › Song
/// info), and in another language ("Schnellauswahl", "曲のミックス") as the first shelf of song rows.
pub fn quick_picks(shelves: &[Shelf], hl: &str) -> Option<usize> {
    let rows = |s: &Shelf| matches!(s.kind, ShelfKind::Songs { .. });
    if hl == crate::locale::ENGLISH.hl {
        return shelves.iter().position(|s| s.title == "Quick picks");
    }
    shelves.iter().position(rows)
}

/// A Home shelf's title, translated where it's one of YouTube Music's own.
pub fn shelf_title(title: &str) -> &str {
    match title {
        "Listen again" => crate::tr!("nav-listen-again"),
        "Quick picks" => crate::tr!("nav-quick-picks"),
        "Your mixes" => crate::tr!("nav-your-mixes"),
        _ => browse_label(title),
    }
}

/// Translate standard browse labels while keeping YouTube's titles and filter params intact.
pub fn browse_label(title: &str) -> &str {
    match title {
        "Moods & genres" => crate::tr!("nav-mood-genres"),
        "Podcasts" => crate::tr!("nav-podcasts"),
        "Moods & moments" => crate::tr!("mood-group-moments"),
        "Genres" => crate::tr!("mood-group-genres"),
        "Autumn" => crate::tr!("mood-autumn"),
        "Chill" => crate::tr!("mood-chill"),
        "Commute" => crate::tr!("mood-commute"),
        "Energize" => crate::tr!("mood-energize"),
        "Feel good" => crate::tr!("mood-feel-good"),
        "Focus" => crate::tr!("mood-focus"),
        "Gaming" => crate::tr!("mood-gaming"),
        "Party" => crate::tr!("mood-party"),
        "Relax" => crate::tr!("mood-relax"),
        "Romance" => crate::tr!("mood-romance"),
        "Sad" => crate::tr!("mood-sad"),
        "Sleep" => crate::tr!("mood-sleep"),
        "Summer" => crate::tr!("mood-summer"),
        "Winter" => crate::tr!("mood-winter"),
        "Workout" => crate::tr!("mood-workout"),
        "African" => crate::tr!("genre-african"),
        "Arabic" => crate::tr!("genre-arabic"),
        "Blues" => crate::tr!("genre-blues"),
        "Bollywood & Indian" => crate::tr!("genre-bollywood"),
        "Classical" => crate::tr!("genre-classical"),
        "Country & Americana" => crate::tr!("genre-country"),
        "Dance & electronic" => crate::tr!("genre-dance"),
        "Decades" => crate::tr!("genre-decades"),
        "Family" => crate::tr!("genre-family"),
        "Folk & acoustic" => crate::tr!("genre-folk"),
        "German hip-hop" => crate::tr!("genre-german-hip-hop"),
        "German pop" => crate::tr!("genre-german-pop"),
        "Hip-hop" => crate::tr!("genre-hip-hop"),
        "Indie & alternative" => crate::tr!("genre-indie"),
        "J-Pop" => crate::tr!("genre-j-pop"),
        "Jazz" => crate::tr!("genre-jazz"),
        "K-Pop" => crate::tr!("genre-k-pop"),
        "Latin" => crate::tr!("genre-latin"),
        "Mandopop & cantopop" => crate::tr!("genre-mandopop"),
        "Metal" => crate::tr!("genre-metal"),
        "Pop" => crate::tr!("genre-pop"),
        "R&B & soul" => crate::tr!("genre-rnb"),
        "Reggae & caribbean" => crate::tr!("genre-reggae"),
        "Rock" => crate::tr!("genre-rock"),
        "Schlager" => crate::tr!("genre-schlager"),
        "Soundtracks & musicals" => crate::tr!("genre-soundtracks"),
        "Throwback" => crate::tr!("home-throwback"),
        "Song mixes" => crate::tr!("home-song-mixes"),
        _ => title,
    }
}

#[cfg(test)]
mod quick_picks_tests {
    use super::{quick_picks, Shelf, ShelfKind};

    fn shelf(title: &str, songs: bool) -> Shelf {
        let kind = if songs { ShelfKind::Songs { tracks: vec![], rows: 4 } } else { ShelfKind::Cards(vec![]) };
        Shelf { title: title.into(), strapline: None, strap_thumb: None, own: false, look: Default::default(), more: None, speed_dial: false, kind }
    }

    #[test]
    fn quick_picks_by_title_or_else_the_first_song_rows() {
        assert_eq!(quick_picks(&[shelf("Listen again", false), shelf("Covers", true), shelf("Quick picks", true)], "en"), Some(2));
        // In English, song rows by another name aren't it.
        assert_eq!(quick_picks(&[shelf("Listen again", false), shelf("Covers", true)], "en"), None);
        assert_eq!(quick_picks(&[shelf("もう一度聴く", false), shelf("曲のミックス", true), shelf("カバー", true)], "ja"), Some(1));
        assert_eq!(quick_picks(&[shelf("Mixed for you", false)], "ja"), None);
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Chip {
    pub title: String,
    /// Browse params selecting this mood; `None` clears the filter.
    pub params: Option<String>,
    pub selected: bool,
}
