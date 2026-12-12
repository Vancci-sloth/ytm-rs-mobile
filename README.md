<div align="center">
  <img src="assets/icon/icon.png" alt="App icon" width="96">
  <h1>Onii-Sound</h1>
  <p><strong>A YouTube Music client written in Rust, for the desktop and Android. A personal fork of <a href="https://github.com/grapedjuice/ytm-rs">ytm-rs</a>.</strong></p>
  <p>Expect large changes: this fork goes its own way and doesn't follow upstream's plans.</p>
</div>

<p align="center">
  <img src="docs/readme/v2/hero.jpg" alt="The app playing Espresso by Sabrina Carpenter with synced lyrics in the Apple Music theme, in front of the Home page, with the mini player floating over both" width="100%">
</p>

## Features

**Listening**
- **Your music feed:** Listen again, Quick picks, your mixes (My Supermix, Discover Mix and more) and mood filters, refreshed each time you open a page.
- **Explore and search:** new releases, charts, and search across songs, albums, artists and playlists.
- **Your library:** liked songs, saved albums and playlists, history and uploads. Upload your own songs from the Uploads tab or by dropping files on the window. Edit your own playlists, with a picture of your own as the cover. Turn on podcasts to see shows and episodes too.
- **Song lists:** drag songs to reorder the queue and your own playlists, or drop them on a playlist in the sidebar to add them. A find box narrows any list to the songs that match.
- **Playback:** queue, song radio, shuffle and Smart shuffle (songs like the one playing mixed in), repeat, autoplay, gapless playback, and crossfade that starts where a song's music ends, with the next track prefetched for instant skips. A-B repeat from a seek bar's right-click menu, a sleep timer, Skip silence at the end of a song, and the screen can stay on while music plays.
- **Sound:** volume normalization, a 10-band equalizer with presets, playback speed that keeps the pitch (or lets it go with the speed, like a record), and transpose.
- **Play on:** this computer's speakers or headphones, or AirPlay speakers on your network.
- **Sound quality:** songs play in Opus at about 256 kbps with YouTube Premium, the best stream YouTube offers, and Opus at about 130 kbps without it.
- **Songs, not music videos:** an official music video plays as its album recording, without the intros and skits, or switch to the video itself in Now playing.
- **Skip non-music parts:** jumps over talking, skits and sponsor breaks in music videos, as marked by SponsorBlock.
- **Recognize song** (experimental): the headphones button in the search box finds the song playing in another app.
- **Explicit songs:** marked with an E. Turn on Hide explicit songs to leave them out of lists, search, the queue and autoplay, and optionally use YouTube's Restricted Mode as well.
- **Downloads:** save any song as a tagged `.m4a` (AAC) or `.opus` file with cover art: YouTube's own audio, not re-encoded, at the best quality your account gets, with its lyrics inside (timed as LRC where the source has them). Albums and playlists can each go in their own folder, and a playlist kept downloaded downloads the songs added to it later too. Saved songs are marked in lists, listed in Library › Downloads and play offline.

