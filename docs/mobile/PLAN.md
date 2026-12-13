# Android app: plan

Goal: the same app as the desktop one, on Android. Same screens, same behavior, same
look (themes, karaoke lyrics, animated background, glass), changed only where a phone
forces it (touch instead of hover and right-click, a narrow screen). Fidelity comes
before effort: when a shortcut would make the phone app behave or look differently,
the longer way is taken.

The screen-by-screen specification is [ui-spec.md](ui-spec.md).

## How it's built

```
mobile/
├── rust/                 the core: a library built from the desktop's own src/
│   ├── src/lib.rs        includes ../../src/*.rs as they are (no copies)
│   ├── src/android/      Android versions of desktop-only modules (sign-in windows,
│   │                     Discord, opening links, Turnstile)
│   ├── src/api.rs        what the app calls (UniFFI): start, request, audio, tr…
│   ├── src/wire.rs       backend::Req/Resp and audio commands/events as JSON
│   ├── src/play.rs       the shared player (src/player) as the app drives it, and its
│   │                     session kept across launches
│   ├── src/look.rs       a theme and Settings › Appearance resolved by the desktop's
│   │                     theme.rs into colours, corners, faces and timings
│   ├── src/shell.rs      the app's frame: the page, the way back (src/nav.rs),
│   │                     Settings and Now playing over it
│   ├── src/stage.rs      what the core draws itself with the desktop's code, on a
│   │                     surface the app hands it: the backgrounds (src/scene.rs, the
│   │                     Kawarp shader) and the karaoke lyrics (src/ui/karaoke.rs)
│   ├── src/cast_tls.rs   rustls for Cast (the desktop uses the platform's TLS)
│   ├── vendor/           rquickjs-sys with Android bindings
│   ├── bindgen/          writes the Kotlin bindings from the built library
│   └── build.sh          builds the core into the Expo module
└── app/                  the Expo app (React Native)
    ├── core/             the core's state for screens (player, frame, position)
    ├── ui/               the frame: top bar, tabs, player bar, Now playing, snackbar
    ├── screens/          the pages
    ├── theme/            the look for screens (ThemeProvider, ForceDark) and the
    │                     desktop's colour arithmetic (egui's Color32, theme.rs)
    └── modules/ytm-core/ the native module: Kotlin around the UniFFI bindings, the
                          playback service with its media session (CoreHost,
                          PlaybackService, CorePlayer), and the surfaces the core
                          draws on (StageView)
```

- **One source of truth.** The core compiles the desktop's files directly. A fix in
  `src/backend.rs` reaches both apps. Where a shared file must differ on Android it
  says so with `#[cfg(ytm_mobile)]`, which only the core's build sets.
- **Audio stays in Rust.** The phone plays through the desktop's engine (rodio on
  AAudio), so gapless, crossfade, normalization, the equalizer, speed, pitch, reverb
  and the visualizer are the same. Android only adds what a phone needs around it: a
  foreground service and a MediaSession (notification, lock screen, headphones).
- **App logic moves into Rust, not into TypeScript.** Rewriting it in TypeScript would
  drift; it moves out of `src/ui/` into headless Rust modules that both the desktop UI
  and the phone use, with their tests. `src/player/` is the first: the queue, shuffle
  and Smart shuffle, repeat, what plays next, gapless staging, song versions and music
  videos, where long tracks were left, the session and the sleep timer. What it needs
  of an interface (a toast, the media controls, lyrics for the song now playing) it
  asks for as `player::Effect`s, which the desktop window does and the phone gets as
  events. Listen together's room is `src/player/jam.rs`: the host sending its playback,
  guests following it and asking it for what they'd change, By listener's turns. Undo
  is still in `src/ui/`.
- **Looks come from the same data.** Themes are resolved from the same presets
  (`assets/themes/presets`), translations from the same `locales/`, fonts from the same
  files in `assets/`.

## Milestones

1. **Pipeline** — the core builds for Android, the app calls it, a search returns
   songs and one plays through the Rust engine on the emulator. *(done)*
2. **Player core in Rust** — move queue, shuffle, playback decisions, session restore
   and settings out of `src/ui/` into shared modules; desktop keeps passing its tests.
   *(done: `src/player/`; the phone plays through it)*
