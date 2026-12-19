This is an Expo/React Native mobile application. Prioritize mobile-first patterns, performance, and cross-platform compatibility.

## Expo has changed — do not trust your training data

Expo ships breaking changes every SDK release. APIs you remember are likely renamed, moved, or removed. Before writing any code that touches an Expo, EAS, or React Native API:

1. Read the major version of the `expo` package in `package.json`.
2. Fetch the matching versioned docs: `https://docs.expo.dev/versions/v<major>.0.0/`
3. For anything else, fetch https://docs.expo.dev/llms.txt — an index of all Expo docs with corrections to common LLM misconceptions. Follow its links to the specific page you need; never answer from memory.

## Commands

Use `bunx` instead of `npx` if the project uses bun (`bun.lock` present).

```bash
npx expo install <package>  # ALWAYS use instead of npm/yarn/pnpm/bun add — resolves SDK-compatible versions
npx expo start              # start the dev server
npx expo lint               # lint
npx tsc --noEmit            # typecheck
npx expo-doctor             # diagnose dependency and config issues
npx expo install --fix      # fix incompatible package versions
```

Run lint and typecheck before declaring any task done.

## Navigation & Routing

- **No Expo Router here.** Where the app is (the page, the way back and forward, Settings
  over the page, Now playing and its tab) is the Rust core's, in `mobile/rust/src/shell.rs`
  on top of the desktop's own `src/nav.rs`, so Back and a tab tapped again do exactly what
  the desktop's `go` and `nav_back` do. Screens read it with `useShell()` and change it with
  `go(page)` or `shell({ type: ... })` from `core/`; `App.tsx` draws the frame and
  `screens/Pages.tsx` picks the page. Android's Back goes to `shell({ type: 'Back' })`.
- What a page shows is the core's too (`mobile/rust/src/content.rs`): a screen reads it
  with `useContent(page)` and sends what's tapped with `act({ type: ... })`, shaped like
  the desktop's `ui::Action`; menus are `menuOf(...)`. Don't load or decide things here.
- What the desktop draws with its own renderer (the backgrounds, the karaoke lyrics) the
  core draws itself on a `Stage` (`modules/ytm-core`, `mobile/rust/src/stage.rs`): don't
  redraw it in React Native.
- Layout: `core/` (the core's state for React), `ui/` (the frame and shared widgets),
  `screens/` (pages), `theme/` (the look).

## Speed

- What the core says is read through `share` (`core/`): a part that didn't change is the
  very same object as before, so `memo` and a hook's dependencies hold. Keep it so for a
  new reader.
- Something drawn many times (a row, a card) doesn't call `usePlayer()` or `useRatings()`:
  it takes the one thing it needs with `usePlayerOf`, `useRatingsOf` or `useActive`, and
  reads the rest on a tap with `getPlayer()`.
- What moves on its own (the equalizer, the skeleton's sweep) is an `Animated` loop with
  `useNativeDriver`, not state set every frame.

## Building with EAS

Use EAS to build, sign, and submit the app in the cloud (`eas build`, `eas submit`) and to ship over-the-air updates (`eas update`) — no local Xcode or Android Studio required. Run EAS CLI as `bunx eas-cli <command>` in Bun projects, or `npx eas-cli@latest <command>` otherwise; substitute that for bare `eas` in docs examples.
Docs: https://docs.expo.dev/eas/index.md

- The APK is the `apk` profile (`npx eas-cli@latest build -p android --profile apk`), after
  the Rust core is built (`TARGETS=arm64-v8a sh mobile/rust/build.sh --release`): the cloud
  doesn't build it, and `.easignore` uploads the built library with the app.
- The runtime version is the fingerprint of the native code, the core's library included.
  A change to the JavaScript alone ships with `npx eas-cli@latest update --channel apk
  --platform android`, published from a tree holding the core the installed build has.
- A build whose native code changed needs installing: announce it with
  `python mobile/tools/announce_apk.py <build-id> --notes "..."`, and installed apps offer
  it (`ui/NewVersion.tsx`).

## Building on Windows

A library with its own C++ (Fabric codegen: react-native-svg, react-native-safe-area-context,
Skia…) doesn't build here: CMake names its object files after their full source path, over
260 characters, and Ninja refuses them. A shorter drive (`subst`) doesn't help, Node resolves
it back. Until Windows' long paths are on (`LongPathsEnabled`, needs an administrator) with a
CMake whose Ninja honours them, use what has no C++ of its own: Expo modules, plain views, the
`ytm-core` module (the system bars' insets come from it).

## Rules

- If `ios/` and `android/` directories do not exist, they are generated (Continuous Native Generation). Never create or edit them by hand — configure native behavior in `app.json` and config plugins.
- Expo Go only includes its bundled native modules. After adding a library with native code, the app needs a development build: `npx expo run:ios|android` locally, or `eas build --profile development`.
- Prefer recommended Expo modules over third-party libraries, and check your available skills before adding dependencies. Docs: https://docs.expo.dev/versions/latest/index.md