**Lyrics and looks**
- **Karaoke lyrics:** word-by-word lyrics drawn the way the Better Lyrics extension draws them, from every Better Lyrics source, with automatic fallback, romanization, translations and per-song timing offsets.
- **Animated background:** the album art drifts and pulses with the music behind everything. Go full-screen, or hide the lyrics to see just the artwork. A visualizer can move along the bottom of Now playing.
- **30 themes:** 27 rebuilt from the [Better Lyrics community themes](https://github.com/better-lyrics/themes), such as Apple Music, Spicy, Spinning Record, reCover and Material 3, plus the app's own Onii-Sound and Classic looks and Fluent, in the style of Windows 11. Each one restyles the whole app, in light or dark mode, with real frosted glass where the theme has it. Use any bundled or installed font.
- **Your colours:** the accent can follow the theme or your system, or be any colour you pick. A `theme.conf` file can set every colour in the app, for tools like wallust and pywal to write. Zoom makes everything bigger or smaller.

**Together and across services**
- **Listen together:** start a jam, share the code or link, and up to 16 people hear the same song at the same moment. The host decides whether guests can add songs or control playback.
- **Transfer from Spotify:** bring playlists and Liked Songs over to YouTube Music in the background. Onii-Sound asks you when it isn't sure about a match and picks up where it left off if interrupted.
- **Last.fm, ListenBrainz and Discord:** scrobbling and Rich Presence.

**Desktop**
- System media controls with a seekable timeline, taskbar thumbnail buttons, close to tray (Wayland too) with a setting for a click on the tray icon to play or pause (Windows and macOS), opening when you sign in (in a window, minimized or in the tray), song notifications while the window is in the background, a choice of page to open on, a collapsible sidebar and screen-reader-accessible controls.
- The app draws its own title bar on Windows, so the window is one surface, and on Linux desktops that draw none. On Windows 11, Mica or Acrylic can show behind the window.
- **Your language:** the interface comes in 21 languages, and song titles, shelves and charts can follow your language and country.
- **Touch screens:** swipe to scroll pages and lyrics, and swipe the player bar up to open Now playing.
- **Mini player:** shrink the window to a small strip with the song and controls (Ctrl+M), or try the experimental pill that sits in a corner and opens on hover.
  Turn on Settings › Mini player › Swipe to a corner, then swipe diagonally with two fingers over the mini player to send it to a screen corner. Swipe straight across to stay on the same row, or up and down to stay on the same side.
  On Wayland, turn on Settings › Mini player › Keep on top on Wayland for corner swipes and pinning (it opens through XWayland).
- **System-wide media shortcuts:** play/pause, next, previous, volume and Recognize song work while another app is in front or the window is in the tray. Change them in Settings › Keyboard shortcuts.
- **Network:** your system's proxy or one of your own (HTTP, HTTPS or SOCKS5), and, signed in, a Backup stream for when YouTube stops songs on a VPN, both in Settings › Advanced.
- Automatic updates in the background for both the installed and portable versions, with release notes when an update is ready. Pick the Nightly channel for builds of the newest changes.

## Screenshots

<p align="center">
  <img src="docs/readme/v2/themes-grid.jpg" alt="Six of the 30 themes in Now playing: Onii-Sound, Apple Music, Material 3, Spicy, Spinning Record and reCover, each with synced lyrics" width="100%">
</p>

<p align="center">
  <img src="docs/readme/v2/features.jpg" alt="Light mode on the Home page, Listen together, the 10-band equalizer, the mini player, and the Last.fm and Discord connections in Settings" width="100%">
</p>

## Usage

| To… | Do this |
| --- | --- |
| **Sign in** | **Settings › Account › Sign in with Google.** Unlocks your feed, library, likes and history. Browsing and search work without it. If your account has more than one YouTube channel, pick one there too. |
| **Listen together** | Click **Listen together** in the sidebar, start a jam and share the code or link. Songs guests add play next, marked with who added them. The host sets how many each guest can have waiting (5 by default). |
| **Transfer from Spotify** | **Settings › Connections › Transfer from Spotify**, then sign in to Spotify to pick a playlist or Liked Songs, or paste a public playlist link without signing in. Matches Onii-Sound isn't sure about come to you for review before it creates a private playlist. |
| **Upload music** | **Library › Uploads › Upload music**, or drop MP3, M4A, FLAC, OGG or WMA files on the window. Title, artist, album and cover come from the file's tags. |
| **Download songs** | Open a song's menu and click **Download**. Files go to `Music\ytm-rs`; change this, the lyrics saved in the file and per-album or per-playlist folders in **Settings › Downloads**. |
| **Scrobble to Last.fm** | **Settings › Connections**, click **Connect** next to Last.fm, then allow Onii-Sound in your browser. Songs scrobble after half their length or four minutes. |
| **Send listens to ListenBrainz** | Copy your user token from [listenbrainz.org/settings](https://listenbrainz.org/settings/), then in **Settings › Connections** paste it under ListenBrainz and click **Connect**. For another ListenBrainz-compatible server, also enter its API address under **Server**. Songs count after half their length or four minutes. |
| **Change the theme** | **Settings › Themes**, click a theme card. Mode switches between light and dark, and Accent colour sets the highlight colour. |
| **Shape the sound** | **Settings › Equalizer** has the equalizer, **Settings › Sound** volume normalization and where the music plays, and **Settings › Playback** crossfade, gapless playback and the speed. |
| **Tune the lyrics** | **Settings › Lyrics** sets the source order, translation language and timing offsets. |

## Building from source

You need the [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/Vancci-sloth/ytm-rs-mobile.git
cd ytm-rs-mobile
```

<details open>
<summary><b>Windows</b></summary>

Install the MSVC C++ build tools, then:

```powershell
cargo build --release
```

The app is at `target\release\ytm-rs.exe`.

</details>

<details>
<summary><b>Linux</b> (Debian/Ubuntu package names)</summary>

```sh
sudo apt install build-essential pkg-config perl libasound2-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev libdbus-1-dev
cargo build --release
```

The app is at `target/release/ytm-rs`.

</details>

<details>
<summary><b>macOS</b></summary>

Install the Xcode command line tools (`xcode-select --install`), then build and wrap it in an app bundle:

```sh
cargo build --release
sh macos/bundle.sh target/release/ytm-rs "$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)" target/release
```

The app is at `target/release/ytm-rs.app`.

The app isn't notarized, so if you copy it to another Mac, macOS blocks it the first time it opens there. To allow it:

- **macOS 15 or later:** open the app once and close the warning. Then go to **System Settings → Privacy & Security**, scroll down to **Security**, click **Open Anyway** next to the message about ytm-rs, and confirm with your password.
- **macOS 14 or earlier:** right-click the app and pick **Open**.

Or, on any version, run:

```sh
xattr -dr com.apple.quarantine /Applications/ytm-rs.app
```

</details>

Last.fm needs `YTM_LASTFM_API_KEY` and `YTM_LASTFM_API_SECRET` set at build time; without them it's off. Get a key at [last.fm/api](https://www.last.fm/api/account/create).

### Listen together relay

The relay in `server/` is a separate Cloudflare Worker, also in Rust ([workers-rs](https://github.com/cloudflare/workers-rs)). You don't need it to build or run the app, which connects to the hosted relay. To run it locally, start `npx wrangler dev --local` in `server/` and launch the app with `YTM_JAM_SERVER=ws://127.0.0.1:8787`.

## Notes

- The interface and audio playback are native. Google and Spotify sign-in open temporary system webview windows (WebView2 on Windows).
- Lyrics come from the providers Better Lyrics uses (Better Lyrics, Unison, LRCLib and others), so availability depends on the track. Translations come from the lyrics when included, otherwise from Unison or Google Translate; machine translations and romanization can be rough.
- The first song after launch can take about 5 seconds to start while the app prepares YouTube's player. After that, songs start instantly.
- Premium-only and age-restricted songs play through your signed-in account. With YouTube Premium they play natively; without it, age-restricted songs fall back to `yt-dlp`, which uses Node.js. If Node.js isn't installed, Onii-Sound downloads it once (about 35 MB) the first time it's needed.
- No audio goes through the Listen together relay. It only passes along what's playing and where; every listener streams the song from YouTube Music themselves.
- Themes are native translations of CSS themes, so some details differ from the originals. Fonts that can't be redistributed (SF Pro, Spotify's) are replaced with the closest open fonts.
- Onii-Sound is an unofficial client. Changes to YouTube Music or third-party services can affect playback, sign-in or lyrics.

## License

Licensed under [GPL-3.0](LICENSE), like the original.

## Acknowledgements

- [ytm-rs](https://github.com/grapedjuice/ytm-rs) by grapedjuice and [its contributors](https://github.com/grapedjuice/ytm-rs/graphs/contributors), which this fork is based on.
- [egui](https://github.com/emilk/egui) for the interface, [rodio](https://github.com/RustAudio/rodio) and Symphonia for audio.
- Browsing, search and your library come straight from YouTube Music's own web API, the one music.youtube.com uses.
- Signed-in stream URLs are decoded with yt-dlp's [EJS](https://github.com/yt-dlp/ejs) solver running in QuickJS.
- Listen together runs on a small relay built with [workers-rs](https://github.com/cloudflare/workers-rs) on Cloudflare Durable Objects.
- The animated background is based on Kawarp from [Better Lyrics](https://github.com/better-lyrics), and the theme presets are adapted from the Better Lyrics theme store, with credit to each theme's creators.
- Recognize song fingerprints audio with code from [SongRec](https://github.com/marin-m/SongRec) (GPL-3.0).
- Fonts: Inter, DM Sans, Google Sans Flex, Figtree and Instrument Sans (SIL OFL 1.1). The icons are Onii-Sound's own (`mobile/tools/onii_icons`).