3. **Playback on a phone** — foreground service, MediaSession, notification and lock
   screen controls, audio focus, headphones unplugged, Bluetooth buttons. *(done: what
   the controls are told, and when, is the desktop's `player::media`; what they ask for
   goes through the core as the desktop's media keys do)*
4. **Theme engine and fonts** — presets resolved to tokens over FFI; fonts loaded.
   *(done: `mobile/rust/src/look.rs` runs the desktop's `theme.rs` for dark and light
   pages, with the cover's accent from `art.rs` and the phone's Material You accent in
   place of Windows'; the app's `theme/` hands it to screens and does the desktop's
   colour arithmetic; the bundled faces are embedded with expo-font, one family per
   file. Accent colour › From file reads as the theme's: no theme.conf on a phone)*
5. **Shell and navigation** — the app's frame on a phone, player bar, Now playing.
   *(done: pages, the way back and forward and the page to open on are `src/nav.rs`,
   shared with the desktop window; `mobile/rust/src/shell.rs` keeps the frame as the
   desktop's `go` and `nav_back` do. The app draws the phone shell of ui-spec §1.13: top
   bar, tabs, the player bar with its seekable line and transport, the snackbar, Now
   playing sliding up behind the bar in the stacked layout with its Up next panel. The
   panel keeps 55% of the height where the desktop keeps 600 points. The background and
   Lyrics came with 7. Since then the phone's frame follows YouTube Music's Android app,
   which is what a thumb expects, with what's ours kept: Now playing is the big cover,
   the title at its left with the heart, the song's actions as a row of pills, the seek
   line and transport, and Up next / Lyrics / Related / Comments as tabs at the bottom
   whose panel comes up while the cover shrinks beside the title; the player bar is the
   mini player only; a song's or card's menu is a sheet from the bottom; an album, a
   playlist or an artist starts with its picture under the top bar; the tabs are Home /
   Search / Library / Listen together, Explore's shelves standing under Search's box.
   The measures are that app's too, read off a phone beside ours and kept in the
   YouTube Music theme's preset where a theme can change them: a menu is a floating
   sheet and a question two equal pills; a Settings choice opens a dialog of radios;
   Settings has the whole screen, its rows flat with a line between them and Material
   switches, a row pressed anywhere; Library puts the chip picked first behind one that
   clears it, lists in rows or in a grid of two covers, and makes a playlist from the
   New pill; History is a page of its own under the days' headings; the lyrics start at
   the left; and YouTube answers in the phone's language until another is picked)*
6. **Content screens** — Home, Explore, Search, Library, album, artist, playlist,
   queue, with every menu action. *(done for what works signed out:
   `mobile/rust/src/content.rs` keeps what the pages load, page in and play as the
   desktop's `App` does, over the shared `lists.rs` (moved out of `src/ui/`) and `find.rs`
   (its headless half moved out of `src/ui/find.rs`), and hands each page to the app as
   JSON; the song and card menus are its rows, with the desktop's acts. Home with its
   chips, Quick picks and the feed paging in; Explore and its moods; search with Show all
   paging in; albums and playlists with find and sort; artists with their releases paging
   in; Library's tabs, which ask to sign in. Still to come: the account's own (likes,
   library tabs, adding to playlists, subscribing) with sign-in (8), and Downloads (10,
   done). Search's YT Music, Library and Uploads tabs came later, while signed in, each asked for once picked; the search box's suggestions
   (`mobile/rust/src/content/suggest.rs`), the account's past searches first, each with
   its trash button, then the songs, artists and albums the words likely mean; and a
   song menu's Song info, with its credits. Up next as the desktop's queue
   (`mobile/rust/src/content/queue.rs`): Playing from, the Autoplay check, and a queued
   song's menu with Play next and Remove from queue, its Undo putting it back. A song
   menu's Remove from playlist, on a row of your own playlist or a queued song played
   from one, its Undo putting the row back before YouTube Music is told. An upload's
   menu ends with Delete upload, asked first. A YouTube Music or YouTube link in the search
   box (`mobile/rust/src/content/link.rs`) shows what picking it does in place of
   suggestions, a song's with its song, and opens its page, plays it from its time, or
   takes a jam's code to Listen together. The app opens such links, and jam invites
   (`ytm-rs://jam/…` and the share page), as the desktop does the ones it's launched with
   (`deeplink`): opened with one, that's what plays instead of last session's song. Now playing's Related
   panel came later (`mobile/rust/src/content/related.rs`, `mobile/app/ui/Related.tsx`):
   the song's similar songs as rows, its playlists and artists as cards. Selecting rows
   came later (`mobile/rust/src/content/select.rs`): a list's Select, next to its Sort, has
   a tap pick a row (a tick and a tint), and a bar over the list's foot does what the
   desktop's does with the picks: Add to playlist, Remove from playlist on your own, Like
   or Remove like, Add to queue, Download, Select all or none, and Done; Back ends it, as
   Escape does. Dragging rows came with it (`mobile/app/ui/rowDrag.tsx`): your own
   playlist's rows, while it isn't found in or sorted, and Up next's, but in someone else's
   jam, by a grip at each row's start, since a finger's drag elsewhere scrolls; the row
   dims where it was, a copy follows the finger, a line shows where it lands, and the list
   scrolls near its edges, as `row_drag.rs` does. The playlist's move goes to YouTube
   Music as the desktop's `PlaylistMove`)*
7. **Karaoke and background** — the renderer and Kawarp shader, frame for frame.
   *(done: the core draws them itself, with the desktop's code, through OpenGL ES on a
   surface the app hands it (`mobile/rust/src/stage.rs`, `StageView`): a thread per
   surface with its own egui and `egui_glow`, drawing at the screen's rate while
   something moves and not otherwise. The pages' and Now playing's backgrounds are
   `src/scene.rs`, moved out of `src/ui/shell.rs` and `nowplaying.rs` and drawn by both
   apps, with Settings › Appearance's background choices kept in look.json. The Lyrics
   tab is `src/ui/karaoke.rs` as it is, with `lyric_prefs.rs` (now also the decorations
   and what extras to ask for) and the core asking for the song's lyrics as the
   desktop's `refresh_lyrics` does; touches reach egui (a tap seeks, a drag scrolls and
   coasts, a long press asks for the line's menu, which the app pops up with the core's
   rows). A theme's cover filling the screen (`nowplaying::backdrop`) goes between two
   of the core's surfaces, the background under it and the scrim, glow and visualizer
   over it, the app drawing the cover cropped to the screen, darkened as the desktop
   tints it and crossfading to the next song's where the theme does. The break chip
   doesn't frost what's behind it, as Frosted glass doesn't (Settings): the lyrics are a
   surface of their own over the background's, so the chip has nothing under it to blur
   short of drawing the background twice, once more on the lyrics' surface. The Lyrics
   chip is off for a song without any, as the desktop's, the cover then showing alone)*
8. **Sign-in** — Google and Spotify through an Android WebView, cookies to the core.
   *(done: the sign-in page is the service's own in a WebView of the app's
   (`SignInActivity`), behind the desktop's `login` interface
   (`mobile/rust/src/android/login.rs`); each page that loads is handed to the core with
   its cookies, and `src/signin.rs`, moved out of `login.rs`, says when that's a signed-in
   session for both apps. The account button and Settings › Account sign in and out; the
   account's name, picture and playlists are kept for the next start. With it came the
   account's own from 6: likes and dislikes, an unlike taken back with Undo and only told
   once its toast goes, as the desktop's; Save to library and Subscribe; Library's tabs,
   History and Uploads; Add to playlist, ticking where the song already is and taking it
   out again with Undo; and New playlist, which opens the playlist made. Up next's Save
   queue to a playlist, its songs once each, and its Clear queue with Undo. Adding songs
   a playlist already has asks first, as the desktop's: skip them, or add them anyway.
   Your own playlist's More menu has Edit (`mobile/rust/src/content/edit.rs`): its name,
   description and visibility, and its picture from the system's picker, made square as
   the desktop makes it; and Collaborate, its switches, invite link and collaborators.
   A playlist's card in Library › Playlists pins it, to the top there and in Add to
   playlist, kept in pinned.json (`lists::pinned_first`, shared with the desktop's
   sidebar). Library › Uploads' Upload music (`mobile/rust/src/content/uploads.rs`):
   songs from the system's picker go up under their own names, the ones YouTube Music
   doesn't take left out, and a toast says how it went. Spotify's way in came with its
   transfer (10), and switching channels with Settings (9))*
9. **Settings** — every section.
   *(done: the core lays Settings out (`mobile/rust/src/settings.rs`) with the desktop's
   rows, strings, keys and defaults, kept as app.ron keeps them; the app draws the
   categories, a category's page and Settings' search (now `src/find.rs`, for both)
   with the desktop's switches, dropdowns, step sliders, steppers, colour picker and
   theme gallery. Playback with Speed and effects, Sound, Equalizer with its bands,
   Lyrics with its timing and sources, Music videos, Content & ratings, Themes,
   Appearance, Account, General, Network and Storage, and About. Mini player, Discord,
   Keyboard shortcuts, the window's own settings and the Advanced drawing ones are the
   desktop's. Not there, with what it sets: Frosted glass. The desktop blurs
   what's behind its panels with its own GL, and a phone's panels are the app's views
   over the core's surface, which Android can't blur. Show comments, Connections,
   Downloads, the music videos' settings, and Sound's Play on and Find speakers on your
   network came with 10. With it came the ratings' drawing (the bar's heart with its hold
   to take a like away, its dislike button, and the rows' hearts and dislikes, the
   ratings asked for as the desktop's, now `src/song_ratings.rs`), the visualizer under
   Now playing, App icon (the desktop's icons as the launcher's, one alias each,
   `plugins/withAppIcons.js`, switched as the app leaves), switching channels, and
   About's sign-off)*
10. **The rest** — Listen together, Spotify transfer, downloads, comments, Last.fm and
    ListenBrainz, Recognize song, music videos, AirPlay and Cast.
    *(so far: Now playing's Comments with Settings › Show comments; Settings ›
    Connections with Last.fm and ListenBrainz, scrobbling as the desktop does; and the
    Spotify transfer (`mobile/rust/src/transfer_view.rs` over the desktop's
    `src/transfer`), from Connections › Import: picking or pasting what to copy, the
    Spotify account, the new playlist or Liked, the running page with its steps, stats
    and tabs, Check tracks with its candidates and a pick made from Search, the done
    and failed pages, and a card above the player while it runs elsewhere. Several
    library playlists ticked go one after another, each done page kept (the batch and
    what the pages say are `src/transfer/view.rs`, shared with the desktop). Keep in sync
    under the destination makes synced playlists: their rows on the transfer page with
    what each needs and its menu, a tag on the playlist's own page, the card above the
    player when one needs you, and how often they're checked in Connections › Import.
    The core checks only while it runs, the app in front or playing: Android stops it
    otherwise, and the next start checks what's due. Signing in with cookies (YouTube
    Music's Cookie header in Settings › Account, Spotify's sp_dc in the transfer and
    Import) is a sheet to paste them in, copied on a computer: a phone's browser has no
    developer tools, so there's no Open in browser. With it
    came a playlist's own Delete, with its confirm and Undo; its Edit and Collaborate
    came with 8. Downloads (`mobile/rust/src/content/downloads.rs` over the desktop's
    `src/downloads.rs`), saved to the phone's Music/ytm-rs (the app's own folder before
    Android 11, which gives no other by path), so other players find them: a song's
    Download and Delete from downloads folder, an album's or playlist's Download with its
    progress, More › Keep downloaded, the question before more than a hundred, the
    rows' mark, Library › Downloads with its runs and the kept playlists to play
    offline, and Settings › Downloads. Show in folder, Open folder and Change aren't
    there: Android opens no folder by its path. Music videos (`mobile/rust/src/play/videos.rs`
    over the desktop's `src/video.rs`, decoded on the CPU as the desktop does and drawn
    by the core on surfaces of its own, `stage.rs`): Now playing's Song/Video switch
    under its header, the video in the artwork's place with Up next or Comments under
    it, its thumbnail until the first picture, a tap playing or pausing it, Ambient
    light, a theme's background following the picture, the line being sung over it
    where the theme has that, Animated covers over the still cover with their colours,
    SponsorBlock's skipping, and Settings › Music videos with all its rows. Its full
    screen (`mobile/app/ui/VideoFull.tsx`, drawn by the core's own surface): from the
    video's corner button, on black with the phone on its side and the system's bars
    hidden, fitted whole or filling the screen past its own black bars, the title and
    controls up with a tap and gone after a moment, its quality menu, a double tap or
    Back to leave. Picture in picture is Android's, from the video's other corner button
    or full screen's (the desktop's mini player with a video); Android's own buttons on
    it (previous, play, next) come from the MediaSession. The lyrics beside the video
    don't show, as on the desktop: they need a wide window (860 points across, not
    portrait), and Now playing on a phone is always portrait, so Lyrics is off while a
    video shows.
    Play on (`mobile/rust/src/play_on.rs` over the desktop's `src/destination.rs`, with
    its AirPlay and Chromecast): the menu from Settings › Sound and from a button in Now
    playing's header, lit while the music goes to the speakers; this phone, the switch
    that looks for speakers (holding Wi-Fi's multicast lock while it's on, which Android
    needs for their answers), the speakers with their kind, connecting and why one
    failed, and the note while looking. A phone has one way out of its own, so there's
    no list of sound cards. Groups of speakers aren't there, as on the desktop.
    Listen together (`mobile/app/screens/Jam.tsx` over the room in
    `src/player/jam.rs`, kept beside the player in `mobile/rust/src/play.rs`): its page
    with the name others see, Start and joining with a code; in a room its code and link
    to copy, the host's switches for what guests may do (and how many songs each may
    have waiting), Leave or End, and who's in it.
    A guest's taps that would change the room's playback go to the host, as the
    desktop's do; the host's queue says who added each song, with As added, By listener
    and Shuffle once above it. Its invites open the app into the room (6).
    Recognize song (`mobile/app/ui/Recognize.tsx` over `mobile/rust/src/recognizing.rs`
    and the desktop's `src/recognize`): the headphones button at the search box's end,
    and the card above the player bar while it listens and with what Shazam heard, its
    meter, Play and Add to playlist. Android lets no app record what another plays, so
    a phone listens through its microphone (AAudio, through cpal), asked for first: the
    song plays near it. Our own song pauses meanwhile and what it found plays instead, as
    on the desktop. It listens while the app is in front)*

11. **Upstream 0.4.2 and after** — what upstream added to the desktop since the fork,
    on the phone too. *(done, December 2026: Settings › Playback's Crossfade style and
    Shuffle unplayed album songs, General › Sharing's youtube.com links, Downloads' delete
    of songs that leave kept playlists, and Advanced's settings file, saved and opened
    through Android's own dialogs (`saveTextDocument` in the module; the file's format is
    `src/settings_file.rs`, shared). A playlist's Export to CSV or JSON. Home's Listen
    again in two rows with History and its pins, a shelf hidden from its ⋮ and shown again
    from General › Hidden on Home; Search's spelling line and Show all; an artist's
    monthly listeners, More releases scrolled into view and Wikipedia's credit line; an
    album's cover preview and artists linked from the songs' credits; Library's empty
    notes. A playlist left halfway offers Resume; Library › Playlists hides a playlist
    (the desktop's sidebar); Add to playlist applies on Done; Up next selects songs; a
    tapped playing song in another list restarts there. Lyrics: search by hand, import an
    LRC or TXT, back to automatic, the lyrics menu's sources, translation, romanization
    and timing, and the lyrics' own font; lyrics are asked for as `src/ui/lyrics_ask.rs` decides.
    A-B repeat from a long press on the seek line (`src/player/ab_loop.rs`, shared), the
    song's menu from a long press on the player bar, and Now playing's ⋮ with the sleep
    timer, Speed and effects and video quality. Songs that need signing in play through
    the TV player natively (`webmusic::tv_audio_stream`), since a phone can't run yt-dlp;
    the Backup stream, which is yt-dlp's, isn't offered. Not on the phone, as nothing
    there is like them: the window, the mini player pill, shortcuts, MPRIS, Discord,
    Stream Deck, the command palette, the volume wheel, the turn-off switch for the
    media controls (the session keeps playback alive in the background), and the
    updater)*

## Building

```sh
sh mobile/rust/build.sh                  # core, for the emulator and phones
cd mobile/app && npx expo run:android    # the app
```

An APK to install on a phone, its JavaScript inside it (no Metro), signed with the debug
key as Expo's template signs release builds until one of our own is set up:

```sh
sh mobile/rust/build.sh --release        # core, optimized, for phones and the emulator
cd mobile/app/android && ./gradlew app:assembleRelease -PreactNativeArchitectures=arm64-v8a,x86_64
# → mobile/app/android/app/build/outputs/apk/release/app-release.apk
```

The release build shrinks the app's Java (R8): `modules/ytm-core/android/proguard-rules.pro`
keeps JNA and the UniFFI bindings, which it reaches by reflection. An emulator runs the
x86_64 half; an arm64-only APK doesn't start on one through its ARM translation (React
Native's loader looks for its libraries under the emulator's own ABI).
