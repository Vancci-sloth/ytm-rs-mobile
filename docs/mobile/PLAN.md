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
│   ├── src/cast_tls.rs   rustls for Cast (the desktop uses the platform's TLS)
│   ├── vendor/           rquickjs-sys with Android bindings
│   ├── bindgen/          writes the Kotlin bindings from the built library
│   └── build.sh          builds the core into the Expo module
└── app/                  the Expo app (React Native)
    └── modules/ytm-core/ the native module: Kotlin around the UniFFI bindings
```

- **One source of truth.** The core compiles the desktop's files directly. A fix in
  `src/backend.rs` reaches both apps. Where a shared file must differ on Android it
  says so with `#[cfg(ytm_mobile)]`, which only the core's build sets.
- **Audio stays in Rust.** The phone plays through the desktop's engine (rodio on
  AAudio), so gapless, crossfade, normalization, the equalizer, speed, pitch, reverb
  and the visualizer are the same. Android only adds what a phone needs around it: a
  foreground service and a MediaSession (notification, lock screen, headphones).
- **App logic moves into Rust, not into TypeScript.** The queue, shuffle and Smart
  shuffle, playback decisions, undo, resume and Listen together sync live in `src/ui/`
  today (spec §9). Rewriting them in TypeScript would drift; they move into headless
  Rust modules that both the desktop UI and the phone use, with their tests.
- **Looks come from the same data.** Themes are resolved from the same presets
  (`assets/themes/presets`), translations from the same `locales/`, fonts from the same
  files in `assets/`.

## Milestones

1. **Pipeline** — the core builds for Android, the app calls it, a search returns
   songs and one plays through the Rust engine on the emulator. *(in progress)*
2. **Player core in Rust** — move queue, shuffle, playback decisions, session restore
   and settings out of `src/ui/` into shared modules; desktop keeps passing its tests.
3. **Playback on a phone** — foreground service, MediaSession, notification and lock
   screen controls, audio focus, headphones unplugged, Bluetooth buttons.
4. **Theme engine and fonts** — presets resolved to tokens over FFI; fonts loaded.
5. **Shell and navigation** — the app's frame on a phone, player bar, Now playing.
6. **Content screens** — Home, Explore, Search, Library, album, artist, playlist,
   queue, with every menu action.
7. **Karaoke and background** — the renderer and Kawarp shader, frame for frame.
8. **Sign-in** — Google and Spotify through an Android WebView, cookies to the core.
9. **Settings** — every section.
10. **The rest** — Listen together, Spotify transfer, downloads, comments, Last.fm and
    ListenBrainz, Recognize song, music videos, AirPlay and Cast.

## Building

```sh
sh mobile/rust/build.sh                  # core, for the emulator and phones
cd mobile/app && npx expo run:android    # the app
```
