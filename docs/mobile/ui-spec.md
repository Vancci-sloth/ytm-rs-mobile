# Onii-Sound mobile port: UI specification

This document specifies the desktop egui interface of Onii-Sound so it can be rebuilt as an Android app in Expo / React Native + react-native-skia + Reanimated, with the Rust networking and audio core reused through FFI. The goal is a faithful recreation: the same screens, behavior, look and motion, changed only where a phone forces it (touch instead of a pointer, a narrow portrait screen, no window chrome).

It was written from the source at commit `3a53a75` (main, 2026-12-06), including the uncommitted changes in the working tree at that time. Every claim cites `file:line`. When the Rust code changes, the line numbers drift. Search for the cited function name instead.

## 0. How to read this spec

### 0.1 Conventions used everywhere

- **Paths.** Citations are relative to the repo root unless a section says otherwise. Some sections abbreviate. `np` is `src/ui/nowplaying.rs`, `mini` is `src/ui/mini.rs`, and a bare `pages.rs` or `mod.rs` means `src/ui/pages.rs` or `src/ui/mod.rs`. Each section's first subsection states its own abbreviations.
- **Units.** egui points are logical pixels. Treat **1 pt = 1 dp**. The desktop window is at least 760×480 pt (`src/main.rs:77`), so many layouts have no phone-width branch. Each screen section says where the narrow-window branch applies to a phone, and where it needs a new phone rule.
- **Theme dependence.** Most sizes, colors and timings come from the active theme preset (`src/preset.rs`, `assets/themes/presets/*.json`). Unless stated, numbers are for the default theme **`ytm-rs`**. Where `ytm-rs.json` is silent, the struct defaults in `preset.rs` apply. No code branches on a theme id; every theme capability is a preset field (§7.0). The port must keep that rule. One renderer, driven by data.
- **Durations are "written" seconds.** A duration in code is not the time on screen. The global motion formula (§7.5.1) is:
  - `anim_bool(id, on, x)` runs linearly over `x · speed() · fade()`, then applies an ease-out cubic `1-(1-t)^3`. With the theme's `controls.spring` it applies ease-out-back instead (`c = 1.70158`).
  - `speed() = 0.65 / anim_speed`. `anim_speed` is Settings › Appearance › Animation speed: 1..4 in steps of 0.25, or Off = 1000, which finishes every transition on its first frame.
  - `fade() = clamp(ui_fade_secs / 0.18, 0.3, 3)`, or 1.
  - `secs(x) = x / anim_speed`, used for hand-timed transitions, has no 0.65 factor.
  - So a written 0.42 s runs about 0.273 s at default speed. Port the formula, not the milliseconds.
- **Colors.** `glass(a)` is white at alpha `a` (black on light pages), scaled by the theme's glass factor. `glass_panel(a)` follows that factor all the way down. `shade(a)` is black at alpha `a`. `panel(a)` is the theme's panel color at `a`. egui colors are premultiplied, so `with_alpha(c, a)` multiplies all four channels. In React Native that is "same color, opacity × a". Full definitions are in §7.1.
- **Fonts.** "bold" in the app is **Inter ExtraBold (800)**, not 700 (§7.3.2). The weight slots are regular, semibold and bold.
- **Icons.** Icons are Lucide glyphs from a bundled subset font, `assets/fonts/lucide.ttf`. The codepoints are in `src/theme.rs:973-1027` and tabled in §1.0 and §7.3.6. A few icons are hand-drawn vector paths (`src/ui/vector.rs`, §3.15).
- **Immediate mode.** egui redraws the whole UI every frame from `App` state. Most hover, open and close states are per-id tweens (`anim_bool`) that run toward a target, not one-shot animations. In React Native each one is a Reanimated shared value animated with `withTiming(target, {duration: written·speed·fade, easing})`. Because the target can flip mid-way, retarget from the current value; don't restart.

### 0.2 Table of contents

1. App shell and navigation: layout regions, sidebar, top bar and search, player bar, Up next drawer, navigation model, toasts, palette, find, shortcuts, arrival and pacing animations, Req/Resp, phone mappings.
2. Content screens: shared rows, cards and shelves; Home, Explore, Mood, Search, Album, Playlist, Artist, Library tabs, Downloads, selection, find and sort, row drag, ratings, notes, offline playlists.
3. Now playing, mini player and player widgets: the overlay, layout variants, panel and tab motion, cover column, lyrics hosting, video, Related, Comments, mini player modes, wheels, A-B loop, vector icons.
4. Settings: the sheet, navigation and search, the shared controls, and every tab and setting with its storage key.
5. Dialogs and feature screens: every modal; Listen together (jam); Spotify transfer; Recognize; sign-in; every context menu as the user sees it.
6. Karaoke lyrics and animated background: every karaoke constant, the timing, layout, word and letter fill, glow, scroll, instrumental breaks, the Kawarp shader with an SkSL port, frosted glass.
7. Visual system: color tokens, accent sources, cover-color extraction, the preset JSON schema, typography, shared widget geometry, motion constants, React Native token mapping.
8. Backend contract: every `Req` and `Resp` variant with its senders and handlers, the audio engine surface and OS media controls.
9. App logic living in the UI layer: queue, repeat, shuffle and Smart shuffle, playback decisions, undo, resume, settings persistence (`app.ron` keys), caches, scrobbling, jam, sleep timer, media session, downloads, with a move-to-Rust recommendation for each.
10. Translations: `tr!`, the Fluent catalogs and the port plan.
11. Porting risks: the hardest parts to port faithfully, and open decisions.

### 0.3 Phone mapping at a glance

The screen sections give details. This table is the summary.

| Desktop region | Android |
|---|---|
| Title bar, window buttons, resize edges, notches, window drag strip (`titlebar.rs`) | Drop. Use the status bar inset as the top safe area. |
| Sidebar (nav items, playlists list, brand row, resize, rail collapse) (§1.2) | A bottom tab bar: Home / Search / Library / Listen together, the page you're on with its icon on a filled pill (§1.13). Search's page has its box where the top bar would be and Explore's shelves under it until something is searched for, as YouTube Music's tab has. Playlists live in Library › Playlists. The account and Settings go in the top app bar, which names the tab's page (Home has the logo) and shows the way back only on the pages past them. Transfer from Spotify is reached, as on desktop, from Settings › Connections and from the running-transfer card (here a card at the top of Library) (§5). |
| Top bar: back, forward, search box with suggestions, account (§1.3) | A screen header with back (system back gesture too). Search becomes its own full-screen route with the same suggestions dropdown as a list. Forward history is dropped (§1.6 has the rules). |
| Player bar, docked or floating (§1.4) | A collapsed mini player above the tab bar: cover, title and byline, play/pause, the progress line along its edge. Tap or swipe up opens Now playing (the existing touch swipe in `bar_swipe.rs` maps 1:1). Extra bar buttons (like, volume, queue, lyrics, play on) move into Now playing. |
| Up next drawer, docked or floating (§1.5) | The Up next tab of Now playing, or a bottom sheet. |
| Now playing overlay sliding up behind the bar (§3.1) | A full-screen sheet with the same slide and swipe-down-to-close. Use the stacked-portrait layout, with the 600-pt panel rule adapted (§3.2). |
| Mini player window: strip, pill, picture in picture (§3.14) | Android picture in picture for video. MediaSession notification and lock-screen controls for audio. The strip and pill have no phone equivalent. |
| Settings sheet with a category list (§4) | A settings stack: a category list, then a page per category (the narrow-window branch already does this). Desktop-only tabs are hidden (§4, "Desktop-only summary"). |
| Modal dialogs (§5) | Bottom sheets or full-screen modals with the same content and validation. |
| Right-click context menus (§5, "Context menus") | Long-press, plus the visible ⋮ button. Theme `hover_menu` counts as off. |
| Hover-only affordances (row heart, header extras strip, card play button) | Always visible, or reachable through the menu. Each screen section says which. |
| Keyboard shortcuts, command palette, find-in-list hotkeys, middle-click autoscroll (§1.8-1.10, §6) | Drop, except the in-list find field and the Media keys handled through MediaSession. |
| Tray, autostart, global hotkeys, Discord presence, app icon variants, Mica/Acrylic backdrop, Stream Deck | Drop. The app icon can become launcher activity-aliases (§4). |

### 0.4 Where the animations are

Item 4 of the brief, animations and timings, is spread across the sections where they occur:

- **Global motion formula, easings and constants table:** §7.5 (and §0.1 above).
- **Page transitions** (page-in rise and fade, 0.32 s) and the **arrival cascade** for shelves, cards and rows: §2.0 and §1.11 (`arrive.rs`, `pace.rs`).
- **Sidebar collapse, search dropdown, player bar, toasts:** §1.2-1.7.
- **Now playing:** slide-up (0.42 written), panel and tab cross-fades, cover glide, header auto-hide: §3.1-3.4.
- **Skeleton shimmer** (one sweep per 2.0 s, repainted at 15 fps): §2.0 and §7.4.8.
- **Karaoke:** every constant, easing, sweep, letter wave, glow and scroll curve: §6.
- **Background shader:** clock, crossfade (1.4 s ease-in-out cubic) and audio pulse: §6, "Animated background".
- **Dialogs:** open and close fades: §5, "Shared dialog chrome".

---

## 1. App shell and navigation

### 1.0 Conventions for this section

- Paths are under `src/ui/` unless they start with `src/`. `mod.rs:1559` means `src/ui/mod.rs` line 1559.
- Sizes are egui points. Treat 1 pt as 1 dp on Android.
- **Theme values.** Many sizes come from the active theme preset (`crate::preset::active()`). The numbers here are for the default theme `ytm-rs` (`assets/themes/presets/ytm-rs.json`). Where that file is silent, the struct defaults in `src/preset.rs` apply. §7 covers the other presets.
  - `ytm-rs` overrides: `chrome.bar_height = 86`, `bar_radius = 18`, `bar_margin = [14, 14]`, `app.sidebar = "glass"`, `bar_alpha = 0.55`, `search_radius = 21`, `card_radius = 8`, `thumb_radius = 5`, `panel_radius = 14`, `page_bg = "same"`, `text_dim = #b2acba`, `background.mode = kawarp`.
  - Struct defaults:
    - Chrome (`src/preset.rs:1250-1314`): `player_bar = Docked`, `progress_px = 3`, `progress_thumb = true`, `progress_thumb_px = 7`, `progress_track = 0.12`, `play_button = Disc`, `bar_title_px = 15`, `bar_byline_px = 13.5`, `time_at = Right`, `bar_layout = SongLeft`.
    - AppStyle (`src/preset.rs:1902-1979`): `sidebar_alpha = 0.28`, `nav = Pill`, `search_alpha = 0.09`, `np_open_secs = 0.42`, `page_rise_px = 0`.
    - NavItem (`src/preset.rs:1636`): `height = 42`, `hover = 0.05`, `selected = 0.10`, `rail_px = 76`, `rail = false`, `bar_px = 20`, `side_margin = 0`.
    - SearchLook (`src/preset.rs:1845`): `height = 42`, `max_px = 560`, `item_radius = 8`, `drop_radius = None → 14`.
    - ToastLook (`src/preset.rs:1883`): `radius = 12`, `secs = 4.1`, `alpha = 1`.
- **Animation timing.** "anim_bool(x)" is `theme::anim_bool(ctx, id, on, x)`. Its real duration is `x · 0.65 / animSpeed · fade` with ease-out-cubic `1-(1-t)^3`. Themes with `controls.spring` use ease-out-back instead, `c = 1.70158` (`src/theme.rs:827, 886-930`).
  - `fade` is `clamp(ui_fade_secs / 0.18, 0.3, 3)`, or 1 (`src/theme.rs:1688`).
  - "secs(x)" is `x / animSpeed`, with no 0.65 factor (`src/theme.rs:868-870`).
  - animSpeed ∈ [1, 4] in steps of 0.25. Off is 1000 (`src/theme.rs:833-837`). With Off, every transition is finished on its first frame.
  - `ease_in_out(t)` = `t < .5 ? 4t³ : 1-(-2t+2)³/2` (`src/theme.rs:820`).
- `theme::RED` = rgb(255, 48, 72) (`src/theme.rs:20`).
- Icons are Lucide glyphs from a bundled subset font. Codepoints are in `src/theme.rs:973-1027`.

| Name | Codepoint | Name | Codepoint |
|---|---|---|---|
| HOUSE | U+E0F5 | COMPASS | U+E09B |
| LIBRARY | U+E100 | USERS | U+E1A4 |
| SETTINGS | U+E154 | CIRCLE_USER | U+E461 |
| USER | U+E19F | SEARCH | U+E151 |
| HEADPHONES | U+E0F1 | X | U+E1B2 |
| CHEVRON_LEFT / RIGHT / UP / DOWN | U+E06E / E06F / E070 / E06D | SHUFFLE | U+E15E |
| SKIP_BACK / FORWARD | U+E15F / E160 | REPEAT / REPEAT_1 | U+E146 / E1FD |
| PLAY / PAUSE | U+E13C / E12E | PICTURE_IN_PICTURE | U+E3AF |
| LIST_MUSIC | U+E2E0 | LIST_PLUS | U+E23F |
| MIC_VOCAL | U+E349 | MONITOR_SPEAKER | U+E210 |
| VOLUME_X / 1 / 2 | U+E1AC / E1AA / E1AB | SPARKLES | U+E412 |
| PIN | U+E259 | HISTORY | U+E1F5 |
| TRASH_2 | U+E18E | HEART | U+E0F2 |
| MUSIC | U+E122 | DISC_3 | U+E494 |
| LINK | U+E102 | DOWNLOAD / UPLOAD | U+E0B2 / E19E |
| EXPAND / SHRINK | U+E21A / E220 | | |

The refresh arrow (Lucide `rotate-cw`) is not in the font. It is drawn by hand (`shell.rs:1040-1067`). `SLIDERS_HORIZONTAL` and `WIFI_OFF` are vector paths in `vector.rs`.

---

### 1.1 Layout regions and z-order

**Frame order.** `App::ui` draws in this order (`mod.rs:2152-2510`). Each item is drawn over the ones before it. egui layer order (Background < Middle < Foreground < Tooltip) decides what ends up on top.

1. **Window clear colour** (`mod.rs:1944-1951`): rgb(12, 12, 12) at alpha 1, or transparent with a window material or the pill.
2. **Background** (`shell::background`, `shell.rs:215-286`): an album-art shader (kawarp), a flat colour or a gradient, then a readability gradient `shade(0.12) → shade(0.55)` top to bottom (`shell.rs:278`).
   - It is skipped once Now playing is fully up (`np >= 1`). Only its clock advances then (`mod.rs:2265-2270`).
   - Background details belong to §7.
3. **Title-bar drag strip**, 56 pt tall, across the whole width, under everything else (`mod.rs:2271-2274`). Desktop only.
4. **Player bar.** A bottom panel of exact height `bar_height()`: `chrome.bar_height`, plus `bar_margin[1]` when floating, so 86 for `ytm-rs` (`mod.rs:1902-1905, 2284-2328`).
   - It is laid out before the sidebar, so it spans the full width under the sidebar.
   - While Now playing is open or animating (`np > 0.001`), the bar is drawn on its own layer `player-bar` (Order::Middle). That layer is made a sublayer above the NP sheet, so the sheet slides up *behind* the bar (`mod.rs:2279-2283, 2316-2323`).
5. **Sidebar.** A left panel, `exact_size(side_w)` (`mod.rs:2333-2378`). Not drawn in full screen or when NP covers everything.
6. **Up next (queue drawer).** A right panel, or a floating Area in a narrow window (`mod.rs:2379-2408`).
7. **Central panel.** The top bar, then a 6 pt gap, then the page (`mod.rs:2409-2443`).
   - Frame: `inner_margin { left: 28, right: 0, top: titlebar::top_margin(14, 42.0), bottom: 0 }`.
   - `top_margin(normal, row)` is `round((56 - row) / 2)` when the app draws its own top row (Windows, macOS inset), else `normal` (`titlebar.rs:378-380`). So the top is 7 pt on Windows/macOS and 14 elsewhere.
   - An optional theme "sheet" gives the panel a fill and a top-left radius (`mod.rs:2409-2411`).
   - **Glass themes.** When `glass.top_bar` or `glass.bar` is set and pages are dark, the page is laid out under the top bar and/or under the floating bar. `page_insets = [top inset, bottom inset]` pad the page's scroll content (`mod.rs:2413-2443`, used at `pages.rs:50, 63`).
8. **Floating player bar** (themes with `player_bar = Floating`), drawn over the page so it can frost it (`mod.rs:2451-2465`, `shell.rs:1722-1759`).
9. **Settings sheet** (`pages::settings_sheet`). It sits over the pages and ends at the top of the player bar: `screen.with_max_y(bottom - bar_height)` (`mod.rs:2466-2472`). Opening Now playing closes Settings (`mod.rs:2468-2470`).
10. **Now playing overlay** (`nowplaying::overlay`), always in dark mode (`mod.rs:2473-2483`). When it is closed, the video, glow and animated cover are dropped and the art colours are restored.
11. **Dialogs and overlays**, in order: dialog, command palette, hotkey-capture dialog, "Updated to" card, release-notes dialog, search suggestions (Area, Order::Foreground), recognize inline, toast (Order::Tooltip) (`mod.rs:2485-2492`).
12. **Window chrome**: window buttons and notches (Foreground), then resize edges (Tooltip, 5 pt deep) (`mod.rs:2494-2497`).
13. **Mini player fade-in** cover (`mod.rs:2499`).

**Mini player short-circuit.** `self.mini.layout()` returns Full, Mini or Blank (`mod.rs:2188`).
- Mini with a video: picture-in-picture video, resize edges, toast, fade-in, then return (`mod.rs:2234-2243`).
- Mini as a pill (`mod.rs:2244-2249`).
- Mini as a strip: background, `mini::strip`, side-resize, toast (`mod.rs:2250-2263`).
- Blank: only the background.

§3 covers these.

**Light/dark per region** (`mod.rs:2180-2186`).
- `np = anim_bool_timed("np-open", np_open && current.is_some(), look.app.np_open_secs = 0.42)`, clamped to 1. Real time ≈ 0.273 s, ease-out-cubic, no overshoot.
- `light = light_pages && !fullscreen`.
- `bar_light = light && np < 0.5`: the player bar turns dark once NP is halfway up.

**Sizes**

| Region | Value | Source |
|---|---|---|
| Title bar / top row height | `titlebar::HEIGHT = 56` | `titlebar.rs:17` |
| Default window / minimum window | 1200×780 / 760×480 | `src/main.rs:76-77` |
| Sidebar, expanded | `nav_item.width` or `SIDEBAR_W = 236`; dragged width clamped to `SIDEBAR_RANGE = (200, 300)` | `shell.rs:437, 445, 478-493` |
| Sidebar, rail (collapsed) | `max(nav_item.rail_px (76), 60, titlebar::rail_min())`. `rail_min` is 0, or 20+60+20 = 100 on macOS | `shell.rs:521-523`, `titlebar.rs:127-129` |
| Sidebar width while animating | `side_w = full − (full − rail) · collapse` | `mod.rs:2355-2357` |
| Sidebar frame margins | left 14, right 14, top `top_margin(16, 32)` (+56 on macOS), bottom 16 | `mod.rs:2338-2341` |
| Sidebar style | Glass: fill `panel(0.28)`, alpha × `clamp(page_scrolled / 40, 0, 1)` when `scroll_fill`. Transparent / Solid / Floating: floating adds outer margin L10 R4 T10 B10, inner 12×14, radius `max(panel_radius, 12)`, stroke `glass_panel(0.08)` | `mod.rs:2335-2353` |
| Player bar | 86 (Onii-Sound; struct default 72). Floating: + `bar_margin[1]` (14), side margins 14 | `mod.rs:1902-1905, 2288-2290` |
| Player bar fill (docked) | `bar_fill(flat, look, bar_alpha = 0.55)` → `theme::panel(0.55)`; `bar_np_alpha` while NP is open; 1 px border `glass(bar_border_alpha or 0.1)` when the theme asks | `mod.rs:2291-2300`, `shell.rs:205-213` |
| Up next widths | `QUEUE_W = (min 300, default 340, max 720)`; page keeps `QUEUE_PAGE_MIN = 480` | `shell.rs:2689-2691` |
| Toast position | centre-bottom at `screen.bottom − 104` (18 pt above an 86 pt bar), rising from 14 pt lower | `shell.rs:2915` |

**Breakpoints (window width) and what changes**

- `< 1000`: Up next floats over the page from the right instead of docking (`mod.rs:2380-2394`).
  - Width = `clamp(min(window − 40, 340), ≥ 300)`. Height = `screen.height − bar_height`.
  - Fill `panel(0.94)`, inner rect `shrink2(14, 16)`, no resize handle.
  - Its top 56 pt still drags the window (`mod.rs:2390`).
  - The sidebar does not reserve Up next's width below 1000 (`shell.rs:484`).
- `≥ 1000`: Up next docks as a right panel. Width = `queue_w(room)` with `room = window − side_w − 480`, times the slide-in `q`. Fill `panel(0.42)`, margins 14×16. Its left edge drags once `q >= 1` (`mod.rs:2395-2407`).
- **Sidebar width cap.** The dragged width is capped to `window − 480 − (window ≥ 1000 ? 300·q : 0)`, but never below the theme width (`shell.rs:478-493`).
- **Top-bar logo** (themes with `logo_in_bar`): only when the sidebar is a rail and the row is ≥ 620 pt wide (`shell.rs:541-543`).
- **Search box width** = `clamp(avail − reserve, narrowest, max_px = 560)` (`shell.rs:1074-1095, 1210-1222`).
  - `narrowest` is 120 with the app's own title bar, else 240.
  - `reserve` = 50 for the account button (0 when it sits in the notch) + `right_gap`.
- **Player bar degrades in steps.** See §1.4.6.
- **Settings** in a narrow window shows one category at a time (`settings_page` flag, `mod.rs:886-887`). §4 covers this.
- **Sidebar auto-collapse:** none. The sidebar does not collapse by width. Only the user toggle and the theme's `rail` flag change it (`shell.rs:527-529`).

---

### 1.2 Sidebar (`shell::sidebar`, `shell.rs:563-932`)

**One layout for both states.** Icons stay in a fixed column 24 pt from the left (`ICON_X`, `shell.rs:564`) while the panel narrows.
- `t = sidebar_collapse()` = `animate_bool_with_time("sidebar-collapse", is_rail, 0.28 · speed())`, then smoothstep `t²(3−2t)` (`shell.rs:532-536`). Real time ≈ 0.182 s.
- `is_rail = sidebar_collapsed XOR theme.nav_item.rail` (`shell.rs:527-529`).
- Label alpha `a = clamp((1−t)·1.5 − 0.5, 0, 1)`: labels are gone by two-thirds collapsed and come back late (`shell.rs:572`).
- Text keeps its expanded truncation width: `full_w = available + (sidebar_w − rail_w)·t` (`shell.rs:574`).
- On macOS's widened rail the icons shift right by `(rail_w − max(rail_px, 60)) / 2 · t` (`shell.rs:578-579`).
- Item opacity at rest is `idle = clamp(controls.idle_alpha, 0.5, 1)`. It lerps to 1 with hover/selection (`shell.rs:569`).

#### 1.2.1 Brand row (`shell.rs:581-623`)

The row is `interact_size.y` tall, laid out left to right.
- **Windows/Linux:** 4 pt (+ shift) gap, then the **hamburger toggle** (40×32), then 8 pt, then the logo.
  - Hamburger (`shell.rs:346-352`): three lines 16 pt wide, stroke 1.8, at dy −5.5 / 0 / 5.5. Colour lerps text_dim → text on hover. Hover disc radius 18 at `glass(0.08·h)`, h = anim_bool(0.15).
  - Click toggles `sidebar_collapsed` (`shell.rs:353-355`).
  - Tooltip and name: "Expand sidebar" / "Collapse sidebar".
- **macOS:** the toggle is a separate circle button in the title row (`shell.rs:315-345`, `mod.rs:2444-2449`, `titlebar.rs:410-416`). Size 34 → the back button's height as it collapses, 14 pt inset.
- **Logo mark**, 32×32: circle r16 `theme::RED`, white ring r9.5 stroke 1.6, white play triangle size 4.6 offset +0.5 x (`shell.rs:599-602`).
- **Wordmark:** "Music" bold 22, colour text, 8 pt after the mark. A theme's `logo_text` replaces it (bold 17, optional second colour on the last word, `shell.rs:546-559, 607-612`).
- **Logo click → `Action::Go(Page::Home)`.** Clickable unless collapsed on non-macOS. Collapsed, only the mark is the target (`shell.rs:613-620`).
- Then 22 pt space (`shell.rs:623`).

#### 1.2.2 Nav items (`shell.rs:625-698`)

- **Row height.**
  - `nav_h = lerp(item.height (42), item.rail_height ?? 42, t)`.
  - With `rail_labels`: `lerp(height, rail_height ?? max(height, 62), t)` (`shell.rs:627`).
- **Row content.**
  - Icon 19 pt at `x0 + 24 + slide·h`.
  - Label at `x0 + 48 + slide·h`: semibold 15 when selected, regular 15 otherwise (`shell.rs:640, 673, 684`).
  - On a labelled rail (`t > 0.5`), the label is regular 10.5 under the icon (icon at cy−9, label at cy+14), elided with "…" (`shell.rs:645, 672-676`).
- **Selected/hover background** (`nav_bg`, `shell.rs:380-424`), by style:
  - `Pill` (Onii-Sound): fill `glass(hover·h + selected·s)` = `glass(0.05h + 0.10s)`.
  - `Text`: accent label.
  - `Inverse`: text-colour fill.
  - `Accent`: `accent @ 0.22·s`.
  - `Bar`: 3×`bar_px·s` accent bar at the left edge, radius 2.
  - Corner radius = `nav_item.radius ?? clamp(chrome.radius·0.6, 4, 16)` (`shell.rs:374`).
  - h = anim_bool(0.15), s = anim_bool(0.2).
  - Optional `press` fill and `hover_zoom`.
  - Optional outline `ghost_outline·(h+s)`.
- **Selection rule.** A row is selected only if its page matches and Settings is not open. The Settings row itself is selected while Settings is open (`shell.rs:633`).
- **Tooltips** (`shell.rs:647-657`).
  - The full label when the rail has no labels, or the label is elided.
  - Plus "nav-refresh-shortcut" ("click again to refresh / F5") when the row is the current page and it loads something (Home, Explore, or Library while signed in).
  - On the rail the tip shows to the side (`widgets::side_tip`).
- **Items, top to bottom** (`shell.rs:691-698`):

| # | Icon | Label key | Page | Selected when |
|---|---|---|---|---|
| 1 | HOUSE | `settings-home` | `Home` | `page == Home` |
| 2 | COMPASS | `nav-explore` | `Explore` | `Explore` or `Mood(_)` |
| 3 | LIBRARY | `nav-library` | `Library(Playlists)` | any `Library(_)` |
| 4 | USERS | `nav-listen-together`, or `jam-listening-count{count}` while a jam is active with members > 0 | `Jam` | `page == Jam` |

- **Divider:** 14 pt space, a 1 pt rule `glass(0.08)` (unless `hide_divider`), then `14 − 4t` space (`shell.rs:700-705`).

#### 1.2.3 Playlists list (`shell.rs:707-897`)

The list's height = available − bottom block. The bottom block = `nav_h + 8 + (transfer ? 6+gap+58 : 0) + (update ? 6+gap+52 : 0)` (`shell.rs:714-720`). Scroll bars are hidden while animating (`t > 0`).

- **Signed out** (`shell.rs:723-751`).
  - On a Library page other than Downloads, nothing is shown (the page has its own prompt).
  - Otherwise, at `t < .5`: a note "nav-sign-in-playlists" plus a pill "Sign in" (CIRCLE_USER) → `app.start_sign_in()`.
  - At `t ≥ .5`: a rail nav item "Sign in" → Settings › Account.
  - The two cross-fade: opacity `1−2t` and `2t−1`.
- **Heading** (`shell.rs:753-776`): 20·(1−t) pt tall. "PLAYLISTS" (uppercase `nav-playlists`, or the theme's label), semibold 11.5, colour text_faint·a.
  - Themes with `playlists_plus` add a "+" button (22 pt; two 12 pt strokes of 1.6) → `Action::NewPlaylist(vec![])`.
- **Source:** `library.playlists`, or last launch's `sidebar_cache` (persisted in `account_cache`), with pinned playlists first (`collections::pinned_first`) (`shell.rs:780, 801`).
  - With neither: a spinner for up to 20 s after `library_requested` (`shell.rs:782`).
  - After 20 s: "nav-playlists-failed" plus "Try again" → `request_library()` → `Req::Library` (`collections.rs:507-510`).
- **Row.** 48 pt tall, full width (`shell.rs:803-869`).
  - Background `glass(0.05·h + (selected ? 0.08 : 0))`, radius `corner(8)`. h = anim_bool(0.15).
  - Selected = `page == Playlist(id)` and Settings is not open.
  - Cover 36×36 centred at `(left + icon_x, cy)`, radius `thumb_radius`. On a labelled rail it is centred in the row.
  - Title: semibold 13.5 at `(img.right+10, top+7)`, width `full_w − 58`, ellipsised. Colour is the accent when this collection is the queue's active source (`widgets::active_state`), else text (`shell.rs:861`).
  - Subtitle: regular 12, text_dim, at `top+26`. A "kept downloaded" mark goes first when it applies (`shell.rs:864-868`).
  - **Cover play button** (only when labels are visible, `a > 0`).
    - A square in the cover's middle: `side = clamp(min(w,h) − 10, 0, 26)`, so 26 for a 36 cover (`shell.rs:431-434`).
    - On hover: scrim `shade(0.45·p)` and a white triangle size 7, p = anim_bool(0.12).
    - Click → `Action::PlayCollection(target, false)` (`shell.rs:823-831, 842-856, 875-876`).
    - Right-click on it opens the same card menu.
  - **Download veil** over the cover while it downloads (`widgets::download_veil`).
  - **Pinned badge**: circle r8 `shade(0.8)` at the cover's bottom-right −1, with a PIN icon 10 pt white tilted `PIN_TILT = 45°`. Shown on the rail too (`shell.rs:848-853`).
- **Row interactions** (`shell.rs:870-886`).
  - Click → `Action::Open(target)`. The target is remembered as "first click".
  - Double-click on the same target, when it is the active source:
    - playing → nothing;
    - paused → `Action::TogglePlay`;
    - not active → `PlayCollection(target, false)`.
  - Right-click → `widgets::card_menu_contents(c, liked=false, pin=Some(pinned))` (`shell.rs:838`, `widgets.rs:1023-1074`): Play, Shuffle play, Play next, Add to queue, Open, [Save/Remove library for albums], Download, [Show in folder], Pin/Unpin playlist, divider, Copy link.
  - Collapsed: a side tooltip with the title.
- **Drag/drop target** (`shell.rs:797-809, 833-836, 888-895`). A song row dragged from any list can drop on:
  - the user's own playlists: id starts with `PL`, or is `LM` (Liked Music).
  - Held over: fill `accent @ 0.18` and a 1.5 pt accent stroke.
  - The list auto-scrolls near its edges (`row_drag::scroll_targets`).
  - Dropped on `LM` → `Action::Like(track, true)` and the toast "status-added-liked".
  - Dropped on another playlist → `add_to_playlist(id, [track], Duplicates::Ask)`. This leads to the backend add-to-playlist request (playback/§2.1, §2.13 and §9).

#### 1.2.4 Bottom block (`shell.rs:898-931`), laid out bottom-up

1. **Settings** nav item (SETTINGS icon, label `settings-title`) → `Go(Page::Settings)`. Selected while `settings_open`.
2. **Spotify-transfer card** while a transfer is running (`transfer::sidebar_visible` / `sidebar_card`, 58 pt) (`shell.rs:901-903`).
3. **Update card**, 52 pt, when the updater state is `Ready` or `Available` (`shell.rs:904-924`).
   - Fill `accent @ (0.22 + 0.12h)`, radius `corner(12)`.
   - SPARKLES icon 18.
   - Title semibold 13.5 at (46, 17): "Restart to update" or "Update available".
   - Second line regular 12 at (46, 35): "Onii-Sound {v}" at 0.75 alpha.
   - Click when Available → release notes dialog. When Ready → `restart_to_update()`.
   - Desktop only.

#### 1.2.5 Sidebar resize (desktop) (`shell.rs:934-1034`, `mod.rs:2373-2378`)

- Active only when fully expanded (`collapse < 0.01`), not a rail, and Now playing is closed (or a drag is already under way).
- Hit strip: 6 pt wide inside the right edge, from `top + 56` to the bottom, cursor ResizeHorizontal.
- The width follows the pointer once it has moved more than 0.5 pt, keeping the grab offset. It clamps to [200, 300] and to the room left.
- On release the width is saved to the data-dir file `sidebar_width`, as an integer (`shell.rs:449, 502-511`).
- Double-click → back to the theme width and delete the file (`shell.rs:514-518`).
- Hover/drag shows a 2 pt line `text @ 0.3·shown`, shown = anim_bool(0.12) (`shell.rs:1029-1032`).

**Phone mapping (sidebar).**
- Replace with a **bottom tab bar**: Home · Explore · Library · Listen together, with the same icons and the same selection rules (Explore also lit on Mood; Library lit on any LibTab).
- **Re-tapping the active tab = refresh** (desktop "click the page you're on refreshes", `mod.rs:1576-1580`), plus scroll to top.
- The sidebar playlists list becomes Library › Playlists (pinned first; card menu on long-press).
- Settings moves behind the account avatar in the top app bar.
- The update card does not apply (Play Store).
- The transfer card becomes a banner on the Transfer page or in Library.
- The sign-in prompt stays as a Library/Home banner.
- Drag-to-playlist is replaced by "Add to playlist" in the long-press menu.
- Collapse/rail, resize and the hamburger do not apply.

---

### 1.3 Top bar (`shell::top_bar`, `shell.rs:1100-1396`)

**Row and spacing.** Horizontal row with `item_spacing.x = 4`, on top of an optional theme band, frost or capsule (`shell.rs:1114-1171`).
- The row starts at the central panel's top margin: 7 or 14 pt.
- It is about `search_look.height (42)` tall. The page starts 6 pt below (`mod.rs:2422`).
- Band (glass themes): `[alpha, px]`. It fades in with scroll (`page_scrolled / 40`) when `band_on_scroll`. The minimum shade while scrolled is `MIN_BAND_SHADE = 0.55` (`shell.rs:1098, 1119-1155`).

**Left to right:**
1. *(macOS)* a gap past the traffic lights (`titlebar::left_gap`, lights rect 84×56), plus `(36 + 4)·collapse` for the sidebar button (`shell.rs:1175-1194`).
2. *(themes with logo_in_bar, rail only, row ≥ 620)* the brand text, 136 wide. Click → Home (`shell.rs:1179-1192`).
3. **Back:** `icon_button(CHEVRON_LEFT, 20)`. The button is 36×36 (size + 16), hover disc `glass(0.10·h)`, tooltip "Back".
   - Click → `nav_back()` (`shell.rs:1195-1198`).
   - It is never disabled visually, even with an empty stack.
4. **Forward:** `icon_button(CHEVRON_RIGHT, 20)` → `nav_forward()` (`shell.rs:1199-1201`).
5. **Refresh:** custom 36 pt round button (`shell.rs:1040-1067`).
   - rotate-cw arc: radius 9 on a 24 grid, 315° sweep, stroke 2 units.
   - Hover disc `glass(0.10·h)`, press scale 0.9.
   - Tooltip "nav-refresh-shortcut". Click → `refresh()` (`shell.rs:1202-1204`).
6. 12 pt space, then an optional lead (centred search, setting `centered_search_bar`; `search_box_layout`, `shell.rs:1074-1095`).
7. **Search box** (`shell.rs:1226-1381`).
   - Size: `width × max(height, 30)` = W×42.
   - Shape: radius `min(search_radius = 21, h/2)`, i.e. a pill.
   - Fill `glass(search_alpha·rest + 0.05·focus)`:
     - `rest = lerp(idle_alpha, 1, focus)`;
     - `focus = anim_bool("search-focus", 0.2)`;
     - `open = anim_bool("search-open", suggesting, 0.15)`.
   - Theme options: `color`, `open_color`, `attached` (square bottom corners while the dropdown shows), focus ring/underline in `focus_color` (or "accent"), `search_border`, `max(0.25·focus)` edge stroke.
   - Search icon 17 at `left + 22`, text_dim (accent with `accent_icon`).
   - Text field from `left + 42` to `right − (clearable ? 78 : 46)`, regular 15, no frame.
   - Placeholder (text_faint): "nav-search-podcasts" when podcasts are shown, else "nav-search-music".
   - The whole pill focuses the field on click. The cursor is a Text cursor.
   - **Recognize** (Shazam) button: 30 pt at `right − 25`, HEADPHONES 16.
     - Accent while listening.
     - Name and tooltip: "recognize-overline" / "recognize-cancel".
     - Click → `recognize::toggle` (`shell.rs:1324-1337`).
   - **Clear (X)** button: 30 pt at `right − 57`, X 16, only when there is text.
     - Click clears the text and suggestions, then immediately fetches suggestions (`suggest_due = now`) and keeps focus (`shell.rs:1338-1353`).
8. **Right side** (right-to-left): `right_gap`, then the **account button**. Before it (to its left), a loading spinner while `app.loading` (`shell.rs:1383-1393`).

**Account button** (`shell.rs:1400-1420`): 36 pt square, radius 18.
- Signed in: a disc `lerp(accent, black, 0.35)` plus the avatar image (circle-clipped), or the name's first letter bold 16, white.
- Signed out: a disc `glass(0.12)` plus USER 18 text_dim.
- Click → `settings_tab = Account; settings_page = true; Go(Settings)`.
- With the app's own notched title bar (Windows), it moves into the notch: a 30×24 button with avatar radius 11 (`shell.rs:1104-1113`). While NP is open the notch belongs to NP.

#### Search behaviour

- **Focus:** click the pill, or Ctrl/Cmd+F without Shift (`shell.rs:1354-1356`).
  - When it gains focus with an empty box while signed in, suggestions are requested immediately. They show recent searches (`shell.rs:1321-1323`).
- **Debounce:** each edit clears the selection and sets `suggest_due = now + 0.22 s` (`shell.rs:1357-1364`).
  - An emptied box clears suggestions at once.
  - When due (`responses.rs:170-184`):
    - text parses as a link → `Req::Link { link, to: LinkUse::Preview }`, only for song links not already previewed;
    - otherwise, when non-empty or signed in → `Req::Suggest { query, round: suggest_round }`.
- **Reply** `Resp::Suggest { query, round, terms, hits }` (`responses.rs:284-292`).
  - Kept only if `round == suggest_round` and `query == search_text.trim()`.
  - Explicit song hits are dropped when hidden.
  - Stored as `suggestions = (query, terms, hits)`.
  - `suggest_round` increments on a forget or an account change, so stale replies are dropped.
- **Pasted link:** pasting a link into a focused box replaces the whole text (`shell.rs:1302-1305`).
- **Keyboard** (`shell.rs:1279-1301`). Only with no modifiers, and only when the suggestions match the typed text.
  - ↓: none → 0 → … → last → none.
  - ↑: none → last → … → 0 → none.
  - Index space: terms first, then hits.
- **Enter** (on lost focus with Enter) (`shell.rs:1365-1381`):
  - a selected hit → `Action::Open(hit.target)`;
  - else, if the selected term (or the typed text) is a link → `Action::OpenLink(link, shift_held)`. Shift+Enter queues a song link;
  - else a non-empty query → `Action::Go(Page::Search(q))` and clear the suggestions.

#### Suggestions dropdown (`shell::suggestions`, `shell.rs:1423-1579`)

- **Shown while** (focused, or a forget press is held, or a row menu is open) **and** there is something to suggest (terms, hits, or a link) **and** NP is closed.
- t = anim_bool("suggest-open", 0.15).
- **Placement:** Area at Order::Foreground, at `box.left_bottom + (0, gap)`.
  - `gap = attached ? 0 : 6 − 6(1−t)`: slides down 6 pt while fading.
  - `drop_grow` themes scale 0.85 → 1 about the top edge.
  - Opacity t. Not constrained to the window.
- **Frame.**
  - Fill `menu_fill()`, or the frosted menu colour.
  - Radius `drop_radius ?? 14` (bottom corners only when attached).
  - Optional ring; inner margin 6.
  - Shadow offset (0, 10), blur 30, `shade(0.5)`.
  - Width = box width − 12.
  - Max height = `max(window.bottom − box.bottom − gap − 20, 80)`. It scrolls beyond that, and each new query starts at the top.
- **Term rows:** 40 pt tall (`shell.rs:1514-1558`).
  - Hover/selected fill `glass(0.08·h)`, radius `item_radius = 8`, h = anim_bool(0.1).
  - Icon 15 at `left + 20`: HISTORY for past searches, SEARCH otherwise.
  - Text at `left + 42`: the typed prefix in semibold 15 text, the rest regular 15 text_dim, truncated (`suggestion_text`, `shell.rs:1707-1717`).
  - **Picked on press**, not on release (`pick()`, `shell.rs:1626-1628`): clear suggestions and `Go(Search(term))`.
- **Past search remove:** a TRASH_2 15 pt button at `right − 22` (30 pt hit), hover disc `glass(0.12)` (`shell.rs:1526-1551`).
  - On press it sends `Req::ForgetSearch(token)` (`shell.rs:1549`), bumps `suggest_round` and `forgets_pending`, and keeps focus.
  - The row folds away over `secs(0.18)`, ease-out-cubic: height `(40 + gap)·(1−e)`, opacity `1−e` (`shell.rs:1495-1513, 1563-1568`).
  - `Resp::SearchForgotten` decrements `forgets_pending`. At 0 it re-requests suggestions (`responses.rs:277-283`).
- **Hit rows** (songs/videos/artists/albums) (`shell.rs:1631-1694`).
  - A 9 pt separator with a hairline, inset 12, comes first when there are terms.
  - Rows are 56 pt tall:
    - art 40×40 centred at `left + 30` (round, r20, for artists; else `min(thumb_radius, 6)`);
    - title semibold 14.5 at `art.right + 12`, `cy − 19`, with an explicit badge;
    - line regular 13 text_dim at `cy + 2`: the subtitle, or "Artist • {audience}".
  - Pick → `Action::Open(target)`: a song starts a radio, others open their page.
  - Right-click → the card menu. A menu action that navigates closes the dropdown; otherwise the box is refocused.
- **Link row** (instead of everything else when the text is a link) (`shell.rs:1587-1622`).
  - Previewed song: a hit row with "{artists} • link-queue-hint".
  - Otherwise an icon plus a label: song → MUSIC "link-play-song"; album DISC_3; playlist LIST_MUSIC; artist USER; resolve LINK; jam USERS.
  - Rows are 40 pt, or 56 with an error/hint line.
  - Pick → `Action::OpenLink(link, shift)`.

**Phone mapping (top bar).**
- Use an Android top app bar per tab, with:
  - a search icon, or a tappable search field on Home/Explore. Opens a **full-screen search screen** with the same field, the clear and recognize buttons, and the dropdown rendered as a full-height list (same row heights 40 / 56, same separator, same press-to-pick, trash on history rows, same 0.22 s debounce and round logic);
  - the account avatar (36 dp) → Settings › Account.
- Back = Android system back / predictive back using the same `nav_back` chain. Forward is dropped; keep the stack for parity, but no UI.
- Refresh button → **pull-to-refresh** on each page, plus a tab re-tap.
- The loading spinner moves into the app bar or a thin progress line.
- Arrow-key navigation applies only with a hardware keyboard. Shift+Enter "queue link" → a long-press on the link row, or a "Add to queue" chip.

---

### 1.4 Player bar (`shell::player_bar`, `shell.rs:1871-2629`)

The docked bar is the full window width × 86. Content row: `row = full` inset by `bar_pad = [16, 6]` (x, top) (`shell.rs:2101-2103`). `cy = row.center.y`.

#### 1.4.1 Whole-bar gestures

- **Click on empty bar space** → `Action::OpenNowPlaying(!np_open)` (`shell.rs:1873-1877`). Clicks between the art, title and artists count as empty space too (`shell.rs:2197-2200`).
- **Touch swipe** (`bar_swipe.rs`, called at `shell.rs:1879`). Only real touch events count; a mouse never triggers it (`bar_swipe.rs:66-82`).
  - Up → open NP (only if something is current).
  - Down → close.
  - Thresholds:
    - `DISTANCE = 40 pt` vertical;
    - `|dy| ≥ STEEP (1.5)·|dx|`;
    - duration ≤ `LONGEST = 1.0 s`;
    - must start inside the bar, may end anywhere;
    - cancelled touches never count;
    - a swipe that another widget took as a drag (seek line, volume, lyrics scroll), even on the landing frame, is not a swipe (`bar_swipe.rs:10-61`).
  - The same helper is used by NP with key "np" and `under` = the sheet.

#### 1.4.2 Progress / seek line (`shell.rs:1935-2099`)

- **Track rect:** full width, inset by `max(floating ? bar_radius : 0, progress_inset)`.
- **Position:**
  - `edge_y = track.top` by default (`progress_at = Top`).
  - Options: Bottom, or AboveTransport: a line over the transport, width `clamp(0.34·W, 220, 520)` or a theme fraction, with the time above it.
- **Hit targets.**
  - Main: 14 pt tall going down from the edge (`shell.rs:1943-1950`).
  - "Lip": `SEEK_LIP = 6 pt` above the edge, on its own Middle-order Area so it reaches over the page / NP / floating queue (`shell.rs:1869, 1966-1982`).
  - With the setting `seek_knob_always`: a separate knob target `2·thumb_px` square (`shell.rs:1955-1965`).
- **Drawing.**
  - Line height `thick = progress_px (3) + 2·h`, h = anim_bool("progress-h", hovered or dragged, 0.15) (`shell.rs:2004-2009`).
  - Track `glass(0.12)`. Fill = progress colour (accent by default), deepened to ≥ 3:1 on light bars (`shell.rs:1887-1892`).
  - Optional multi-stop gradient. A-B loop overlay (`ab_loop::paint_loop`).
- **Knob:** circle radius `7·h` (or 7 always), on a Middle layer above NP (`shell.rs:2029-2063`).
  - Colour: progress colour, or the theme colour. On light bars it is white with a 1 pt `shade(0.15)` ring. Optional pill knob / centre dot.
- **Hover time tip:** `fmt_time(t)` for the pointer x, semibold 12, white, on `shade(0.75)` (or `tip_fill`) (`shell.rs:2064-2074`).
  - Padding 12×6, radius `menu_radius`, centred 16 pt above the line, on a Foreground layer over everything.
- **Seeking.**
  - Primary-button drag sets `seek_drag = t`, so the line and time follow.
  - Release or click → `Action::Seek(t)`, `seek_drag = None` (`shell.rs:2076-2088`).
  - A drag whose target vanished mid-drag still commits (`shell.rs:2089-2099`).
  - The pointer cursor only shows when `total > 0`.
  - The displayed position is `seek_drag`, or `audio.status.position_smooth()`, clamped to total. Total = the stream duration, or the track's listed duration (`shell.rs:1916-1921`).
- **Mouse wheel over the line seeks** (`seek_wheel.rs`). Not on phone.
- **Right-click on the line, knob or lip** → the A-B repeat menu (`ab_loop::loop_menu`, `shell.rs:1954, 1998, 2002`). §9 covers it.

#### 1.4.3 Left: song block (`shell.rs:2182-2410`)

- **Art.** `art_side = clamp(thumb_px ?? bar_height − 26, 28, 64)`, so 60 at 86.
  - Centre x = `row.left + 30` (SongLeft); `song_x = art_x + art_side/2 + 14` (`shell.rs:2121, 2142-2157`).
  - Radius `thumb_radius ?? theme thumb_radius + 1` = 6.
  - Optional theme disc/record/glow.
  - Hover: scrim `shade(0.45·ah)` plus CHEVRON_UP (CHEVRON_DOWN when NP is open) 22 white (`shell.rs:2240-2243`).
  - Click → `OpenNowPlaying(!np_open)`.
- **Title.** `title_at_elided` at `(song_x, cy − 19)`, semibold 15, text colour, explicit badge, width `w` (`shell.rs:2247-2254`).
  - `w = title_w(room) = max(min(max(row.w·0.3 − 110, 80), room), 10)` (`shell.rs:2124`).
  - Room (SongLeft) = `row.center.x − half − 18 − 14 − song_tail − x` (`shell.rs:2190`).
  - Tooltip with the full title when elided.
  - Click → `OpenNowPlaying(true)`.
- **Byline** at `cy + 2`, regular 13.5, text_dim (`shell.rs:2255-2343`).
  - Each artist: `"{name}, "` (last without the comma). Clickable when it has an id → `Open(Artist(id))`. Underlined (1 pt text_dim) on hover. Tooltip with the full line when clipped.
  - Then **" • {album}"** if the album fits (≥ `ALBUM_MIN_W = 48` pt left) without changing the layout-fit decision → `Open(Album(id))`.
  - Themes with `byline_marquee` scroll a too-long byline while hovered: speed 30 pt/s (or cycle/`marquee_secs`), gap 40, edge fades (`shell.rs:2261-2289`).
- **Like heart** at `(text_end + 24, cy)`, hit 36 (`shell.rs:2344-2396`).
  - `text_end = min(max(title.right, byline end), x + w)`.
  - Hover disc r18 `glass(0.1·lh)`.
  - Size `19 · (1 + (like_hover_scale − 1)·lh) · (1 + 0.25·sin(pop·π))`, pop = anim_bool(("liked", id), liked, 0.3): a bounce on like.
  - Outline colour lerps to RED. Filled RED when liked.
  - Liking uses `ratings::like_gesture`: an un-like needs a **hold** when confirm-unlike is on, with a progress ring and a hint (§2.14).
  - Fires `heard_like_action(!liked)` → `Action::LikeHeard{..}`.
  - Themes with `like_on_hover` hide it at rest unless liked, hovered or focused (fade anim_bool 0.15).
- **Dislike** (setting `rating_settings.player_button`): 34 pt at `heart + 36` (`ratings::player_button`) (`shell.rs:2397-2399`).
  - Hidden in a narrow bar unless the song is disliked: it needs `row.center.x − half − 32 − 116 − song_x ≥ MIN_TITLE_W (80)` (`shell.rs:2174-2180`).
  - `song_tail` = 116 with dislike, 80 without.
- **More (⋮)** 30 pt at `(menu_x + 34, cy)` (`shell.rs:2400-2409`). It opens the song menu **upward** (`RectAlign::TOP_START`).
- **Right-click anywhere on the song block** (art, title, artists, album, the block itself) → the same `widgets::song_menu(track, liked, remove)` (`shell.rs:2195-2201, 2359-2371`).
  - "Remove from playlist" is offered when the playing entry came from the user's own playlist row. That row is frozen while the menu is open.
- **Empty state:** no song means no left block.

#### 1.4.4 Centre: transport (`shell.rs:2412-2514`)

- **Centre** = `(row.center.x, cy)`, plus theme shifts (SongMiddle layout: `row.left + 130`).
- Button rect = `(size + 16)` square, via `icon_button`.

| Control | dx (normal / tight) | Glyph, size | Action |
|---|---|---|---|
| Shuffle | −124 / −108 | SHUFFLE 18 | `toggle_shuffle()`. Active dot when shuffled |
| Previous | −64 / −56 | SKIP_BACK 22 | `prev()` |
| Play/Pause | 0 | disc r23 (46 hit) | `toggle()` |
| Next | +64 / +56 | SKIP_FORWARD 22 | `next()` |
| Repeat | +124 / +108 | REPEAT / REPEAT_1 18 | `repeat = repeat.next()` (Off → All → One). Active dot when not Off |

- **Active dot:** circle r2 accent at `(btn.center.x, min(btn.bottom + 2, dot_floor))`. `dot_floor = full.bottom − 5 (− progress_px when the line is at the bottom)` (`shell.rs:2415, 2426-2428`).
- **Play button** (Disc style, default) (`shell.rs:2449-2498`).
  - Circle r `23·scale`, white (dark text colour in light mode). Glyph colour `on_text`.
  - `scale = play_scale · (pressed ? 0.92 : 1 + (play_hover_scale − 1)·ph)`.
  - Other styles: Bare, Ghost, Accent (Accent forced by the setting `accent_controls`).
  - **Morph:** m = anim_bool("play-morph", playing || buffering, 0.18). m > .5 → pause bars size `8·max(2m − 1, .4)`; else triangle `8.5·max(1 − 2m, .4)`.
  - **Buffering:** a 20-point arc radius 9, stroke 2.5, rotating at 6 rad/s; repaint at 33 ms.
- **Time** placement: `time_at = Right` (default) puts it beside the volume, see §1.4.5. UnderTransport and AboveProgress place it under or over the transport (`shell.rs:2499-2514`).
- **Time label** (`mod.rs:3000-3028`): regular 13, text_dim. Format `"m:ss / m:ss"`, or with the setting `time_left` `"-m:ss / m:ss"`.
  - Clicking it toggles `time_left`, which is persisted (`widgets::time_toggle`, `widgets.rs:1940`).
  - Its hit width = the widest possible label, so it never shifts.

#### 1.4.5 Right: buttons (`shell.rs:2516-2628`)

Right to left from `row.right`, step `right_button_step = 40`. Icon size `18·icon_scale`. Button `min(size + 16, 40)` square centred at `rx − 18`. Opacity `icon_alpha`.

1. **Now playing** CHEVRON_UP / CHEVRON_DOWN, active while open → `OpenNowPlaying(!np_open)`.
2. **Mini player** PICTURE_IN_PICTURE, tooltip "ui-mini-shortcut" → `Action::Mini(true)`.
3. **Queue** LIST_MUSIC, "Queue (Q)", active = `queue_shown()` → `toggle_queue()`.
   - `queue_shown` = the NP Up next tab when NP is open, else the side drawer (`actions.rs:783-793`).
4. **Lyrics** MIC_VOCAL, active = NP open on the Lyrics tab and the song has lyrics → `toggle_lyrics()` (`actions.rs:758-768`).
   - Behaviour: on lyrics already → the Art tab; otherwise open NP on Lyrics.
5. **Output device / "Play on"**, MONITOR_SPEAKER or the destination's icon (`shell.rs:2548-2576`).
   - Active while connecting or playing remotely.
   - Name says "Connecting to / Playing on / Couldn't play on / Play on {name}".
   - Click opens `pages::play_on_menu` (320 wide, above). §4 covers it.
6. **Speed** (only with Settings › Playback speed on) SLIDERS_HORIZONTAL (`shell.rs:1773-1849, 2577-2580`).
   - Lit with an accent dot when speed, transpose or reverb is not normal.
   - Tooltip lists the changes, e.g. "1.25× · +2 semitones · Reverb 40%".
   - Click opens a 248-wide card: Speed slider (step 0.05, home 1), Transpose (±MAX_SEMITONES, step 1), Reverb (0–100, step 5), room-size chips, "Back to normal".
   - Disabled inside a jam.
7. **Volume** (`shell.rs:2581-2621`).
   - Normal: slider 90×20 at `rx − 96`, icon 32 pt at `slider.left − 18`.
   - Compact: icon alone at `rx − 16`.
   - Icon: VOLUME_X at 0, VOLUME_1 below 0.5, VOLUME_2 otherwise. Colour text_dim → text on hover.
   - **Click the icon → mute toggle** (`mini::toggle_mute`, restoring from `unmute_id()`).
   - **Compact popup:** 140×40 at `(icon.x, bar.top − 30)`, radius `corner(20)`, `menu_fill_solid`, 1 pt `glass(0.08)` border, with the slider inside (width − 32).
     - It opens on icon hover and stays open while the pointer is over icon ∪ popup (+4) or a button is down.
     - Fade anim_bool(0.12).
   - **Slider** (`shell.rs:2653-2684`).
     - Track 4 pt `glass(0.15)`, radius 2.
     - Fill text_dim → text on hover (accent with `accent_controls`).
     - Knob r `2 + 4.5·vh`, vh = anim_bool(0.15).
     - Click/drag sets the volume to the x fraction.
     - Wheel nudges `volume_wheel::PER_PX` per point.
     - On hover the percent "NN%" (semibold 12) shows 12 pt above the knob on a Tooltip layer.
8. **Time** (Right layout) left of the volume icon, gap 10 (4 when compact), shown only if it fits (`shell.rs:2622-2627`).

#### 1.4.6 Narrow-bar degradation (`shell.rs:2110-2180`)

- `free(half) = row.right − 200 − speed_w − (row.center.x + half + 12)` (SongLeft). `speed_w` = 40 when the speed button shows.
- **Tight transport** when `free(141) < 140 + time_w`. Then `half = 125` (else 141) and the transport offsets shrink as in the table.
- **Compact volume** when `free(half) < 140 + time_w`, or the theme sets `volume_on_hover` / `hide_volume`.
- **Time shown** only if `free(half) ≥ (compact ? 36 : 140) + time_w`.
- **Album** in the byline only when adding it does not change these three decisions.
- **Dislike** folds into the song menu as above.

#### 1.4.7 Phone mapping (player bar)

- The bar becomes the **mini player above the bottom tab bar**, keeping:
  - the progress line along its top edge (3 dp; seekable only in NP, or keep drag-to-seek with the 14+6 dp hit);
  - art 60 → about 48 dp with the hover chevron dropped;
  - title and byline (artist taps open the artist);
  - heart (with hold-to-unlike);
  - play/pause (same morph and buffering spinner);
  - next.
- Tap the empty area, art or title → open the NP sheet. Swipe up / down use the exact `bar_swipe` thresholds. Long-press on the song block = right-click song menu.
- Shuffle, Previous, Repeat, Queue, Lyrics, Output, Speed, Volume and the time label move into the full-screen NP sheet.
- Volume → hardware keys / system volume. Keep the in-app slider only in NP if desired.
- The mini-player (window shrink) button → Android PiP for videos only.
- Hover tips → show the time tip while dragging the seek line.

---

### 1.5 Up next drawer (shell part only; §2.1, §2.13 and §9 covers rows and drag)

- **Slide:** q = anim_bool("queue-drawer", `queue_open && !np_open`, 0.25), about 0.16 s (`mod.rs:2379`). The drawer is never shown while NP is open; NP has its own Up next tab.
- **Header** (`shell.rs:2726-2783`).
  - Below the window-button notch if they overlap.
  - Optional theme "queue card" header with cover art, 44 tall.
  - "Up next" bold 20 (or uppercase 13), ellipsised.
  - Right side: Close X 16 → `queue_open = false`.
  - Clear queue TRASH_2 15 → `Action::QueueClear`, shown when there is more than the current song.
  - Save queue LIST_PLUS 15 → `AddToPlaylist(queue.songs_once())`, signed in only.
- **Body** (`queue_list`, `shell.rs:2816-2885`).
  - "Playing from {source}". Click → open it; Liked Music → Library › Songs (`shell.rs:2795-2812`).
  - The "Play similar songs automatically" checkbox (`autoplay`).
  - The jam order row (host only).
  - The list, scrolled to the current index when it changes.
- **Phone:** the drawer goes away. The Q button / palette "Queue" maps to the NP sheet's Up next tab. The narrow (< 1000) floating variant is the closest desktop analogue to a full-height sheet.

---

### 1.6 Navigation model

**Page enum** (`mod.rs:80-96`): `Home`, `Explore`, `Mood(params)`, `Library(LibTab)`, `Search(query)`, `Album(id)`, `Playlist(id)`, `Artist(id)`, `Settings`, `Transfer`, `Jam`.

**LibTab** (`mod.rs:98-135`), in order: Playlists, Saved ("Songs"), Songs ("Liked songs"), Albums, Artists, Podcasts, History, Uploads, Downloads.

**NpTab** (`mod.rs:137-145`): Lyrics, UpNext, Related, Comments, Art. Persisted only as `np_art` = (tab == Art) (`mod.rs:1388, 2703`).

**State** (`mod.rs:528-570`): `page`, `start_page`, `back: Vec<Page>`, `forward: Vec<Page>`, `page_changed` (transition clock), `page_insets`, `page_scrolled`, `loading`, `load_failed`, `offline`, load ids `loads` / `page_load` / `home_load`, `online_check` / `online_wait`, and search-box state.

**`go(page)`** (`mod.rs:1559-1585`):
1. `Artist(id)` whose id is really a list id (a podcast show) → `Playlist(id)`.
2. `np_open = false` (any navigation closes Now playing).
3. `Settings` is **not a page visit**. Set `settings_open = true`, clear the settings query, return. No history entry; the page under it stays.
4. Otherwise `settings_open = false`. A `Search(_)` page clears `search_all` (Show all).
5. **Same page → `refresh()`**: no history change, no transition.
6. Else push the old page on `back`, **clear `forward`**, then `page_loaded()`.

The history stacks are unbounded (`Vec`). Deleting a playlist (`leave_playlist`) leaves its page for `Library(Playlists)` if it is open, then removes that page from `back` and `forward` and dedups both (`undo.rs:153-163`).

**`nav_back`** (`mod.rs:1588-1601`). The first matching rule wins:
1. full screen → leave full screen;
2. else NP open → close NP;
3. else Settings open → close Settings;
4. else a search "Show all" open → close it;
5. else pop `back`: push the current page on `forward`, then `page_loaded()`.

**`nav_forward`** (`mod.rs:1603-1608`): pop `forward`, push the current page on `back`, then `page_loaded()`.

**Show all** (`mod.rs:1759-1782`): a sub-view of the search page.
- Opening it clears `forward` and restarts the transition (`page_changed = −1`). Back closes it.
- It applies only while on the same query and scope, and Videos is not hidden.

**`refresh()`** (`mod.rs:1613-1632`).
- Reloads the page's list (album, playlist, Liked, Saved) even if it is cached, and re-requests the current search or scope.
- Runs `page_loaded()` but **keeps `page_changed`**, so there is no transition.
- Triggers: the Refresh button, F5 / Ctrl+R, clicking the current sidebar item, Try again, `Resp::Reachable(true)` while offline.

**`page_loaded()`** (`mod.rs:1647-1745`). Runs on every visit; every visit refreshes and shows the cached copy meanwhile.
- **Resets:**
  - `offline_play_pending`;
  - `page_changed = −1`, stamped with the frame time in `logic` (`mod.rs:2034-2036`);
  - cancel autoscroll;
  - `online_check = None`, `online_wait = 5`;
  - `reset_search()`: the box holds the query on a Search page, else is empty; suggestions are cleared (`mod.rs:1635-1642`);
  - drop a pending `Link::Resolve`;
  - clear the settings query;
  - clear transfer picking when not on Search;
  - move the list to the front of the LRU (`lists.move_to_front`).
- **Requests per page:**

| Page | Request | Condition |
|---|---|---|
| Home | `Req::Home(None)` via `request_home` (new `home_load` id) | not already `home_loading` |
| Explore | `Req::Explore(preferred_artist_ids())` | always |
| Mood(p) | `Req::Mood(p)` | the cached mood differs |
| Search(q) | `Req::Search(q)` or `Req::SearchSignedOut(q)` for a transfer's own query (`mod.rs:1785-1787`) | the cached search differs |
| Search(q), Library/Uploads tab | `Req::SearchIn{query, scope}` | that tab is not loaded (`mod.rs:1736-1744`) |
| Album / Playlist(id) | `visit_list(id, is_album)` → lists module requests | always |
| Artist(id) | `Req::Artist(id)` | always |
| Library(History) | `Req::History` | signed in |
| Library(Uploads) | `Req::Uploads` | signed in |
| Library(Songs) | `visit_list(LIKED_MUSIC)` | signed in |
| Library(Saved) | `visit_list(LIBRARY_SONGS)` | signed in |
| Library(Downloads) | none: read the download index from disk, clear the `all_downloaded` cache | always |
| Library(other) | `Req::Library` (sets `library_requested`) | signed in |
| Settings / Transfer / Jam | none | — |

- **Loading:** `loading = (request or list loading) && !cached`. The spinner shows only for pages with nothing cached (`mod.rs:1704-1720`).
- **Failure tracking:** each request carries `page_load`, so a failure for a page already left is ignored (`Resp::LoadFailed { load, .. }`, `responses.rs:818-822`).

**Offline / failed page** (`pages.rs:130-196`).
- Not offline: "nav-load-failed" plus Try again → `refresh()`.
- Offline: a centred WIFI_OFF 56 pt, a heading (bold 20), a message, and pills Try again / Downloads.
- Back-off: `Req::Reachable` is sent after 5 s, then doubling to 60 s max (`mod.rs:3032-3033`, `pages.rs:136-141`).
- `Resp::Reachable(true)` → `refresh()` (`responses.rs:825-829`).
- Otherwise a shimmer skeleton (`widgets::skeleton`).

**Page transition** (`pages.rs:21-32`).
- `t = ease_out((now − page_changed) / secs(0.32))`.
- Page opacity `0.15 + 0.85·t`.
- Extra top space `18·(1−t)`, plus the theme's `page_rise_px·(1−t)` above the scroll area.
- Within the page, groups cascade in (`arrive.rs`, §1.10).

**Scroll restoration** (`pages.rs:39-41, 65`).
- Each page is one `ScrollArea` with id `("page", page, search_all_shown())`, so **every distinct Page value keeps its own scroll offset** in egui memory for the session.
- It is keyed by value, not by history entry: revisiting `Album(X)` from anywhere restores its offset.
- Not persisted across launches (`persist_egui_memory() == false`, `mod.rs:2549-2551`).
- `page_scrolled` = the current offset. It drives sidebar fill and top-band fade.
- Phone: keep a per-Page-key scroll map in JS (same keying), session-only.

**Start page** (`mod.rs:149-186, 1443-1449`).
- `START_PAGES` keys: home, explore, library, songs, liked, albums, artists, podcasts, history, uploads, downloads.
- Fallback to Home when:
  - the key is unknown;
  - a Library tab other than Downloads is picked while signed out;
  - Podcasts is picked while hidden.
- Set **in place**: no history, `page_changed = 0` (no transition).
- At launch `Req::Home(None)` is always sent with load id 1 (`mod.rs:1083-1084`). Signed in: `Req::Library` (unless the start page asks for it) and `Req::Account` (`mod.rs:1089-1095`).
- Last launch's Home (`home.json`, `HOME_CACHE`, `mod.rs:1520-1527, 2773-2821`), sidebar playlists and account name/avatar (`account_cache`, `mod.rs:1511-1519, 2823-2829`) are shown at once.

**Deep links** (`mod.rs:2009-2022`).
- `crate::deeplink::take_show()` → bring the window back.
- For each link from `crate::deeplink::take()`: cancel resume-on-open, bring the window back, push `Action::OpenLink(link, false)`.
- `open_link` (`actions.rs:525-552`):
  - `Link::Page(target)` → `Open`;
  - `Link::Jam(code)` → join the jam;
  - a known song → play (or enqueue);
  - otherwise `Req::Link{link, to: Open | Queue}`, answered by `Resp::Link` (`responses.rs:519-547`).
- Phone: Android intent filters for `music.youtube.com` / `youtube.com` / `youtu.be` / jam links call the same OpenLink.

**Action dispatch.** UI code pushes to `app.actions`. These are applied in `logic()` after drawing, in order (`mod.rs:2023-2025`, `actions.rs:73-486`). Relevant shell actions:
- `Go(p)` → `go`;
- `Open(Album / Playlist / Artist)` → `go(page)`; `Open(Playlist(LIBRARY_SONGS))` → `Library(Saved)`;
- `Open(Song)` → start radio (or play alone when autoplay is off, or host play-now in a jam);
- `OpenNowPlaying(b)` → `np_open = b` only if something is current (`actions.rs:479-483`);
- `Mini(on)` → `mini.request(on)`;
- `Undo`, `Seek`, `TogglePlay`, `PlayCollection`, `NewPlaylist`, `AddToPlaylist`, `Like`, `LikeHeard`, `Pin`, `Share`.

In a jam as a guest, actions are first rewritten by `jam::guest_action` (`actions.rs:75-82`).

---

### 1.7 Toasts (`mod.rs:1907-1922, 2102-2123`; `shell.rs:2887-2965`; `undo.rs`)

- **State:** `toast: Option<(String, shown_at)>`. A single toast; a new one replaces the old.
- **Creating a toast** (`toast(msg)`):
  1. Strip request URLs (`without_urls`, `mod.rs:3050-3068`).
  2. If un-likes are pending, defer it to `toast_after_unlike`.
  3. Otherwise `settle()`: commit any pending undoable change to the server.
  4. Set `toast = (msg, −1)`, stamped on the next frame.
- **Undo toast** (`toast_undo(msg, Undo)`, `undo.rs:41-46`): the same, but `undo = Some(..)`.
- **Undo kinds** (`undo.rs:13-33`), and what each sends once settled:
  - `Queue(saved)`: nothing;
  - `Unlike`: its like request;
  - `Removal`: `Req::RemoveFromPlaylist`;
  - `Delete`: `Req::DeletePlaylist`.
- The server is told only when the toast goes, the next toast comes, or the app exits (`settle_now`, `mod.rs:2717`).
- **Timing.**
  - Fade in: `shown = ease_out(age / secs(0.25))`.
  - Hold: `toast_hold = max(toast_look.secs (4.1), 1.5)`, or `max(…, 7.0)` when it has Undo.
  - Fade out over `secs(0.4)`. Opacity `t = shown · (1 − clamp((age − hold) / secs(0.4)))`.
  - The toast is removed at `hold + secs(0.4)` (`mod.rs:2102-2113`, `shell.rs:2907-2908`).
  - **Hover keeps it:** while the pointer is over the toast and age > 0.25, age is pinned to 0.25 (`mod.rs:2107-2109`).
  - With Undo, a 1 s repaint keeps the timer running even when hidden (`mod.rs:2120-2123`).
- **Look** (`shell.rs:2910-2955`).
  - Area at Order::Tooltip, pivot centre-bottom, x = window centre.
  - y = `bottom − 104 + 14·(1−t)` (slides up 14 pt). In the mini strip (window < 200 tall): `centre.y + 22`.
  - Frame:
    - fill `menu_fill_solid()`, or the theme colour/alpha, or frosted glass;
    - stroke `border = [alpha, px]` (default none);
    - radius `clamp(radius, 0, 40)` = 12;
    - inner margin 18×12;
    - shadow (0, 8) blur 24 `shade(0.45)`;
    - max width 520.
  - Text regular 14 (theme text colour).
  - **Undo**: 10 pt gap, "Undo" semibold 14, same colour, underline on hover, tooltip "ui-undo-shortcut" (Ctrl+Z), focus ring. Click → `Action::Undo`.
- **Keyboard:** Ctrl/Cmd+Z (not in a text field, no Shift) → Undo while `undo.is_some()` (`actions.rs:666, 690-692`).
- **Phone:** a Material-style snackbar **above the mini player** (same 18 dp gap), centred, max 520 dp, same fade/slide, same hold rules (4.1 s; 7 s with Undo), an "Undo" text button. A touch-and-hold on it pauses the timer. Settle-on-dismiss stays in Rust.

---

### 1.8 Command palette (`palette.rs`), desktop-only

- **Open/close:** Ctrl+K (Cmd+K on macOS), consumed before text fields (`palette.rs:126-155`).
  - It closes and refuses to open while the mini player is busy, a dialog or download confirmation is up, or another modal is on top.
  - Up / Down / Enter / Esc are consumed while it is open.
- **UI** (`palette.rs:292-406`).
  - Modal anchored top-centre at `y = max(0.12·H, 24)`, width `min(560, W − 32)`, backdrop `shade(0.45)`, surface `notes::surface()`.
  - Input row 54 tall: SEARCH 17 at +24, field from +46, regular 16, hint "palette-search". It always keeps focus.
  - A 1 pt divider.
  - List in an 8 pt margin, max height `min(0.6·H, 420)`, scrolled to the top on open or query change.
  - Group headings 28 tall, uppercase semibold 11 text_faint.
  - Rows 38 tall: icon 16 at +20 (or a playlist cover 26×26), label regular 14 at +42, detail regular 12.5 text_faint right-aligned −12. Selected fill `glass(0.10·s)`, s = anim_bool(0.1).
  - Hover selects a row only when the pointer moved.
  - Esc or a backdrop click closes.
- **Entries** (`palette.rs:158-226`). Group order, with ties kept in listed order:
  - **Pages:** each START_PAGES entry that can show (HOUSE / COMPASS / DOWNLOAD / LIBRARY), Listen together, Transfer (UPLOAD), Settings, Now playing (when a song is current).
  - **Settings:** 30 sections/tabs (`palette.rs:96-118`). Opens Settings on that tab, pre-filling the settings search when it is a section.
  - **Playlists:** pinned first, with covers.
  - **Actions:**
    - when a song is current: Play/Pause ("Space"), Next ("Ctrl + →"), Previous ("Ctrl + ←"), Shuffle on/off, Like/Unlike ("+", hold-to-unlike gesture when protected), Lyrics ("L"), Full screen ("F");
    - always: Repeat (labelled with the next mode), Show/Hide queue ("Q"), Mini player ("Ctrl + M"), Start / End / Leave jam, Recognize song;
    - signed in: New playlist.
  - **Search:** "Search for {q}" is always last when the query is non-empty.
- **Ranking** (`palette.rs:228-290`). Pure logic, move to Rust.
  - Fuzzy per word, letters in order. +1 per letter, +8 at a word start, +6 for consecutive letters, +4 when the match starts at index 0. Best start wins.
  - +2·(8 − i) for the i-th most recent command (`RECENT = 8`, this session only).
  - Stable sort, then groups ordered by their best entry.
- **run_command** (`palette.rs:454-506`). It leaves full screen first for page-type commands. Search parses links.
- **Phone mapping:** no Ctrl+K. Fold the useful parts into the search screen: when the query matches Pages/Settings/Playlists/Actions, show those groups above the YT results using the same scorer. Optional for v1.

---

### 1.9 Find in list (`find.rs`) and selection

**Find in list.** §2 covers the placement; the shell keeps the state.
- `ListFind` holds one query for one page; switching pages clears it (`find.rs:43-56, 180-186`). Per-list sorts persist (`list_sorts`, max `KEEP_SORTS = 100`, most recent first) (`find.rs:21, 129-137`).
- **Box:** shown when a list has ≥ `MIN_SONGS = 12` visible songs (or a query is set). Size `BOX_W = 260` × `BOX_H = 38`, pill `glass(0.09)` (`find.rs:16-19, 180-231`).
  - SEARCH 15 at +18, field from +34, regular 14, hint "ui-find-list".
  - "{found} of {total}" count, regular 12.5 text_faint.
  - Clear X 14 (26 hit) at right − 19.
  - Focus: click, or Ctrl/Cmd+Shift+F.
- **Matching:** every word, accent- and case-folded (NFD with combining marks removed, lowercased), is found in the title, any artist or the album (`find.rs:273-303`).
- **Sorts:** Default, Title, TitleDesc, Artist, Album, Duration, Reversed. Stable; missing keys sort last; albums are never sorted (`find.rs:25-39, 234-271`).
- **Hold:** a list still loading keeps its own order (`find.rs:139-152`).
- **Shift-click ranges** follow on-screen order (`find::run`, `find.rs:282-288`).
- **Memoized** by (pointer, length, id hash).

**Selection** (`mod.rs:392-435`): `page`, `rows: BTreeSet`, `anchor`, `active` (select mode). Ctrl-click toggles a row, Shift-click picks a range, the Select button turns on select mode. Picks exist only on their own page.

**Phone:** a search field at the list top (same threshold and rules). Selection → long-press enters select mode; taps toggle; no shift-range (optionally drag-select). All `find.rs` logic is pure and should move to Rust (or be ported 1:1 in TS) with the same fold.

---

### 1.10 Keyboard shortcuts

**In-window shortcuts** (`App::shortcuts`, `actions.rs:622-754`; the list shown in Settings, `pages.rs:3863-3906`).
- Skipped while a system-hotkey capture is running.
- "k(key)" = pressed without Ctrl/Alt/Cmd, no repeat, and not while egui wants keyboard input. Ctrl-combos are ignored while a text field is focused.

| Keys | Effect | Notes / source |
|---|---|---|
| Space | `toggle()` play/pause | `actions.rs:642, 706-708` |
| ← / → (no modifiers) | seek −/+5 s (repeat accelerates via `seek_wheel.key`) | not when typing, or with a menu/dialog/palette/modal open; not while a pointer is down; not for a jam guest without control (`actions.rs:670-689`, `seek_wheel.rs:262-283`) |
| Ctrl+→ / Ctrl+← | next / previous | `actions.rs:647-648` |
| Ctrl+↑ / Ctrl+↓ | volume ±0.05 (`nudge_volume`) | `actions.rs:654-655, 795-798` |
| Alt+← / Alt+→, mouse X1 / X2 | back / forward | mouse buttons not while the backup prompt is open (`actions.rs:643-646`) |
| L | `toggle_lyrics()` | `actions.rs:649` |
| Q | `toggle_queue()` | `actions.rs:650` |
| + | like / unlike what's heard (no hold needed) | `actions.rs:651, 727-730` |
| F or F11 | full screen (only when NP is open; with a video, video full screen) | `actions.rs:652, 731-733, 771-780` |
| Esc | in order: cancel a row drag → leave full screen → (Settings open and NP closed) clear the settings search, else close Settings → close NP. Skipped if a popup/modal is open | `actions.rs:653, 734-750` |
| Ctrl+M | mini player on/off (once per press) | `actions.rs:657, 696-698` |
| F5 or Ctrl+R | `refresh()` (once per press, not while editing) | `actions.rs:659-662` |
| Cmd/Ctrl+Q | quit for real (even with close-to-tray) | `actions.rs:664, 693-695` |
| Cmd/Ctrl+Z | undo the toast's action | `actions.rs:666` |
| Ctrl/Cmd+K | command palette | `palette.rs:138` |
| Ctrl/Cmd+F | focus the search box | `shell.rs:1354` |
| Ctrl/Cmd+Shift+F | focus find-in-list | `find.rs:227` |
| Z | video fill (§3) | `pages.rs:3878` |
| Ctrl + / Ctrl − / Ctrl 0 | zoom (egui) | `pages.rs:3883-3884` |

While the mini player is busy, back, forward, L, Q, F, Esc and refresh are ignored (`actions.rs:699-702`).

**System-wide hotkeys** (`hotkeys.rs`, `src/hotkeys.rs:28, 54-67`).
- Commands: TogglePlay, Next, Prev, VolumeUp, VolumeDown, Recognize.
- Defaults: Shift+Alt+P / N / B / = / −; Recognize unbound.
- Polled every frame (`hotkeys.rs:42-74`). Not available on Wayland.
- The capture dialog is a modal 400 wide (`hotkeys.rs:100-167`).

**Phone mapping.**
- Media keys and headset buttons → the Android MediaSession (play/pause/next/prev), already the norm.
- Hardware volume → system volume.
- Hardware-keyboard support is optional: map Space, ←/→, L, Q, Esc → back.
- Drop system-wide hotkeys, zoom, F11, Ctrl+Q.
- "Recognize" hotkey → a Quick Settings tile or home-screen widget (optional).

---

### 1.11 Animation helpers: `arrive.rs` and `pace.rs`

**arrive.rs**: the cascade of cards and rows as a page's groups first come into view.
- Constants (`arrive.rs:13-21`):
  - `FADE = 0.86 s`;
  - `STEP = 0.07 s`;
  - `MAX_SEQ = 14`: items past the 14th start with it;
  - `SLOWEST = 1.5`.
- Speed factor (`arrive.rs:25-28`): `k = min(motion() · animSpeed, 1.5) / animSpeed`, with `motion() = 0.65 / animSpeed · fade`.
  - At default settings k = 0.65, so the effective fade is **0.559 s** and the step is **45.5 ms**.
- `page(ctx, page_changed)`, once per frame before the page: a new `page_changed` resets every group (`arrive.rs:43-50`).
- `group(ui, key)` returns `since`:
  - the time the group's top strip (available width × 24 pt at the cursor) first became visible;
  - `None` if it has never been visible (so off-screen content does not animate later from 0);
  - `None` when animations are off (`arrive.rs:54-71`).
- `progress(since, seq, now) = clamp((now − since − min(seq, 14)·STEP·k) / (FADE·k), 0, 1)` (`arrive.rs:74-78`).
- `item(ui, since, seq, rise, add)` (`arrive.rs:93-122`).
  - Layout is immediate; only painting is transformed.
  - `dy = rise · (1 − easeOutQuint(p))`, with `easeOutQuint(t) = 1 − (1−t)^5`.
  - Opacity × `smoothstep(0, 0.85, p)` = `x²(3−2x)` with `x = p / 0.85`.
  - The clip is shifted by −dy so nothing draws outside the page.
  - It repaints continuously while p < 1. Interaction ids stay stable during the animation.
- **Rise values used:** shelf header 10, cards 16, grid rows 10 (`pages.rs:237-269`). §2 has the rest.
- **RN:** implement as a Reanimated hook `useArrive(groupKey, seq, rise)`. Group start = first `onViewableItemsChanged` / onLayout-visible after the page focus timestamp, reset on navigation.

**pace.rs**: desktop frame pacing.
- `frame()` sleeps the remainder of `0.9 / refresh_hz` since the last frame. Windows only, or `YTM_FPS` (`pace.rs:31-68`).
- `repaint_after(gap)` counts from the frame's start (`pace.rs:73-76`).
- `logic` cadence while playing (`mod.rs:2125-2149`):

| Situation | Repaint interval |
|---|---|
| NP open | 33 ms |
| An equalizer-bars row visible | 16 ms |
| Otherwise playing | 33 ms |
| Buffering, or hidden while playing | 250 ms |
| Paused | none |

- `frame_pace` in `raw_input_hook` caps pointer-move frames at 60 fps unless clicking, typing, scrolling or resizing (`mod.rs:2742-2764`).
- **RN:** not needed. Drive the progress line from a Reanimated shared value interpolating `position_smooth` (FFI position + elapsed while playing). The equivalent is "UI updates are 30 Hz-smooth; no work while paused".

**Other shell animations** (all anim_bool unless noted):

| Animation | Written time | Easing / notes |
|---|---|---|
| Nav hover | 0.15 | |
| Nav select | 0.2 | |
| Sidebar collapse | 0.28·speed | smoothstep |
| Resize line | 0.12 | |
| Search focus | 0.2 | |
| Search open | 0.15 | |
| Suggestions | 0.15 | |
| Suggestion row hover | 0.1 | |
| Forget fold | secs(0.18) | cubic out |
| Progress hover | 0.15 | |
| Play morph | 0.18 | |
| Like pop | 0.3 | sin bounce 25 % |
| Volume hover | 0.15 | |
| Volume popup | 0.12 | |
| Queue drawer | 0.25 | |
| NP open | `np_open_secs` 0.42 | timed, no spring |
| Toast | in secs(0.25), out secs(0.4) | |
| Page fade | secs(0.32) | ease-out |

---

### 1.12 Backend requests and responses touched by the shell

**Requests**

| Request | Sent from |
|---|---|
| `Req::Home(None)`, load 1 | launch, `mod.rs:1084` |
| `Req::Library` | launch, `mod.rs:1091`; `page_loaded` `mod.rs:1701, 1728-1731`; sidebar retry `collections.rs:507-510` |
| `Req::Account` | launch, `mod.rs:1093` |
| `Req::Home(params)` | `request_home`, `mod.rs:1753-1756` |
| `Req::Explore(ids)` | `mod.rs:1673` |
| `Req::Mood(p)` | `mod.rs:1674` |
| `Req::Search(q)` / `Req::SearchSignedOut(q)` | `mod.rs:1675, 1785-1787`; refresh `mod.rs:1623` |
| `Req::SearchIn{query, scope}` | `mod.rs:1625, 1742` |
| `Req::Artist(id)` | `mod.rs:1680` |
| `Req::History`, `Req::Uploads` | `mod.rs:1681-1682` |
| `Req::Suggest{query, round}` | `responses.rs:181` |
| `Req::Link{link, to: Preview / Open / Queue}` | `responses.rs:177`; `actions.rs:540, 551` |
| `Req::ForgetSearch(token)` | `shell.rs:1549` |
| `Req::Reachable` | `pages.rs:141` |
| `Req::HomeMore(token)` | infinite scroll on Home, `pages.rs:75-80` |
| `Req::PlayCollection{target}` | sidebar play / card menu, via `actions.rs:110-131` |
| Settle requests: `RemoveFromPlaylist`, `DeletePlaylist`, unlike `LikeMany` | `undo.rs:24-33, 58-65` |

**Responses handled with shell effects** (`responses.rs`)

| Response | Effect | Source |
|---|---|---|
| `Resp::Home` | `on_home`: also fills the avatar from the "own" shelf and writes `home.json` | `responses.rs:215, 865-892` |
| `Resp::Library` | keeps old halves that failed; drops playlists pending delete; `loading = false` | `responses.rs:332-360` |
| `Resp::Account{name, photo}` | account button | `responses.rs:796-799` |
| `Resp::Suggest` | dropdown contents | `responses.rs:284-292` |
| `Resp::SearchForgotten` | re-request suggestions when all forgets are done | `responses.rs:277-283` |
| `Resp::Link{Preview}` | the dropdown's link row | `responses.rs:519-528` |
| `Resp::Link{Open / Queue}` | navigate / play / enqueue / toast an error | `responses.rs:529-547` |
| `Resp::Search` / `Resp::SearchIn` / `Resp::Explore` / `Resp::Mood` / `Resp::Artist` / `Resp::History` / `Resp::Uploads` | clear `loading` when they match the current page | `responses.rs:223-232, 254-273, 311-331, 361-374` |
| `Resp::LoadFailed{load, failed}`, `Resp::Error`, `Resp::Offline` | the page's failed/offline state when `load == page_load`, else a toast | `responses.rs:817-838, 1175` |
| `Resp::Reachable(true)` | refresh when offline | `responses.rs:825-829` |
| `Resp::SwitchedChannel` | toast plus a full reload as after sign-in | `responses.rs:801-815` |
| `Resp::LoggedIn` | sign-in state | `responses.rs:816` |

---

### 1.13 Desktop-only items and phone mappings

| Desktop item | Source | Phone mapping |
|---|---|---|
| Own title bar: 56 pt top row drag area, double-click / double-tap (0.4 s, 48 pt) to maximize | `titlebar.rs:17, 446-542` | None. Status bar inset (`SafeAreaView`) instead |
| Window-button notch (3 × 30×24 buttons, gap 2, notch 32 tall, flare 8, fill `black @ 0.42` / `white @ 0.55`) and classic 46×56 buttons; Windows 11 snap layouts | `titlebar.rs:18-47, 217-374, 585-759, 1101-1468` | None |
| Resize edges (5 pt, corners 14) | `titlebar.rs:761-818` | None |
| macOS traffic-light placement, sidebar toggle in the title row | `titlebar.rs:113-135, 409-444, 887-1099` | None |
| Linux title bar choice (`titlebar` file) | `titlebar.rs:49-104` | None |
| Sidebar rail / collapse / resize | §1.2 | Bottom tab bar |
| Forward button / Alt+→ / mouse X2 | `shell.rs:1199`, `actions.rs:646` | Drop the UI; keep the stack internally |
| Refresh button / F5 | `shell.rs:1202` | Pull-to-refresh, tab re-tap |
| Hover states, tooltips, pointer cursors | throughout | Pressed states; long-press tooltips via accessibility labels |
| Right-click menus | sidebar rows, suggestions, player song block, seek line | Long-press menus (bottom sheet). Seek-line A-B menu → NP overflow menu |
| Double-click sidebar playlist to play | `shell.rs:870-886` | Cover tap = play (already exists), row tap = open |
| Mouse wheel on the seek bar or a cover (seek/volume), smooth wheel, middle-click autoscroll | `mod.rs:2512-2545` | None (native scroll physics) |
| Up next side drawer + resize | §1.5 | NP Up next tab, full-height sheet |
| Mini player (window shrink: strip / pill / PiP video) | `mini.rs`, `mod.rs:2188-2263` | Video → Android PiP. Audio → the bottom mini player already serves it. `Action::Mini` → enter PiP when a video shows, else no-op |
| Full screen F / F11 | `actions.rs:771-837` | NP is already full screen; F → immersive mode (hide system bars), mainly for video |
| Tray, close-to-tray, tray click plays, start minimized / autostart | `integrations.rs:446-560`, `mod.rs:963-1010` | Foreground-service media notification; no autostart |
| Window title = song | `integrations.rs:101-114, 593` | None (MediaSession metadata) |
| Song notifications while in background | `integrations.rs:116` | The media notification covers it |
| System-wide hotkeys | `hotkeys.rs` | MediaSession / headset buttons |
| Command palette Ctrl+K | `palette.rs` | Merge into the search screen (optional) |
| Window geometry save / fit-to-monitor / maximize-on-monitor | `mod.rs:2613-2630, 2886-2990` | None |
| Zoom factor (`egui` key) | `mod.rs:2513, 2556` | System font scale |
| Files dropped on the window → upload | `mod.rs:2002-2007` | Share intent / document picker |
| Update card / restart to update | `shell.rs:904-924` | None (store updates) |
| Frame pacing | `pace.rs`, `mod.rs:2742-2764` | None |
| Backdrop material (Mica), window clear colour | `mod.rs:1944-1951` | None; draw the background shader full-bleed under status/nav bars |
| Classic title bar setting, `mini_x11`, `wgpu_renderer`, `disable_rtss` | `mod.rs:793-794, 977-983` | Hide these settings |

**Phone shell, top to bottom** (proposed):
1. Status-bar inset over the Skia background shader.
2. Top app bar: page title or logo, search icon, account avatar.
3. Page area with pull-to-refresh and the arrive cascade.
4. Snackbar.
5. Mini player (progress line on its top, about 64 dp).
6. Bottom tab bar: Home / Explore / Library / Listen together, using the same icons.
7. Now playing as a full-screen sheet that slides up behind the mini player. Same 0.273 s ease-out, the same "mini player turns dark past 50 %" rule, swipe down to close.
8. Settings as a pushed full-screen stack (desktop: a sheet over the page, not in history). Android back closes it first, as in `nav_back`.

---

### 1.14 UI-layer state that is really app logic (move to Rust or a shared core)

| Logic | Source |
|---|---|
| The navigation model: `go`, `nav_back` chain, `nav_forward`, `refresh`, `page_loaded` request table, cached-page checks, load-id bookkeeping (`loads` / `page_load` / `home_load`), and `show_search_all` / `search_all_shown` | `mod.rs:1559-1805` |
| `START_PAGES`, `start_choice`, `start_page` fallback rules | `mod.rs:151-186` |
| Action enum and `apply` dispatcher, including jam guest rewriting | `mod.rs:237-336`, `actions.rs:73-486` |
| `open_link`, `play_from_link`, `play_linked`, `link_start` | `actions.rs:525-620` |
| Search suggestions: debounce (0.22 s), `suggest_round` staleness, forget flow (`forgets_pending`, `Req::ForgetSearch`, re-ask on `SearchForgotten`), link preview, Enter resolution | `shell.rs:1279-1381, 1526-1568`; `responses.rs:170-184, 277-292, 519-528` |
| Toast plus Undo: one-at-a-time, deferral behind pending unlikes, hold durations (4.1 / 7 / ≥ 1.5 s), `settle` / `settle_now` commit-on-dismiss, `without_urls`. Keep the timer in the UI, the commit in Rust | `mod.rs:1907-1922, 2102-2123, 3050-3068`; `undo.rs` |
| Offline back-off (5 → 60 s doubling) and reachability auto-refresh | `pages.rs:132-144`, `mod.rs:3032-3033`, `responses.rs:825-829` |
| Sidebar playlist source (library or `sidebar_cache`, pinned-first), 20 s library give-up, drop-to-playlist / Like rules (`PL*` or `LM` only), double-click play/toggle state machine | `shell.rs:780-895`, `collections::pinned_first` |
| Account cache and home cache persistence | `mod.rs:1511-1527, 2570-2575, 2773-2829` |
| Time formatting `fmt_time` / `fmt_left` / `fmt_end` / `fmt_running` (with tests) | `mod.rs:3000-3028` |
| Shortcut semantics: `toggle_lyrics`, `toggle_queue` / `queue_shown`, `toggle_fullscreen`, `nudge_volume ±0.05`, `seek_by_key ±5 s`, the Esc chain | `actions.rs:622-837`, `seek_wheel.rs:262-283` |
| Palette entry list, fuzzy scorer, ranking with recents | `palette.rs:158-290` |
| `ListFind` (filter, fold, sorts, hold, card sort, shift-range) and `Selection` | `find.rs`, `mod.rs:392-435` |
| Player-bar like/dislike decisions (`heard_liked`, `heard_like_action`, `own_row` for "remove from playlist") | `shell.rs:2344-2371` |
| Repeat cycle (Off → All → One) | `shell.rs:2446-2448` |
| Bar-swipe classifier: pure, tested, and portable to TS 1:1 | `bar_swipe.rs:19-61` |

**Persisted keys owned by the shell** (summary; §9 (B8) has the full list):

| Key | Source |
|---|---|
| `sidebar_collapsed` | `mod.rs:1290, 2638` |
| `start_page` | `mod.rs:1085, 2636-2637` |
| `queue_width` | `mod.rs:1391, 2662` |
| `centered_search_bar` | `mod.rs:1348, 2677` |
| `seek_knob_always` | `mod.rs:1347, 2676` |
| `time_left` | `mod.rs:1349, 2678` |
| `classic_titlebar` | `mod.rs:1342, 2671` |
| `np_art` | `mod.rs:1388, 2703` |
| `pinned_playlists` | `mod.rs:1206, 2596` |
| `account_cache` (name, avatar, playlists) | `mod.rs:1513-1519, 2570-2575` |
| `list_sorts` | `mod.rs:1440, 2595` |
| `window` (geometry) | `mod.rs:2613-2630` |
| `egui` (zoom) | `mod.rs:2556` |
| Data-dir files: `sidebar_width` (`shell.rs:449`), `titlebar` (`titlebar.rs:71-86`), `home.json` (`mod.rs:2821`) | |

---

## 2. Content screens

> Paths: all citations are relative to src/. "pages.rs" = src/ui/pages.rs, "widgets.rs" = src/ui/widgets.rs, etc.
> Units: egui points (= dp on the phone). Colors: `glass(a)` = white at alpha a in dark mode / black in light mode (theme.rs:385); `glass_panel(a)` same but follows the theme's glass scale fully (theme.rs:391); `shade(a)` = black at alpha a (theme.rs:751).

### 2.0 Conventions shared by every content screen

**Timing model (read first; every duration below is a "written" duration).**
- `theme::anim_bool(id, on, secs)` runs linearly over `secs * speed() * fade()` then is eased by `ease_out` cubic `1-(1-t)^3` (or `ease_back` when the theme sets `controls.spring`) (theme.rs:886-888, 917-919, 815-818). `speed() = 0.65 / anim_speed` (theme.rs:827, 853-855); `anim_speed` is Settings › Appearance › Animation speed (1..4, step 0.25; 1000 = Off) (theme.rs:833-849). So a written 0.15 s hover runs ~0.0975 s at default speed.
- `theme::anim(id, target, secs)` = egui `animate_value_with_time` (linear) over `secs*speed()*fade()` (theme.rs:882-884).
- `theme::secs(x)` = `x / anim_speed` (no 0.65 factor) — used for hand-timed transitions (theme.rs:868-870).
- Animation Off (`anim_off()`): everything is drawn finished on its first frame (theme.rs:847-849).

**Page container** (pages.rs:21-83)
- Every page is in one vertical scroll area keyed by `(page, search_all_shown)`, so each album/search/Show-all keeps its own scroll offset (pages.rs:39-41).
- Content max width = available width − 20 (pages.rs:49). Top space `18*(1-t) + insets[0]`, bottom space `40 + insets[1]` (insets = room under a floating top bar / player bar) (pages.rs:50, 63; mod.rs:2420-2432).
- **Page-in transition**: `t = ease_out((now - page_changed) / secs(0.32))`; content slides down by `page_rise_px*(1-t)` (default 0, preset.rs:1949) plus the 18*(1-t) top space, opacity `0.15 + 0.85*t` (pages.rs:22-32). Repaints until done.
- Home can hide the scroll bar if the theme sets `scrollbar_home_hidden` (pages.rs:35-38).
- `page_scrolled` = current offset (pages.rs:65), read elsewhere (title bar).
- The selection bar (§Selection mode) is drawn over the page after it (pages.rs:66).

**Arrival cascade** (arrive.rs) — used by shelves, cards, rows, chips:
- `arrive::page()` resets all groups when the page is navigated to (arrive.rs:43-50). A group's clock starts the first frame its top 24 px is on screen (arrive.rs:54-71); off-screen-laid-out items aren't animated.
- Item `seq` progress: `p = clamp((now - since - min(seq,14)*0.07*k) / (0.86*k))`, `k = min(motion()*anim_speed, 1.5)/anim_speed` → at default speed: 0.56 s per item, 45 ms stagger, items ≥14 arrive with the 14th (arrive.rs:13-21, 25-28, 74-78).
- Each item translates down by `rise*(1 - easeOutQuint(p))` (quint = `1-(1-t)^5`) and its opacity is `smoothstep(0, 0.85, p)` (arrive.rs:86-88, 93-121). Layout is not moved (hit-testing stays at the final place).
- Rise values used: shelf header 10, card 16, song row 10, chip 6, mood button 10, library grid card 16 (pages.rs:237, 242, 269, 340, 592, 752, 1701).

**Request lifecycle for a page** (mod.rs:1647-1745)
- Every visit re-requests (stale-while-revalidate: the cached copy shows meanwhile). `loading` (spinner/skeleton) only when there is nothing cached (mod.rs:1704-1720).
- Page → request: Home `Req::Home(None)` (unless one already loading); Explore `Req::Explore(preferred_artist_ids)`; Mood `Req::Mood(params)` if not cached; Search `Req::Search(q)` (or `SearchSignedOut` for the Spotify import) if not cached; Album/Playlist `lists.visit` → `Req::Album{id,load}` / `Req::Playlist{id,load,stream}`; Artist `Req::Artist(id)`; Library History `Req::History`; Uploads `Req::Uploads`; Liked songs / Songs tabs `lists.visit(LM / LIBRARY_SONGS)`; Downloads: no request, reads files (`read_downloads`); other Library tabs `Req::Library` (mod.rs:1667-1703). Search tab Library/Uploads → `Req::SearchIn{query,scope}` (mod.rs:1736-1744).
- Requests go through `backend.request_load(req, page_load)`; failure answers `Resp::LoadFailed{load, failed: Error|Offline}` which only fails the page whose load matches (mod.rs:1723-1733; responses.rs:818-822).
- Clicking the page you are on = refresh in place: reloads list/search even if fresh, keeps `page_changed` (no transition) (mod.rs:1576-1580, 1613-1632).
- Back/forward stacks: `go()` pushes; `nav_back` closes Show all first (mod.rs:1559-1608).

**Shared states**
- **Loading skeleton** `placeholder(rows, card)` → `widgets::skeleton` (pages.rs:132-158; widgets.rs:2373-2397). Per row: 26 space; title bar 220×26 r6; 14 space; horizontal row of 8 blocks each `card × (card+50)`: square `card×card` r8, line `0.8card×12` at y=card+12 r4, line `0.5card×10` at y=card+32 r4. Fill `glass_panel(0.06)`; a band `glass_panel(0.04)` 240 wide (±120 around x) sweeps: `phase = (time*0.8 % 1.6) - 0.3`, `x = left + (w+400)*phase - 200` → one sweep per 2.0 s, clipped to each block (widgets.rs:2271-2278). Repaint at 15 fps (66 ms) only while visible (widgets.rs:2393-2396). Sizes used per screen: Home 3 rows×180, Explore 2×180, Mood 3×180, Search 2×180, Album/Playlist 1×232, Artist 2×180, History/Uploads/Liked/Songs 1×48, Library grids 2×180 (pages.rs:601, 671, 783, 822, 1196, 1464, 1710, 1734, 1803, 1834).
- **Row skeleton** `skeleton_rows(n)` for "more is coming" at a list's end: row height = row_look.height (56); block 40×40 at (left+10, cy-20) r=thumb_radius; line at (left+64, cy-13) `min(0.3w,260)×11` r4; line at (left+64, cy+4) `min(0.18w,160)×9` r4; same shimmer (widgets.rs:2353-2370).
- **Load failed (online)**: 40 space; `nav-load-failed` "Couldn't load this page" dim, wrapping; 12 space; pill `ui-try-again` → `app.refresh()` (pages.rs:149-154).
- **Offline** (`app.offline && app.load_failed`): `offline()` block vertically centred in the visible page area using last frame's measured height (default 200), min top space 24 (pages.rs:160-196): WIFI_OFF lucide icon 56×56 dim; 18; heading bold 20 `nav-offline` "You're offline" (or `nav-offline-proxy` "Can't connect" when a proxy is set); 8; body dim wrapping `offline_text(false)` (`backend-offline` / `backend-offline-proxy`) (mod.rs:3038-3046); 20; centred row: pill `ui-try-again` → refresh, 8 + item spacing, pill `settings-downloads` with DOWNLOAD icon → `go(Library(Downloads))`.
- **Auto-retry while offline**: first check `ONLINE_WAIT_FIRST`=5 s after failing, doubling to `ONLINE_WAIT_MOST`=60 s, each sends `Req::Reachable` (quiet) (pages.rs:134-144; mod.rs:3032-3033). `Resp::Reachable(true)` → refresh, keeping the backoff (responses.rs:825-829). Navigating resets the wait to 5 s (mod.rs:1653-1654).
- **Explicit filter**: with Settings "hide explicit", `Rows::shows(t)` drops explicit tracks and Song-target cards everywhere (pages.rs:105-108, 624, 792, 841-843).
- **Global spacing**: `item_spacing = (8, 6)`, button padding (14, 7) (theme.rs:1713-1714). Row stride = row height + 6.

**Theme-dependent values**: every `row_look`/`card_look`/`chip_look`/`menu_look` number is the preset struct default. The shipped default theme `ytm-rs` keeps those, but overrides `card_radius 8`, `thumb_radius 5`, `panel_radius 14`, `search_radius 21` and `text_dim #b2acba` (assets/themes/presets/ytm-rs.json) (preset.rs:1664, 1706, 1778, 1812, 1914-1977); themes override them. The phone port should read these from the same preset structs.

---

### 2.1 Common components: song row, card, shelf, chips, pills, menus

#### 2.1.1 Song row `track_row` (widgets.rs:1640-1890)
Options struct `RowOpts` (widgets.rs:1577-1601): `number`, `show_album`, `plays_col`, `current`, `playing`, `accent`, `time`, `liked`, `added` (queue "Added by…"), `pick` (Spotify transfer picking), `selected: Option<bool>` (select mode), `remove: Option<PlaylistRemove>`, `queue_remove`, `album_artists`. Built per page by `Rows::opts` (pages.rs:85-128).

Geometry (default `RowLook` preset.rs:1778: height 56, thumb 40, radius 8, hover 0.07, current 0.07, pad 10, image_dim 0.5, image_zoom 0, byline_alpha 1):
- Row rect = full width × 56; clickable hit rect = row minus the right 42 px (the ⋮ area) (widgets.rs:1650, 1665). In `pick` mode without number, the left 54 px (cover) is excluded and plays instead (widgets.rs:1664, 1730-1735).
- Hover `h` anim 0.15 (widgets.rs:1667); hover fill `glass(0.07*h)`; current row fill `glass(0.07 + 0.05h)` (or theme current_color), rounded r8 (widgets.rs:1677-1689). Optional theme: hover scale/lift, outline, current bar, separators (widgets.rs:1670-1692).
- Select mode: hover visuals suppressed; picked row tint `accent @ 0.14` (widgets.rs:1694-1697). Pick mode: accent outline 1.5 on hover (anim 0.12) (widgets.rs:1698-1703).
- x starts at `left + pad(10)`. Select mode: round 20-px checkbox centred at x+10, then x += 30 (widgets.rs:1706-1709). Checkbox anim: linear 0.3 on, fill eases in over first 60%, tick draws over last 70%, pops 14% (sin), press shrinks 10%; off = 1.5 px ring `text_dim→text` on hover; on = accent fill with white/dark tick (widgets.rs:1966-2001).
- **Number column** (albums, offline playlists): 24×24 slot at x+12; current → equalizer (3 bars, accent) in slot shrunk 4; hovered (h>0.5) → play triangle r6; else number regular 14 dim; x += 36 (widgets.rs:1710-1719).
- **Cover** (otherwise): 40×40 at (x, cy-20), radius `thumb_radius` (struct default 2.0, preset.rs:1919; **5 in `ytm-rs`**). If the network cover fails and the song is downloaded, paints the embedded file cover `FILE_COVER+id` (widgets.rs:1721-1726). Current: `shade(0.45)` + white equalizer in cover shrunk 10. Hover: `shade(0.5*h)` + white play triangle r7 alpha h. Disliked dim: `panel(1-0.58)` over the cover. x += 40 + 14 (widgets.rs:1727-1744).
- Right edge `right = rect.right - 41 - pad`; duration column 52; rating column 28 when list icons are on (widgets.rs:1661-1662, 1745-1748).
- Columns when text area `avail > 520`: (album+plays) title 45%, album at 50%, plays at 82%; (album only) title 55%, album at 60%; (plays only) title 78%, plays at 82%; else title full width (widgets.rs:1749-1755). Phone widths are always the narrow case.
- **Title**: semibold 14.5 at `cy-18` (two lines) or `cy-9` (one line); color: text; current = accent (deepened to 4.5:1 on light pages); disliked dim = text_dim*0.58. Explicit "E" badge: rounded square 0.8×font size, E cut out, after title with 0.4×side gap (widgets.rs:1759-1765, 1778, 1786; 280-354). Elided text shows a tooltip with the full text (widgets.rs:270-276).
- **Byline** regular 13 dim at `cy+2`: artists joined ", " (artist names with ids are links: underline on hover, click → `Action::Open(Target::Artist(id))`) (widgets.rs:364-412); plus " • N plays" when there's no plays column (`status-plays`); prefixed "Added by X • " in queue; empty when `album_artists` (album page songs by the album's own artists) (widgets.rs:1766-1791; pages.rs:297-306).
- **Downloaded mark**: accent disc r6.5 with arrow, at the start of the byline (or title when no byline), shifts text by 18 (widgets.rs:1780-1785, 974-987).
- Plays column regular 13.5 dim at `plays_x`; album column regular 13.5 dim, click → `Open(Album(id))`, underline on hover, tooltip if elided (widgets.rs:1792-1813).
- **Rating heart** (Settings › Content & ratings "list icons"): 26-px slot centred at `text_right + 14`. Shown when Like (filled heart), Dislike (thumbs-down), or the row is hovered (empty heart that fills grey under the pointer). Click: Indifferent → `Action::Like(rated_track, true)`; Like → hold-to-unlike gesture → `Action::RemoveLike`; Dislike → `Action::RemoveDislike(id)` (widgets.rs:1814-1854; see §Ratings).
- Duration `m:ss` regular 13 dim, right-aligned at `right` (tabular digits if theme) (widgets.rs:1869-1873, 1893-1898; mod.rs:3000-3002). In queue rows with `queue_remove`, on hover an × (28 circle, glass 0.16 hover) replaces it → `QueueRemove(i)` (widgets.rs:1857-1868).
- **⋮ button** 30×30 at `(right-20, cy)`; hover fill `glass(0.16)` r=corner(7), ELLIPSIS_VERTICAL 18 dim→text (widgets.rs:1076-1092, 1875-1886). Hidden at rest if theme `hover_menu`. Opens **song menu**; right-click anywhere on the row opens the same menu (context_popup) (widgets.rs:1888). Popup closes on click outside.
- **Interactions**: click (on hit rect) → returned to the page which decides (play list / pick / select). Ctrl/Shift-click handled by `list()` (§Selection). Drag → `row_drag::grip` (§Row drag). Hover → fill + cover play glyph + heart reveal.
- Rows on long lists are virtualised: `visible_rows(n)` builds only rows intersecting the clip rect, spacers of `n*(56+6)` (widgets.rs:1605-1637).

**Song menu** (`song_menu`, width `menu_look.min_px` = 260) (widgets.rs:1252-1427), in order:
1. HEART `ui-like-song` "Like song" / `ui-unlike` "Remove like" (hold gesture when liked) → `Like(t, !liked)`
2. THUMBS_DOWN `ui-dislike-song` → `Dislike(t)`
3. LIST_PLUS `ui-add-playlist` → `AddToPlaylist(vec![t])`
4. (own playlist row / queued row from own playlist) LIST_MINUS `ui-remove-playlist` → `RemoveFromPlaylist(vec![i])` or `RemoveQueuedFromPlaylist(row)`
5. (signed in, song carried YTM's library toggle: `ytm::in_library`) LIBRARY `ui-save-library`/`ui-remove-library` → `SaveToLibrary(Song, !saved)`
6. (no glyph → "↗" arrow) `ui-copy-link` → `Share(Song)`
7. Downloaded: FOLDER_OPEN `widget-show-in-folder` (opens file manager) and, if the file is the song's own, TRASH_2 `widget-delete-download` → `DeleteDownload(t)`; not downloaded: DOWNLOAD `settings-download` → `Download(t)`
8. divider
9. SKIP_FORWARD `player-play-next` → `PlayNext(t)` (queue rows: `QueueNext(i)`)
10. LIST_MUSIC `ui-add-queue` → `Enqueue(t)` (queue rows: LIST_MINUS `ui-remove-queue` → `QueueRemove(i)`)
11. RADIO `player-start-radio` → `Radio(t)`
12. divider if album or artist known
13. DISC_3 `player-go-to-album` → `Open(Album(id))` (track's album id or the card's album)
14. USER `player-go-to-artist` → `Open(Artist(first_artist_id))`
15. (video id songs) MUSIC `ui-song-info` → `SongInfo(t)`
16. (uploads) divider + TRASH_2 `dialog-delete-upload` → `DeleteUpload(t)`

Menu row: height `max(row_px 36, 26)`, hover fill `glass(0.12)` r=menu_row_radius, icon 16 at left+19, label regular 14 at left+40; glyph-less action rows show "↗" semibold 17; choice rows show a CHECK when on; clicking closes the menu (widgets.rs:1193-1239). `menu_body` sets width and 2-px row gap (widgets.rs:1180-1183); divider: 5 + 1px line inset 8 `glass_panel(0.08)` + 5 (widgets.rs:1186-1191). Optional theme pop/slide (widgets.rs:1095-1134).

**Phone**: right-click → long-press on the row; ⋮ stays visible (treat `hover_menu` as false); hover-only heart is unavailable — show the heart only when rated (Like/Dislike), or expose Like in the menu (it already is). Drag grip → long-press-and-drag (see §Row drag).

#### 2.1.2 Card `card` (widgets.rs:869-965)
- Size `width × (width+58)`; pages use `CARD = 180` (pages.rs:19) → 180×238. Art square `width×width` at top; radius `card_radius` (struct default 3, preset.rs:1916; **8 in `ytm-rs`**; clamp 0..40), round (artists) = width/2 (widgets.rs:870-884).
- Hover `h` anim 0.22 using `pointer_on` (stays hovered over the play button) (widgets.rs:876-878). Art: hover zoom of the picture inside the frame `1 + 0.06*h*hover_k` (hover_k default 1), dim `shade(0.28*h)` (not for round), optional theme lift/scale/shadow/outline (widgets.rs:880-903; preset.rs:1706).
- Download veil over albums/playlists being downloaded (widgets.rs:898-900, 992-1020): whole cover darkens to `shade(0.62)` (anim 0.35), then the dark part recedes from the bottom with progress (anim 0.5); fades when done.
- **Play button**: appears with hover (`h>0.01`), always shown (as pause/play) on the active item (`active_state`: current song or queue source) (widgets.rs:904-934, 1495-1502). Default: 44-px disc, centre at `art.right_bottom + (-30, -30 + 8*(1-h))` (rises 8 px into place), black alpha `0.62*h`, white glyph r10 (play triangle centroid-centred / two pause bars) (widgets.rs:910-932, 1505-1525). Own hover anim 0.12. Click: active → `TogglePlay`; Song → `Open(Song)` (radio); else `PlayCollection(target, false)` (widgets.rs:956-961).
- Title: up to 2 lines, semibold 14.5 (`card_look.title_px/weight`), at `art.bottom+10`, tooltip when elided (widgets.rs:935-939).
- Subtitle line at `y = art.bottom + 14 + title_h`: optional 18-px download mark (playlist kept downloaded), then linked text regular 13 dim, width `width - 36 - mark` (widgets.rs:940-946).
- ⋮ `more_button` 30×30 centred at `(right-16, sub_y+8)`, label `ui-options` (widgets.rs:947-951).
- Menus: ⋮ click and right-click anywhere on the card both open `card_menu_contents`; Song cards close on click-outside, others on any click (widgets.rs:950-954).
- Click on card (not ⋮) → `Action::Open(target)` (songs start radio, others open their page) (widgets.rs:962-964; actions.rs:132-162).

**Card menu** for Album/Playlist/Artist (widgets.rs:1023-1074), width 260:
1. PLAY `ui-play` → `PlayCollection(t, false)`
2. SHUFFLE `ui-shuffle-play` → `PlayCollection(t, true)`
3. (album/playlist) SKIP_FORWARD `player-play-next` → `QueueCollection(t, true)`; LIST_MUSIC `ui-add-queue` → `QueueCollection(t, false)`
4. "↗" `settings-open` → `Open(t)`
5. (album, signed in, not an upload) LIBRARY save/remove → `SaveToLibrary(t, !saved)` (saved state from `saved::album`, saved.rs:18-21)
6. (album/playlist) DOWNLOAD `settings-download` → `DownloadMany(Some(t), title, None)`
7. (has own download folder) FOLDER_OPEN `widget-show-in-folder`
8. (Library›Playlists / sidebar only: `pin` given) PIN / PIN_OFF `widget-pin-playlist`/`widget-unpin-playlist` → `Pin(id, !pinned)`
9. (shareable) divider + "↗" `ui-copy-link` → `Share(t)`
Song cards use the song menu (with the card's album for Go to album) (widgets.rs:1025).

**Phone**: long-press = right-click menu; the hover-raised play button should be visible at rest (h=1) or on the active item only — decide per design; keep 180 card width logic but see §Shelf phone note.

#### 2.1.3 Shelf header and horizontal shelf (widgets.rs:2029-2204)
- `shelf_header`: 26 space; row: optional strap thumb 40×40 circle (glass 0.1 placeholder) + 4; column of strapline (UPPERCASE semibold 12 dim × `strap_alpha`) and title (`heading_weight` bold, `heading_px` 24, letter spacing `heading_tracking_em*px`); right-aligned arrows: CHEVRON_RIGHT then CHEVRON_LEFT `icon_button` size 18 (34-px hit circle, hover halo `glass(0.10h)`), names `ui-scroll-left/right` "Scroll {title} left/right"; an arrow with nowhere to go is disabled (dimmed); if neither, both invisible but keep their room; then 12 space (widgets.rs:2029-2061, 513-544).
- `h_scroll(id, nudge, count, item_w, gap)`: viewport shows only whole items: `visible = floor((full+gap)/(item_w+gap))`, `viewport = visible*step - gap` (widgets.rs:2114-2120). Page starts are aligned multiples of `visible`, final page full (widgets.rs:2064-2086). Arrow click glides to the next/previous page start in `0.35*speed()` s (≈0.23 s linear) (widgets.rs:2131-2141, 2178-2186). Reports `reached_end` when the right arrow lands on the last page (used to load more).
- Drag on the shelf: axis lock after 6 px (finger: vertical moves scroll the page, horizontal the shelf; mouse: horizontal only), grabbing cursor, release coasts with `velocity*0.3` clamped ±2000 (widgets.rs:2142-2177, 2207-2268). Shift-wheel/touchpad horizontal scroll cancels the glide (widgets.rs:2154-2159). No scrollbar (widgets.rs:2149).
- Arrow availability is computed after layout and stored for next frame's header (widgets.rs:2195-2202, 2094-2097); `shelf_arrows(id, more)` enables the right arrow at the end if `more` can load.

**Card shelves** (`cards_shelf` pages.rs:651-664, `release_card_row` pages.rs:232-245): header (arrive seq 0) + `h_scroll` of cards 180 with gap 18, each arrive seq 1+i rise 16.

**Song grid** (Quick picks / Top songs) `song_grid` (pages.rs:247-281): header with strapline; columns of `rows` song rows (Quick picks typically 4); column width chosen so whole columns fill the width: `cols = round((avail+16)/(360+16))`, `col_w = (avail+16)/cols - 16`, gap 16; each column allocated `col_w × rows*60`. Rows `show_album=false`, no number. Click a row → `Action::Open(Target::Song)` (start radio). Hidden explicit rows filtered before chunking.

**Phone notes (shelves)**: at 360–412 dp the "whole cards only" rule with 180+18 gives 1 visible card (e.g. (340+18)/198 = 1.8). Recommend a phone card width so ≥2 cards show (e.g. `CARD = floor((w + 18)/2.2 - 18)` ≈ 140–160) while keeping the same paging/whole-card logic; song-grid column formula already adapts (1 column at <~550 dp). Swipe replaces arrows; keep the arrows' semantics for "load more at end" by triggering when the scroll reaches the last page.

#### 2.1.4 Pills, chips, more-pill
- `pill(label, glyph, primary)`: 38 tall, radius 19, label semibold 14, width = text + 36 (+24 with glyph), glyph 17 at left+26 (x=left+18, centred +8) (widgets.rs:563-625). Primary (default theme): fill gray240 → white on hover, text gray12 (light mode: text color → black, white text); `controls.accent_primary` themes: accent fill. Non-primary: `glass(button_fill 0.10 + button_hover 0.08*h)`, text color. Hover anim 0.15; pressed shrinks by `(1-press_scale 0.9)*10 = 1` px each side (preset.rs:1590). Focus ring.
- `more_pill`: 38 circle `glass(0.10+0.08h)` (h includes menu open), ELLIPSIS_VERTICAL 18 (widgets.rs:628-636).
- `chip(label, selected)`: height `chip_look.height` 34; width text+28; font semibold 13.5; radius `chrome.radius*0.55` clamp 4..17; default style Pill: off `glass(0.09 + 0.06h)`, on = text color fill with `on_text` label; hover anim 0.15, selected anim 0.2 (widgets.rs:639-696; preset.rs:1664).

---

### 2.2 Home (pages.rs:583-664)
State: `App.home: Option<HomeState{chips, shelves, continuation, loading_more: Option<f64>, picks_loading, picks_expanded}>` (mod.rs:437-445); `home_loading`, `home_mood`.

Sections in order:
1. **Mood chips** (if any): 6 space; wrapped row, spacing 10×10; each `chip(browse_label(title), selected)` arriving seq i rise 6. Click → `Action::HomeChip(None if selected else params)` (pages.rs:584-598). `HomeChip` clears shelves, unselects chips, sets `home_loading`, `home_mood = params.is_some()`, sends `Req::Home(params)` (actions.rs:468-478). Titles translated via `browse_label` (pages.rs:686-738).
2. **Skeleton** (3 rows × 180) when no home yet, or loading with no shelves (a refresh keeps showing the current feed) (pages.rs:599-603).
3. Empty: 40 space, `nav-empty` "Nothing here yet" dim (pages.rs:606-609).
4. **Shelves** in server order (pages.rs:614-638). Titles "Listen again"/"Quick picks"/"Your mixes" → `nav-listen-again`/`nav-quick-picks`/`nav-your-mixes`, else `browse_label`. Shelf id includes the selected chip so each chip's feed scrolls separately (pages.rs:612-615).
   - `ShelfKind::Cards` → `cards_shelf` (strapline + strap thumb, except the account's own "Listen again" shelf `s.own` which hides them) (pages.rs:623-630). Liked state passed for Song cards.
   - `ShelfKind::Songs{tracks, rows}` → `song_grid`. On the **Quick picks** shelf (`model::quick_picks`: title "Quick picks" in English, else first song-rows shelf, model.rs:209-217) the right arrow stays enabled at the end; reaching the end sends `Req::MoreQuickPicks(last track id)` once (`picks_loading`) (pages.rs:631-645). `Resp::QuickPicksMore{seed,tracks}` appends up to 24 new de-duplicated tracks if the seed is still in the shelf, sets `picks_expanded` (no more loads) (responses.rs:621-633).
5. **Infinite scroll**: when `content_h - (offset + viewport_h) < 700` and a `continuation` exists and none is loading → `Req::HomeMore(token)` (quiet); a request older than 20 s is forgotten and may retry (pages.rs:67-82). While loading: 1 skeleton row (pages.rs:646-648). `Resp::HomeMore` appends shelves, sets continuation, clears loading (responses.rs:216-222).

Responses: `Resp::Home(HomePage{chips, shelves, continuation})` → `on_home`: keeps old chips if none sent, resets state, caches feed to disk (`HomeCache`) when unfiltered (responses.rs:865-892). Account avatar fallback from the own shelf's strap thumb (responses.rs:866-869).

Interactions: card click/play/menus (§2.1.2); song rows click → radio; artist links in subtitles.

---

### 2.3 Explore (pages.rs:666-684)
1. `page_title(tr nav-explore)`: 14 space, bold 34 text (pages.rs:804-807).
2. Skeleton 2×180 until `app.explore` (pages.rs:670-673).
3. Card row "ex-new": `nav-new-releases-for-you` "New releases for you" when signed in, else `nav-new-releases` "Popular new releases" (pages.rs:676).
4. If any: song grid "ex-top" `nav-top-songs` with rows=4, no load-more (pages.rs:677-679).
5. Card row "ex-charts" `nav-charts` (pages.rs:680).
6. Each Moods & genres group → `mood_grid` (pages.rs:681-683).

**Mood grid** (pages.rs:740-778): header `browse_label(group.title)` (no arrows); gap 14; `cols = max(1, floor((w+14)/(190+14)))`, button width `(w - 14*(cols-1))/cols - 0.5` (min 60); wrapped, spacing 14×14; arrive seq `1 + i/2`. Button 48 tall, radius `chrome.radius*0.4` clamp 4..12, fill `glass(0.08 + 0.06h)` (hover anim 0.15), 6-px colour stripe on the left (the mood's ARGB colour, left corners rounded), label semibold 14.5 at left+20, vertically centred, elided at w-28. Click → `Action::Go(Page::Mood(params))`.
Request: `Req::Explore(preferred_artist_ids)` (artist ids from Home's own shelf and Quick picks; collections.rs:512-536). Response `Resp::Explore(Explore{new_albums, charts, top, moods})` (backend.rs:254-260; responses.rs:223-226).
**Phone**: at 360 dp mood grid gives 1 column; consider min width ~150 for 2 columns (adaptation).

---

### 2.4 Mood (Moods & genres category) (pages.rs:780-802)
- Skeleton 3×180 until `app.mood.params == params` (pages.rs:782-785).
- `page_title(browse_label(m.title))`; then every shelf like Home (cards shelves with strapline/thumb; song grids without load-more). Shelf ids include params.
- Request `Req::Mood(params)` only when not cached; `Resp::Mood(MoodPage{params,title,shelves})` (ytm.rs:95-99; responses.rs:227-232).

---

### 2.5 Search (pages.rs:809-1180)
State: `app.search: Option<SearchResults>` (Everywhere), `app.scoped: Vec<SearchResults>` (Library/Uploads tabs), `app.search_scope: (query, Scope)`, `app.search_all: Option<(query, scope, SearchSection)>` (mod.rs:1758-1795). `SearchResults` fields (backend.rs:269-292): tracks, tracks_more(token), tracks_more_loading, videos, videos_more, videos_more_loading, albums, artists, playlists, community, podcasts, episodes.

Order of the page:
0. Spotify-transfer pick banner (`transfer::pick_banner`, transfer.rs:1155) when choosing a match — `pick` mode changes row clicks to `TransferPick` (pages.rs:812, 992-1002). (See §5.17.)
1. If a Show all is open → §2.5.1 instead (pages.rs:813-816).
2. **Scope tabs** (signed in only) (pages.rs:1096-1120): 6 space; chips spacing 10: "YT Music" (literal), `nav-library`, `nav-uploads`; 6 space. Clicking the current one → refresh; another → `search_scope = (q, scope)` + `page_loaded()` → `Req::SearchIn{query, scope}` if not cached.
3. Skeleton 2×180 until results for (q, scope) (pages.rs:820-824; 1122-1128).
4. **No results** (nothing in any section and no more tokens): `page_title` with `nav-no-results` / `nav-no-library-results` / `nav-no-upload-results` (pages.rs:844-856).
5. 8 space. **Top result + Songs**: side by side (`horizontal_top`, gap 24) when `available_width >= 420 + 24 + 320 = 764`; else Top result, then 26 space and Songs below (pages.rs:909-922, 1130-1134).
   - **Top result** (pages.rs:1136-1180): heading bold 24 `nav-top-result`; 8 space; card width `clamp(avail, 260, 420)` × 236; radius corner(14); fill `glass(0.07 + 0.05h)` (hover anim 0.2). Image 110×110 at (20,20) (round artist r55, else card_radius). Title bold 26 at img.bottom+16; subtitle regular 14 dim (linked) at img.bottom+52, width `w - 20 - 82`. Floating play button: 52-px circle centred at `(right-44, bottom-44 + 6*(1-h))`, white alpha `0.4 + 0.6h`, glyph r10 gray15, play/pause by `active_state`. Content: first artist if its name equals the query (case-insensitive), else a Song card built from the first track: subtitle "`ui-song` • artists" (pages.rs:859-874). Click play → TogglePlay / Open(Song) / PlayCollection; click card → `TransferPick` (pick) or `Open(target)`; right-click → card menu (song menu for songs).
   - **Songs** (pages.rs:875-908): row min height 38: heading bold 24 `nav-songs`; (not pick, tracks) primary pill `ui-play` → `PlayFound(all shown tracks, 0)`; if ≤4 tracks but more token → right-aligned pill `nav-show-all` → Show all Songs. 8 space. First 4 tracks as rows (`show_album=false`, plays column if any has plays), each draggable to sidebar (`row_drag::grip` + `carry`, no reorder), arrive rise 10. Click → `search_play`: pick → `TransferPick`; currently playing → `TogglePlay`; else `Open(Song)` (radio) (pages.rs:992-1002).
6. Card row "Artists" `nav-artists`, "Albums" `nav-albums` (pages.rs:923-924). Shelf ids are `s-{name}-{scope}-{q}` so each search scrolls separately (pages.rs:840).
7. **Videos** (unless Settings hides search videos; when any or more token): 26 space; `search_heading(nav-videos, show_all = videos > 10 || more)`; 10 space; up to `VIDEOS_SHOWN = 10` rows (no arrive), drag-to-sidebar (pages.rs:925-942, 989-990, 1008-1015).
8. **More songs** (tracks beyond 4): 26; heading `nav-more-songs` with Show all if more token; 10; rows with `show_album=true` (pages.rs:943-961).
9. Card rows `nav-playlists`, `nav-community-playlists`, `nav-podcasts` (pages.rs:962-964).
10. **Episodes** (≤6): 26; label bold 24 `nav-episodes`; 10; rows; click plays the episode alone `Play(vec![t], 0)` (pages.rs:965-983).

`search_heading`: horizontal: bold 24 title; right-aligned pill `nav-show-all` (pages.rs:1004-1015).

#### 2.5.1 Search › Show all (pages.rs:1017-1094)
- Opens via `show_search_all(Some(section))` (clears forward history, restarts the page transition) (mod.rs:1772-1782). Closed by back button/nav back (mod.rs:1595-1596).
- 8 space; row min height 38: `icon_button(CHEVRON_LEFT, 20, nav-back)`; title bold 24 (`nav-songs` / `nav-videos`); for Songs (not pick): primary `ui-play` → `PlayFound(all found, 0)`. 10 space.
- All found rows (Songs: `show_album=true`; Videos: false), arrive rise 10, draggable to sidebar; click → `search_play`.
- **Infinite paging**: while a more token exists, append `skeleton_rows(2)`; when that region (extended 600 px above) is visible and not loading → `search_more`: only for Scope::Everywhere, sets `*_more_loading`, sends `Req::SearchMore{query, scope, section, token}` (pages.rs:1062-1094). `Resp::SearchMore{…, tracks, continuation}` is applied only if the section still waits on that same token; appends de-duplicated rows; a continuation equal to the token ends paging (responses.rs:843-862).
- Not shown when the tab changed or Videos are hidden (mod.rs:1759-1769).

Responses: `Resp::Search(r)` replaces `app.search` (responses.rs:254-264); `Resp::SearchIn(r)` stored in `scoped` only while that search is the page (responses.rs:266-273).
**Phone**: always the stacked layout (<764). Show all is a sub-page; Android back closes it (as `nav_back` does).

---

### 2.6 Album and Playlist pages (2.7 merged in) — `collection()` (pages.rs:1182-1415)
Same function for `Page::Album(id)` and `Page::Playlist(id)`; differences noted. Data: `app.lists` (`Lists`, lists.rs:135-148) holding `Opened{c: Collection, load, at, complete}` (lists.rs:60-70). `Collection` (backend.rs:294-318): id, is_album, save_id, mix, title, subtitle, artists, description, thumbs, tracks, set_ids, count, owned, sorts.

**States**
- Not opened yet → skeleton 1×232 (pages.rs:1195-1198). Failure before anything arrived → `load_failed` (collections.rs:328-336) → load-failed / offline UI.
- `more = app.receiving(id)`: pages still streaming → 3 skeleton rows after the list (pages.rs:1207, 1388-1390). While incomplete the find/sort is "held" (list keeps its own order and plays as it arrives) (pages.rs:1206; find.rs:139-152).

**Header**
- Theme-only immersive header: cover image behind a 340-tall band, alpha `header_image_alpha` (×0.35 on light pages), vertical gradient to page colour, feathered top 70 px and sides `min(90, w/4)` (pages.rs:1216-1233). Default theme: off.
- 18 space; `horizontal_top`:
  - **Cover** 232×232 (theme can scale on hover via `header_art_hover`, anim 0.2); soft shadow `[0, 40 blur, 0.5 alpha]` radius 10 (offset blur*0.35); radius `card_radius + 2`; download veil (pages.rs:1238-1243). If editable (signed in, own playlist, not LM/SE): click → `Action::EditPlaylist`; hover (anim 0.15): `shade(0.45h)` + white pencil 36 (pages.rs:1236, 1244-1255).
  - 26 gap; text column (pages.rs:1257-1284): 24 space; max width `min(full, 760)`: kind label UPPERCASE semibold 12 dim (`ui-album` / `ui-podcast` for shows / `transfer-playlist`); title `header_title_weight` bold `header_title_px` 40; 2 space; byline row 20 tall regular 15 dim linked (`c.byline()`: "subtitle • N songs/episodes", backend.rs:349-355); stats line regular 13.5 faint "`status-songs` • `transfer-minutes`" (`N songs • M min`, sum of durations) when total > 0; description (if any): 6 space, max 2 lines regular 13.5 dim; if elided, a "More" link (`player-more`, semibold 13.5, underline on hover) → `Action::Description(title, text)` dialog (pages.rs:1274-1283, 1650-1661).
  - 16 space; **button row** (pages.rs:1285-1378): row 38 tall, wraps, spacing 10×10. If `full >= 820 + tools_w` (`tools_w = 260 find box + 175 sort` (sort only for playlists)) the find tools sit right-aligned on the same line; else on their own line after 10 space.
    1. `play_pill`: primary; label Pause/PAUSE while this album/playlist is the active queue source and playing, else Play/PLAY; click: active → `TogglePlay`; else `play_all` = `PlayFound(sorted)` if sorted, else `Play(tracks, 0)` (pages.rs:198-226). Theme may add an accent shadow under it.
    2. `ui-shuffle` SHUFFLE → `Shuffle(tracks)` (if any).
    3. `ui-radio` RADIO (if a first track) → `Mix(first, mix)` if the list has its own mix else `Radio(first)` (pages.rs:1184-1192).
    4. `ui-select`/`ui-done` LIST_CHECKS (if tracks) toggles select mode (pages.rs:477-483).
    5. (signed in, not LM/SE, saveable: album `save_id` or someone else's playlist) `ui-save-library`/`ui-remove-library` → `SaveToLibrary(Playlist(save_id), !saved)`; saved = present in `library.albums/playlists` (pages.rs:1309-1323).
    6. Download state: cancelled run → `ui-stopping` "Stopping…"; running → pill "Downloading {done} of {total}" with X icon, tooltip `ui-cancel-download`, click → `CancelDownload(id)`; all downloaded → `ui-downloaded` with CHECK, tooltip `ui-all-downloaded`/`ui-all-episodes-downloaded`; else `settings-download` DOWNLOAD → `DownloadMany(Some(target), title, complete ? Some(tracks) : None)` (pages.rs:1324-1337). `all_downloaded` is memoised by a hash of downloads folder + look + track ids (pages.rs:1393-1415).
    7. ⋮ `more_pill` (`ui-more-options`) menu width 190 (pages.rs:1338-1369): (tracks) SKIP_FORWARD `player-play-next` → `QueueCollection(t, true)`; LIST_MUSIC `ui-add-queue` → `QueueCollection(t, false)`; (shareable) LINK `ui-share` → `Share(t)`; (has folder / any downloaded) FOLDER_OPEN `widget-show-in-folder`; (signed-in playlist) CHECK/DOWNLOAD `ui-keep-downloaded` → `KeepDownloaded(id, !kept)`; (own playlist) SETTINGS `ui-edit` → `EditPlaylist`, USERS `ui-collaborate` → `Collaborate`, TRASH_2 `ui-delete` → `DeletePlaylist`.
    8. Find tools (§Find/sort).
- 26 space; **track list** `list()` (pages.rs:1381-1387): Album: `number = track_nr or i+1`, `show_album=false`, `album_artists` = album's artists (rows by them hide the byline). Playlist: no numbers, `show_album=true`. `own` = signed in, owned, not album → rows get "Remove from playlist" (`PlaylistRemove::PageRow(i)`). `movable` = own && complete && not loading && not LM/SE && custom order (no YTM sort on) (pages.rs:1386).

**Track list `list()` behaviour** (pages.rs:308-361)
- Shown rows = `find.rows(page, tracks)` (filter+sort+hide explicit) or all; virtualised; each row in `push_id(track.id)` so an open menu closes if the order changes (pages.rs:328-331).
- Click: select mode or Ctrl/Cmd/Shift → `sel.pick(page, i, shift, shown)`; narrowed or sorted → `PlayFound(shown rows, k)`; else `Play(tracks, i)` (pages.rs:340-351). `Play` sets `queue_source` to the page (album/playlist/LM/artist) and, if the list is still streaming, `QueueFill` so the queue fills as pages arrive (actions.rs:96-105, 507-523). Clicking the playing song toggles pause (actions.rs:85-87).
- Drag: `row_drag::grip` on every row; reorder `feedback` only when movable and not selecting/searching/sorted; else `carry` (drag to sidebar only) (pages.rs:317-360).

**Backend flow** (lists.rs, collections.rs)
- `visit`: reload unless a complete copy younger than `REFRESH_EVERY = 5 min` (lists.rs:16-18, 235-245). One load per list at a time; a change during a load marks it stale → reload after (lists.rs:177-197, 318-327). Loads wait while playlist moves are unanswered (≤60 s) (lists.rs:72-83, 179-186).
- Playlists not kept yet stream: `Req::Playlist{stream:true}` → `Resp::Collection{load, c, more:true}` then `Resp::CollectionMore{id, load, tracks, set_ids, more, failed}` pages (backend.rs:525-527; collections.rs:263-319). Albums: `Req::Album{id, load}`.
- Kept copies: max `KEEP_OPENED = 8`, never dropping the page on screen, what's playing, one loading, or Liked Music (lists.rs:20-22, 329-340).
- Local edits overlay (likes, removals, adds) corrects arriving lists for up to 180 s after confirmation (60 s unanswered; likes 600 s) (lists.rs:456-663). Header count follows edits (lists.rs:601-612).
- Selection is cleared when a load changes the rows (responses.rs:293-306).
- YTM sort for own playlists: `SortPlaylist` → `Req::SortPlaylist`, then up to 4 reloads spaced 2,4,6,8 s until the playlist arrives in that order (`SortWait`, lists.rs:665-735; actions.rs:402-405).
- Reorder: `Action::PlaylistMove{from,gap,id}` → refuses while loading (toast `status-playlist-loading`), `Collection::move_row` locally, `Req::MoveInPlaylist{playlist_id, move_id, set_id, before}`; failure toast `status-playlist-move-failed` and reload (actions.rs:378-397; backend.rs:357-373; responses.rs:733-741).
- Remove rows: `Action::RemoveFromPlaylist(rows)` → only rows with set ids; undo toast (actions.rs:360-371; collections.rs:87-108).

**Album vs Playlist differences**: kind label; numbers vs covers; album artists hide bylines; albums have no sort pill (sort_options returns empty) and are never movable; Save-to-library uses `save_id` for albums; Keep downloaded / Edit / Collaborate / Delete only for playlists (own ones for the last three); editable cover only for own playlists.

**Phone**: 232 cover + 26 + text side by side does not fit at 360 dp → stack cover (centred, e.g. 232 or `min(232, w-32)`) above the text column; button row already wraps; find tools already go on their own line below 820+tools_w. Long-press row = context menu; select via long-press or the Select pill.

---

### 2.8 Artist page (pages.rs:1460-1648)
Data `ArtistPage` (backend.rs:441-464): id, name, banner, subscribers, subscribed, channel_id, mix, asked, description, top, top_playlist, releases (`ArtistReleaseShelf{title, cards, load}`), videos, library, playlists, similar.

- Skeleton 2×180 until `app.artist.id == id` (pages.rs:1463-1466). A late answer for another artist is ignored (responses.rs:311-324).
- **Hero** (pages.rs:1492-1525): full width, height `clamp(w*0.34, 240, 380)`, radius corner(14). Banner (widest thumb) cover-fit by cropping the image's top band: `uv = (0,0)-(1, min(1, imgRatio/(w/h)))`, placeholder `glass_panel(0.07)`; no banner → `accent @ 0.25`. Darkening wash from `center.y - 40` to bottom, alpha `header_gradient` default [0 → 0.85]; extra scrim behind the name so it stays ≥ default darkness (pages.rs:1506-1521). Name bold 58 white, left-bottom anchored at `(left+28, bottom-30-44)`; subscribers regular 14 dim at `(left+28, bottom-30-18)` `status-subscribers` with compact number.
- 18 space; buttons spacing 10 (pages.rs:1527-1543): `play_pill` for `Target::Artist(id)` with header tracks (top songs, or video-card songs when no top songs); `ui-shuffle` → `Shuffle(header_tracks)`; `ui-radio` → `Mix(first, a.mix)`/`Radio(first)`; if `channel_id`: `ui-subscribed`/`ui-subscribe` pill, disabled while a subscribe call runs → `Action::Subscribe(!subscribed)` (optimistic, one at a time; actions.rs:455-467; response `Resp::Subscribed`).
- **Top songs** (if any after explicit filter) (pages.rs:1544-1588): 26 space; heading bold 24 `nav-top-songs` (or `nav-songs` for an uploads artist); right-aligned `nav-show-all` pill if `top_playlist` → `Open(Playlist(top_playlist))`; 12 space; rows: 5 (all for an uploads artist), `show_album=true`, plays column if any; themes with `top_songs_cols=2` at width ≥900 show up to 8 in two columns. Click → `Play(top, i)` (queue_source = Artist). Draggable to sidebar.
- **Release shelves** (pages.rs:1589-1606): each `release_card_row` (title or `nav-albums-singles`), with right arrow enabled at end when more can load; below it: `Ready` → pill `nav-more-releases` "More releases" (click or arrows reaching the end loads), `Loading` → label `ui-loading` "Loading…", `Failed` → pill `ui-try-again` (tooltip `nav-load-failed`), `Exhausted` → nothing. Load → `Req::ArtistReleases{id, asked, shelf, source}`; `Resp::ArtistReleases{…, page}` appends de-duplicated album cards and sets the next state (backend.rs:399-439; responses.rs:325-331).
- **Videos** card shelf `nav-videos` only when there are no top songs (pages.rs:1475-1481, 1607-1609).
- **From your library** card shelf `nav-from-library` + row of `ui-play` → `Play(songs, 0)`, `ui-shuffle` → `Shuffle(songs)` (spacing 10) (pages.rs:1610-1627).
- Card rows `nav-featured-on` "Featured on", `nav-similar-artists` "Fans might also like" (pages.rs:1628-1629).
- **About** (pages.rs:1630-1647): shelf header `settings-about`; description regular 14.5 dim, width ≤820, selectable, max 8 lines; if elided, "More"/"Less" link toggles full text in place (state in egui temp data).
**Phone**: hero height floors at 240; 58-pt name may overflow → allow wrapping/shrinking (adaptation). Subscribe/Play row may wrap.

---

### 2.9 Library (pages.rs:1663-1860)
- `page_title(nav-library)`; 12 space; tab chips wrapped spacing 10 for `LibTab::ALL` = Playlists, Songs(Saved), Liked songs, Albums, Artists, Podcasts (only if podcasts shown), History, Uploads, Downloads (mod.rs:116-135); labels `nav-playlists, nav-songs, nav-liked-songs, nav-albums, nav-artists, nav-podcasts, nav-history, nav-uploads, settings-downloads`. Clicking the current tab refreshes; another swaps in place (no history entry): `app.page = Library(t); page_loaded()` (pages.rs:1668-1682). 12 space.
- **Signed out** (any tab but Downloads): 10 space; note `nav-library-sign-in` dim; 12; primary pill `settings-sign-in-with-google` with CIRCLE_USER → `start_sign_in` (pages.rs:1684-1693; account.rs:69-83).

**2.9.1 Playlists / Albums / Artists / Podcasts (grid tabs)** (pages.rs:1832-1858)
- Skeleton 2×180 until `app.library` (`Req::Library` → `Resp::Library(Library{playlists, albums, podcasts, artists, *_failed})`; a failed half keeps what was shown; playlists being deleted stay hidden; saved albums indexed for menus) (backend.rs:466-477; responses.rs:332-360).
- Row: Playlists tab: pill `ui-new-playlist` → `NewPlaylist(vec![])`; right-aligned sort pill (if cards) with options Recent / A–Z / Z–A (pages.rs:416, 1846-1853). 14 space.
- Grid: wrapped cards 180 wide, spacing 20 (x) × 22 (y), arrive seq k rise 16 (pages.rs:1695-1704). Order: `find.cards` sort (Title / TitleDesc, accent-insensitive, memoised) then pinned playlists first in pin order (collections.rs:553-564; find.rs:154-176). On Playlists cards get the Pin/Unpin menu item.
- Phone: columns = floor((w+20)/200) → 1 at 360 dp; adapt card width to fit 2 columns (adaptation).

**2.9.2 Songs (Saved) and Liked songs** (pages.rs:1799-1831) — kept as playlists `LIBRARY_SONGS` and `LM` (lists.rs:11-14)
- Skeleton 1×48 until opened. Empty & complete → 20 space, `nav-empty`.
- Header row (if tracks): primary `ui-play` → `play_all`; `ui-shuffle`; Select pill; find box right-aligned. 10 space.
- `list()` with `show_album=true`, not movable, not own; 3 skeleton rows while streaming. Sort options: Liked songs "Recently liked"/Oldest first/Title/Artist/Album/Duration; Songs "Recently added"/… (pages.rs:409-424).
- Liked Music also feeds the global `liked` set (hearts) (collections.rs:274-279, 305-310).

**2.9.3 History** (pages.rs:1708-1717): skeleton 1×48 until `Req::History` → `Resp::History(Vec<Track>)`; find box right; 8 space; list (`show_album=true`). Sort default label "Recently played".

**2.9.4 Uploads** (pages.rs:1718-1743): row: primary `nav-upload-music` UPLOAD → system file picker (Audio: mp3, m4a, flac, ogg, wma) (account.rs:10-20, 86-87); `ui-shuffle` (if any); find box. 6 space; hint regular 13 dim `nav-upload-drop`; 12. Skeleton 1×48 until `Resp::Uploads`. Empty: 20 space, `nav-no-uploads`. Upload: `upload_files` filters extensions, toasts `status-uploading`/`status-upload-formats`/`status-sign-in-upload`, sends `Req::Upload(paths)` (account.rs:36-50). Upload rows get "Delete upload" in their menu.
- Phone: file picker → Android document picker (multi-select audio); drag-and-drop text not applicable.

**2.9.5 Downloads** → §2.10.

---

### 2.10 Downloads (Library › Downloads) (pages.rs:1744-1798; offline_playlists.rs)
Works signed out and offline. Data: `app.downloads: Option<Vec<Track>>` read from disk on each visit (`crate::downloads::all()`), new saves merged at the top from the index (responses.rs:907-936); `app.download_runs: Vec<DownloadRun>` (backend.rs:877-906).

1. **Kept playlists** (`offline_playlists::draw`, offline_playlists.rs:187-251) — only if snapshots exist for the current sign-in+channel scope:
   - Label `nav-kept-playlists`; chip `nav-all-downloads` (selected when none picked); 8 space.
   - Wrapped rows: `columns = floor((room+gap)/(240+gap))`, width `min(320, (room+gap)/columns - gap)`; each row 56 tall, radius `min(thumb_radius,8)+2`, fill `glass(0.12)` selected / `glass(0.05+0.05h)`; cover 40 at left+28 centre; title semibold 14 (and author regular 13 dim at +2 below centre, title at -19) (offline_playlists.rs:166-185, 197-211). 12 space.
   - Selecting one clears selection and pending play (offline_playlists.rs:213-217). With one selected the rest of the tab is replaced: primary pill Play (label `ui-loading` while checking; disabled if no playable rows); 12 space; `nav-empty` if none; numbered rows (`i+1`), unavailable ones disabled with "File unavailable" (`nav-offline-track-missing`) in the byline (offline_playlists.rs:218-243). Play/row click → `backend.check_offline_playlist(...)` async; result → `Action::PlayOffline(queue, start)` or toast `nav-offline-track-missing` (offline_playlists.rs:137-163, 244-250).
   - Snapshots saved to `offline-playlists.json` (per login, per channel) whenever a kept-downloaded playlist completes loading (offline_playlists.rs:19-119; collections.rs:381-421).
2. Header row: (songs) primary `ui-play` → `play_all`; `ui-shuffle`; always `nav-open-folder` FOLDER_OPEN → open downloads folder; (songs) Select pill + find box right (pages.rs:1749-1765).
3. **Download runs**: per line `cols = max(1, floor((full+8)/(280+8)))`, width `(full - 8*(cols-1))/cols`, 8 space before each line (pages.rs:1766-1784). Card `download_run` (pages.rs:1428-1458): 64 tall, radius corner(10), fill `glass(0.04)`; cover 44 at (10,10) (selection run: `glass_panel(0.07)` square + DOWNLOAD icon 20) with download veil; title semibold 14 at top+11 (`ui-selected-songs` for selections); line regular 12.5 dim at top+30 "{done} of {total} songs" or "Stopping…"; progress bar 3 tall at bottom-12, radius 1.5, track `glass(0.1)`, fill accent, animated `theme::anim(…, 0.4)`; × icon button 16 in a 32 rect at (right-26, cy), tooltip `ui-cancel-download` → `CancelDownload(key)` (also stops "keep downloaded") (actions.rs:340-346). Runs update via `Resp::Downloads(Vec<DownloadRun>)` (responses.rs:941-979).
4. 6 space; note regular 13 dim `nav-offline-downloads`; 12 space.
5. Empty: 20 space, `nav-no-downloads`, stop.
6. `list()` `show_album=true` (not movable). Sort default label "Newest first". Selection bar has no Download button here (pages.rs:559).
- Offline text on this page uses `backend-offline-in-downloads` (responses.rs:835-839).

---

### 2.11 Selection mode (pages.rs:477-579; mod.rs:392-435)
- `Selection{page, rows: BTreeSet<usize> (indices into the page's whole list), anchor, active}`; `on(page)` when on that page and active or non-empty (mod.rs:395-435).
- Enter: Select pill (`ui-select` LIST_CHECKS; becomes `ui-done`) → `start(page)`; or Ctrl/Cmd-click / Shift-click on any row (pages.rs:341-343, 477-483).
- Pick: toggle row, anchor = row; Shift-click adds the run from anchor to row **in on-screen order** (`find::run`) (mod.rs:421-434; find.rs:280-288).
- Changing the find query clears picks (pages.rs:391-397). Rows changing (load, like in LM, untick) clear the selection (responses.rs:304-306; collections.rs:209-212).
- Selectable pages: Album/Playlist, Library Songs (LM), Saved, History, Uploads, Downloads (pages.rs:485-498).
- **Floating bar** (pages.rs:500-579): foreground area pivot centre-bottom at `(area.center.x, area.bottom - 18 - bottom_inset)`; frame fill `menu_fill_solid`, radius menu corner radius, margins L20 R10 T8 B8, shadow offset 8 blur 24 `shade(0.45)`; items spacing 8: label semibold 14 `ui-select-songs` "Select songs" or `ui-selected-count` "Selected: N"; 10 space; when picks: `ui-add-playlist` LIST_PLUS (primary) → `AddToPlaylist(picked)`; (own playlist) `ui-remove-playlist` LIST_MINUS → `RemoveFromPlaylist(rows)`; like: all picked liked → hold-to-unlike pill `ui-unlike` else `ui-like` HEART → `LikeMany(picked, !all_liked)`; `ui-add-queue` LIST_MUSIC → `Enqueue` each; (not Downloads) `settings-download` → `DownloadMany(None, "", picked)`; then `ui-select-all`/`ui-select-none` LIST_CHECKS toggles all shown rows; × icon button `ui-done-selecting`. Width > 820 → labelled pills; otherwise 18-px icon buttons with tooltips (pages.rs:517-521). Escape or × or any action → clear (pages.rs:524, 575-577). Picked tracks are in on-screen order (pages.rs:509-513).
- **Phone**: always icon mode (<820); place above the mini player/bottom nav using `insets[1]`; enter selection by long-press on a row (in addition to the Select pill); tap toggles while selecting; Shift-range → optional "drag to select" or skip.

---

### 2.12 Find and sort in lists (find.rs; pages.rs:363-475)
- **Find box** `ListFind::show` (find.rs:178-231): hidden when the list has < `MIN_SONGS = 12` (non-hidden) songs and nothing typed (find.rs:16-17, 186-188). Box `min(avail, 260) × 38`, radius 19, fill `glass(0.09)`; SEARCH icon 15 dim at left+18; text field regular 14 from left+34 with hint `ui-find-list` "Find in this list" (faint); while searching, count "{found} of {total}" regular 12.5 faint at the right; × clear (26, at right-19, hover halo `glass(0.10h)` anim 0.15) clears and refocuses. Clicking the box or Ctrl+Shift+F focuses (find.rs:227-229). Query belongs to one page at a time; switching pages clears it (find.rs:182-185).
- **Matching**: every whitespace word (lowercased, accents removed via NFD) must appear in title, any artist or album (find.rs:273-303). Result memoised by (query, hide_explicit, sort, list ptr/len/id-hash) (find.rs:58-98).
- **Sort** (find.rs:23-39, 253-271): Default, Title (A–Z), TitleDesc, Artist, Album, Duration (shortest first), Reversed. Artist/Album sort by folded key, missing keys last, ties by title, stable. Per list remembered (`list_id`: playlist id, or "history"/"uploads"/"downloads"/"library-songs"/"LM"/"playlists"/…), 100 most recent kept (find.rs:20-21, 129-137, 234-251) — persisted (`sorts` is pub, serde).
- **Sort pill** `sort_pill` (pages.rs:427-447): hidden while the list is held (still loading). Label `ui-sort` "Sort" or `ui-sort-by` "Sort: {name}"; menu width 190 of `menu_choice` rows (CHECK on current). Options by page (pages.rs:402-425): Liked songs "Recently liked"+Oldest first; other playlists "Custom order"; Saved "Recently added"+Oldest first; History "Recently played"+Oldest; Uploads "Recently added"+Oldest; Downloads "Newest first"+Oldest; then Title, Artist, Album, Duration. Library grids: Recent, A–Z, Z–A. Albums: none.
- **Own playlist sort** `saved_sort_pill` (pages.rs:449-475): uses YTM's `PlaylistSort` list; forces the app sort to Default; label "Sorting…" while a sort is pending, "Sort: {name}" for the active non-manual one, else "Sort"; disabled while busy (sorting, loading or moving); picking an unticked one → `SortPlaylist(id, actions)`.
- Layout: `find_tools` allocates a 38-tall row; right-to-left when beside buttons (find box at far right, sort to its left), left-to-right when on its own line (sort then box) (pages.rs:369-389). `SORT_W = 175` (pages.rs:399-400).
- Play buttons honour the sort (`play_all`, pages.rs:220-226); a narrowed or sorted list plays what's shown via `PlayFound` (pages.rs:344-347).

---

### 2.13 Row drag (row_drag.rs)
- **Grip** (row_drag.rs:74-107): per row, a drag-sense rect the row's height (56+6) under the row's widgets; starts a `RowDrag{list, from, track, entry, seen}` only once egui says the pointer is *decidedly dragging* (moved past click tolerance or held). Disabled for touch (`finger`: last pointer event was a Touch) — on touch a drag scrolls (row_drag.rs:109-131). The picked row draws at opacity 0.35.
- **Ghost** (row_drag.rs:267-287): tooltip-layer area at pointer + (-28, -28), width `min(list width, 320)` × 56, radius corner(8), fill `panel(0.92)`; cover 40 at (8,8); title semibold 14 at (x=cover.right+10, top+10); artists regular 12.5 dim at top+30. Cursor = grabbing.
- **Reorder** `feedback` (row_drag.rs:133-159): target gap = nearest row boundary `floor((y-top)/rowH + 0.5)` clamped to [lowest, end] (row_drag.rs:289-292); horizontal tolerance 40 px beyond the list; no-op gaps (from, from+1) ignored; drop line on the debug layer: 2-px accent hline at `top + g*rowH - spacing/2` + 4-px accent dot at left+3 (row_drag.rs:185-193). Auto-scroll within 56 px of the list's top/bottom edge, up to 900 pt/s linearly (row_drag.rs:13-16, 294-299). Release → `Dropped{from, gap, id, entry}`; pages map shown indices back to whole-list indices and push `Action::PlaylistMove` (pages.rs:356-360).
- **Carry** (non-reorderable lists: albums, search, artist top songs, history…) (row_drag.rs:195-208): ghost follows; release anywhere else ends it.
- **Drop targets** (row_drag.rs:210-247; shell.rs:797-895): sidebar playlist rows of your own playlists (`PL…`) and Liked Music; while held over: fill `accent @ 0.18` + 1.5 accent stroke; dropped → Liked Music: `Action::Like(t, true)` + toast `status-added-liked`; playlist: `add_to_playlist(id, [t], Duplicates::Ask)` (shell.rs:888-895). The sidebar list auto-scrolls near its edges (`scroll_targets`). The queue also accepts drops (`receive` → `Action::QueueInsert{gap, track}`) (row_drag.rs:161-183; actions.rs:217-224).
- A drag whose list wasn't shown last frame is dropped (row_drag.rs:249-265).
- **Phone**: implement as long-press (≈ the "held too long" path) on a drag handle or the row → lift with haptic, ghost follows finger; edge auto-scroll same constants; drop targets: since there's no persistent sidebar on a phone, offer the Add to playlist sheet instead, or a drop strip/FAB of pinned playlists during a drag (adaptation; note the desktop explicitly disables grips for fingers).

---

### 2.14 Ratings (ratings.rs)
- Settings (persisted keys `ratings_*`): player_button, list_icons, dim_disliked, skip_disliked (off by default), confirm_unlike, unlike_hold_ms (default 600, clamp 200–3000), unlike_notices, dislike_notices (ratings.rs:15-73).
- **Row rating source** (`ratings::row`, ratings.rs:412-431): if signed in and list icons or dimming enabled, each visible row registers its id (hovered unrated rows first); Liked Music's songs show Like without asking (ratings.rs:387-392). Disliked rows are dimmed to opacity 0.58 when `dim_disliked` (widgets.rs:1658-1660).
- **Fetching** (`sync_ratings`, ratings.rs:450-493; `Ratings::sync` ratings.rs:345-374): playing song first, then visible rows not in `liked`; max 3 requests in flight, 0.2 s apart (`Req::SongRating{video_id, round}` quiet); a missing answer retried once after 2 s; cache ≤2000 entries; on window refocus after ≥600 s all are re-read and Liked Music reloads (ratings.rs:15-21, 291-300). `Resp::SongRating` → `finish` (responses.rs:620). Writes confirm entries so late reads can't overwrite (ratings.rs:306-309).
- **Hold-to-unlike gesture** (`like_gesture`, ratings.rs:135-239) used by row hearts, menu "Remove like", selection-bar unlike, player heart: when `confirm_unlike` and the item is liked, the press must be held `unlike_hold_ms`; progress empties the heart toward grey (`unlike_heart`, ratings.rs:258-261); releasing early returns progress to 0 over `secs(1.0)` and shows the hint bubble `settings-ratings-hold-to-remove` above the control for 3 s (ratings.rs:98-133, 241-256: semibold 12, padding 8×4, radius corner(7), menu_fill_solid). Enter/Space hold works with keyboard focus. Not liked → ordinary click.
- Rating ids: a song standing in for a liked video rates the video (`rating_id`, `rated_track`) (ratings.rs:399-410).
- **Phone**: the gesture maps directly to press-and-hold on the heart; use haptic tick at completion. Hover-revealed hearts on unrated rows don't exist on touch.

---

### 2.15 Account-related bits on these screens (account.rs, saved.rs)
- Sign in (Library signed-out state) → `start_sign_in`: opens the Google login web window; cookie → `Req::SetCookie` (account.rs:69-83). Phone: in-app WebView/Custom Tab login (see §5.15).
- Upload picker and `upload_files` (account.rs:10-50) — §2.9.4.
- Saved albums index (`saved.rs`): a process-wide set of library album ids filled from `Resp::Library`, `None` when signed out → album menus show Save/Remove only when signed in (saved.rs:9-27; responses.rs:351-354).

---

### 2.16 Notes (release notes dialog and "Updated" card) (notes.rs)
- Markdown subset parser: `#` headings, paragraphs, `- `/`* ` bullets (continuation lines join), inline `**bold**`, `` `code` `` (backticks dropped), `[text](url)`, bare http(s) URLs (trailing punctuation trimmed) (notes.rs:11-113).
- Render (`show`, size 14): heading semibold size+1 (12 space before except first, 4 after); paragraph regular, line height 1.5×, colour gray225 (dark) / text (light), 6 after; bullet: dot r2.2 at (left+6, top+0.75·size), text indented 18, 4 after; links blue (62,166,255 dark / 0,102,204 light), hand cursor + underline on hover, click opens browser (notes.rs:115-207, 229-232).
- **Dialog** (`dialog`, notes.rs:268-358): modal, width `min(540, screen-48)`, surface = menu colour (gray28 dark, alpha ≥0.85) with 1-px rule border, radius menu_radius, shadow (0,24) blur 70 `shade(0.55)`, backdrop `shade(0.55)`. Header margins 28/28/24/18: SPARKLES 15 accent + UPPERCASE semibold 12 dim letter-spaced 1 (`window-update-available` / `window-update-ready` / `settings-whats-new`); 8; "Onii-Sound {version}" bold 26; 6; status line regular 13.5 dim. Rule. Scroll body max height `clamp(screen_h-330, 160, 460)` margins 28/28/18/18: notes (or loader + `window-loading-notes`), 8, GitHub link `window-release-notes-github` regular 13. Rule. Footer margins 28/16, right-aligned pills spacing 10: Download+Later / Close / Restart to update+Later / Close.
- **"Updated" card** (`card`, notes.rs:360-427): bottom-right, 24 from right, 20 above the player bar, slides up 16 px and fades in (anim 0.35); width 330, margins L18 R12 T14 B16; title semibold 15 `window-updated`, 3, subtitle regular 13 dim `window-what-changed`; × icon 16 `window-dismiss`; 10; up to 3 summary items (feature headings + first sentence of bullets, "Fixes" heading skipped) each a 318×22 line with dot r2.2 and regular 13.5 text one row, plus faint "+N more" (`window-more-changes`); 12; pills `window-all-notes` (primary → opens dialog) and `window-got-it` (spacing 8).
- **Phone**: dialog → bottom sheet or full-screen modal; card → snackbar-like card above the mini player. (Self-update/Restart doesn't apply on Android; keep "What's new" only.)

---

### 2.17 Offline playlists (offline_playlists.rs)

See §2.10 item 1. Storage/scope notes: snapshots scoped to `(login, channel)` from `backend.playlist_cache_scope()`; switching account resets and rewrites the file; writes are off-thread, last-started wins, empty → file removed (offline_playlists.rs:46-103).

---

### 2.18 UI-layer state that is really app logic (port into the shared store, not components)
| Logic | Where |
|---|---|
| Kept album/playlist cache (8 max, 5-min freshness, streaming loads, stale reloads, move-wait) | lists.rs:16-454 |
| Local edit overlay (likes/removals/adds lag correction, header count) | lists.rs:456-663 |
| YTM sort wait/retry (4 tries, 2 s step) | lists.rs:665-735 |
| Card count sync "N tracks" in sidebar/library cards | collections.rs:157-168, 539-551, 582-587 |
| Pinned-first ordering | collections.rs:553-564 |
| Keep-downloaded playlists, confirmation, follow-ups | collections.rs:340-479 |
| Queue fill from streaming playlist (`QueueFill`, `page_fill`, `listed` rows) | collections.rs:215-242, 490-505; actions.rs:507-523 |
| Find/sort memo, per-list remembered sorts (100), hold while loading | find.rs:41-176 |
| Selection model (page-scoped indices, anchor ranges) | mod.rs:392-435 |
| Home infinite scroll + 20 s retry, Quick picks expansion | pages.rs:67-82, 631-645; responses.rs:216-222, 621-633 |
| Search paging (token match, dedupe, self-pointing token stop) | pages.rs:1062-1094; responses.rs:843-862 |
| Artist release paging state machine | backend.rs:399-439 |
| All-downloaded memo by hash | pages.rs:1393-1415 |
| Downloads merge (new at top, selection remap) | responses.rs:907-936, 383-404 |
| Ratings fetch scheduler | ratings.rs:263-375, 450-493 |
| Offline reachability backoff 5→60 s | pages.rs:132-148; mod.rs:3032-3033 |
| Offline playlist snapshots | offline_playlists.rs |
| Explicit hiding filter | pages.rs:105-108; find.rs:84-94 |
| Album-artist byline suppression | pages.rs:297-306 |

---

## 3. Now playing, mini player and player widgets

### 3.0 Conventions used in this section

- Paths are relative to the repo root. `np` = `src/ui/nowplaying.rs`, `mini` = `src/ui/mini.rs`.
- All sizes are egui **points** (≈ Android dp). "white α" = `theme::with_alpha(WHITE, α)`; `shade(a)` = black at alpha `a` (`src/theme.rs:751`); `glass(a)` = white at alpha `a` scaled by the theme's glass setting (`src/theme.rs:385`).
- **Animation timing.** Almost every transition goes through one of these helpers. Port them exactly:
  - `speed() = 0.65 / anim_speed` (`src/theme.rs:827,853`); `anim_speed` is Settings › Appearance › Animation speed, 1..4 (step 0.25) or `ANIM_OFF = 1000` (`src/theme.rs:833,837`). `fade()` is a per-theme multiplier (`src/theme.rs:61`), ≥0.3.
  - `anim_bool(id, on, secs)` = egui `animate_bool_with_time` (linear 0→1 over `secs*speed()*fade()`), then **eased**: `ease_out` cubic `1-(1-t)^3`, or `ease_back` (`1 + 2.70158·u³ + 1.70158·u²`, u=t−1) when the theme's `controls.spring` is on (`src/theme.rs:886-926`).
  - `anim_bool_linear` = same, no easing (`src/theme.rs:891`). `anim_bool_soft` = eased with `ease_in_out` cubic (`4t³` / `1-(-2t+2)³/2`) (`src/theme.rs:820,896`). `anim_bool_timed(secs)` = eased, duration `secs*speed()` (no `fade()`) (`src/theme.rs:913`).
  - `theme::secs(w) = w / anim_speed` — for hand-timed fades (`src/theme.rs:868`).
  - Raw `ctx.animate_bool_with_time(id, on, T)` = linear ramp over T seconds (used where the code then applies its own easing).
  - So a written "0.2" becomes 0.2 × 0.65 = **0.13 s** at default speed. Below, "written Xs" means before this factor; I give effective defaults where useful.
- `ease_out` and `ease_in_out` clamp their input to 0..1 (`src/theme.rs:815-823`). `smoothstep(x) = x²(3−2x)`.
- Repaint cadence: Now playing normally redraws at ~30 fps (`request_repaint_after(33ms)`), 16 ms (`pace::repaint_after`) while something animates (lyrics, video, record spin) (`np:243,1292,2136,2264`).

---

### 3.1 Now playing overlay — opening, closing, sheet

**State.** `app.np_open: bool`, `app.np_tab: NpTab` (`src/ui/mod.rs:137-145`: `Lyrics | UpNext | Related | Comments | Art`; `Art` = "neither panel, just the artwork"). `app.fullscreen`, `app.video_full` (video-only full screen).

**Open triggers**
- `Action::OpenNowPlaying(true)` — only if a track is current (`src/ui/actions.rs:479-483`). Sent by player-bar click (§1) and by a touch **swipe up on the player bar** (`src/ui/bar_swipe.rs:78`).
- `L` key → `toggle_lyrics()`: opens NP on Lyrics, or if already on Lyrics (and the song has lyrics) switches to Art (`src/ui/actions.rs:758-768`). `Q` → `toggle_queue()`: inside NP toggles UpNext↔Art (`src/ui/actions.rs:787-793`). Command palette can open it (`src/ui/palette.rs:493`).
- Dev hooks `YTM_NOWPLAYING`, `YTM_NP_TAB=comments|related|upnext|art` (`src/ui/mod.rs:1499-1509`).

**Close triggers**
- Header chevron-down button (also leaves full screen) (`np:383-388`); notch variant (`np:422-426`).
- `Esc` with no popup/modal: leaves full screen first if full screen, else closes NP (`src/ui/actions.rs:735-750`).
- Touch **swipe down anywhere on the sheet** (`np:96-98` → `bar_swipe::swipe`): finger travel ≥ `DISTANCE = 40` pt vertically, |dy| ≥ `STEEP = 1.5`·|dx|, within `LONGEST = 1.0` s, and the drag not taken by a child (lyrics scroll, seek line, window drag) except the sheet's own input-swallowing rect (`src/ui/bar_swipe.rs:10-16,30-60,66-82`). Only touch events count (mouse never). **This maps 1:1 to the phone.**
- `Action::OpenNowPlaying(false)`.

**Slide animation** (`np:27-100`)
- `t = anim_bool_timed("np-open", np_open && current.is_some(), look.app.np_open_secs).min(1.0)` (`np:29`). Default `np_open_secs = 0.42` (`src/preset.rs:1970`) → **0.273 s** effective at default speed, `ease_out` cubic (or `ease_back` clamped at 1 — comment: "a spring's overshoot isn't for this: past its place it would leave a gap at the bottom", `np:28`). The same value is computed in the shell (`src/ui/mod.rs:2180`) to stop drawing pages once `np >= 1.0` and not full screen (`src/ui/mod.rs:2227`).
- Sheet = window rect translated down by `screen.height * (1 - t)` (`np:44`). It slides up **behind the player bar** (bar is on a higher layer; NP is `Order::Middle`, `np:23-25`).
- Content height = `screen.h - bar_height()` (full screen: whole screen) (`np:46`); `bar_height = chrome.bar_height (+ bar_margin.y if floating)` (`src/ui/mod.rs:1902-1905`).
- While moving (`t < 1`) and not full screen: a 28-pt band above the sheet's top edge, vertical gradient transparent → `shade(0.3)` (soft shadow over the page) (`np:62-65`).
- Not interactable until `t >= 1` (`np:56`). The whole visible sheet allocates `Sense::click_and_drag()` to swallow input (`np:67`).
- `t <= 0.001` (fully closed): drop the animated cover clip, drop the video decoder (`app.video`, `video_frame`, `glow`) and restore background art (`np:30-38`). Reopening re-requests them.

**Window-chrome behaviors (desktop only)**
- Top `titlebar::HEIGHT = 56` strip (`src/ui/titlebar.rs:17`) drags the window (`np:73-76`). In full screen: double-click on that strip leaves full screen; press+drag leaves full screen and starts a window drag (`np:77-86`). Phone: drop.

**Padding / rects**
- Padding `[32, 20]` (x, y), or theme `now_playing.fullscreen_padding` in full screen (`np:88-89`).
- `np_rects(area)` (`np:857-862`): header = 44 tall at `area.min - (0, lift)` where `lift = 20 - titlebar::top_margin(20, 44)` (0 normally; 14 with the app's own title row: `top_margin = (56-44)/2 = 6`, `src/ui/titlebar.rs:378-380`); content starts `header.bottom + 12`.

---

### 3.2 Layout variants (by size, theme layout, tab)

**Classification** (`np:864-923`)
- `portrait` (stacked) iff `content.h >= content.w × R`, with hysteresis `R = 1.35` when currently side-by-side and `1.3` when currently portrait (`PORTRAIT_RATIO = [1.35, 1.3]`, `np:880-886`), state kept in egui temp data (`np:866-874`). Tests document intended monitors (`np:2659-2698`).
- `wide = !portrait && content.w >= 860` (`np:921-923`). `narrow = !portrait && !wide`.
- Theme cover layout `look.cover.layout_in(fullscreen)` ∈ `Split` (default) | `LyricsOnly` | `CoverHero` | `Corner` (`src/preset.rs:738-745,865-867`); side `Left` (default) | `Right`.
- Derived (`np:652-661`): `corner = wide && Corner`; `fs_corner = wide && fullscreen && cover.fullscreen.corner_layout`; `lyrics_only = narrow || corner || fs_corner || LyricsOnly`; `beside_cover = wide && LyricsOnly && background.fullbleed(fullscreen)` (reCover theme); `centered = portrait || (lyrics_only && !beside_cover)` (passed to the lyrics renderer = lines centered); `stacked_portrait = portrait && !lyrics_only`.

**Phone reality check (important).** A phone in portrait is always `portrait`, so the default theme uses **stacked_portrait**. `portrait_panel` (`np:890-918`) reserves ≥600 pt for the panel: `column = min(0.48·h, h − 600)`, `max_h = max(column − top_pad − above − below − 16, 100)`, `side = max(min(desired, cap), min(140, cap))` with `cap = min(0.82·w, max_h, art_max_px)`. On a 412×915 dp phone (content ≈ 348×761) this yields **side = 100 pt** whenever a panel is open (Lyrics/UpNext/Related/Comments), and ~285 pt on Art (glide=0, `art_side` of the centered column). The 600-pt rule must be adapted for phones (suggest: scale the panel minimum to e.g. 55% of content height) — flag to product owner.

**Common geometry**
- `col_art` (artwork alone, centered) = `Rect::from_center_size(content.center, (min(content.w, 0.9·content.h), content.h))` (`np:663`).
- `col_alone` = `col_art`, pushed below/above the theme's info card if it overlaps (16 gap) (`np:666-670`).
- `slide = 72` pt: how far panels/artwork slide while fading (`np:671`).
- `art_side(cs, col)` (`np:934-952`): default `clamp_min(min(col.w·0.82·clamp(cs.size,0.5,1.35), col.h−110), 160)`; theme `size_vh`: `min((col.h+76)·vh, col.w)`; `width_frac` overrides; `max_frac` caps; finally `min(art_max_px)` where `art_max_px` = fullscreen `max_px`, else `size_steps` by window width, else `cs.max_px`, else ∞ (`np:927-931`).

**Variant A — Split / CoverHero, wide (desktop side-by-side)** (`np:724-748`)
- Cover column fraction `frac` = theme `panel_frac[win|full]`, else 0.5 for CoverHero, else **0.42**. Column on the cover side (left default).
- Cover column glides from `col_art` (centered) to `col_panel` with `glide = smoothstep(p)` (`np:651,738`); image fetched once at the bigger of the two sizes (`np:740`).
- Panel rect: beside the column with a **28-pt gap** (`np:743-747`). Info card goes with the column.

**Variant B — lyrics_only (narrow, LyricsOnly, Corner-not-wide)** (`np:696-711`)
- Artwork alone in `col_alone`, opacity `art_vis`, translated `−72·(1−art_vis)` in x (fades in from the left as the panel leaves); when hidden, the cover is preloaded (`np:699-706`).
- Panel = whole content; or theme `fullscreen_panel_frac` share on the side away from the cover (full screen, not portrait); or `beside_cover` → from `content.left + 0.46·w` (`np:707-711`).

**Variant C — stacked_portrait (phones)** (`np:712-723`, `portrait_panel` `np:890-918`)
- `top_pad = clamp(0.03·content.h, 16, 48)`; text block height under cover `text_h = 22 + title_px·1.4 + artist_px·1.3` (no title card) or `title_px·1.4 + artist_px·1.5 + max(2·pad, 22) (+11 if not attached)` with a title card.
- `desired = min(0.76·w, max_h)·clamp(cs.size, 0.65, 1.3)`.
- Column rect `col_panel = (content.min + (0, top_pad + above), (content.w, side + below))`.
- Column and cover side interpolate between `(col_alone, side_alone)` and `(col_panel, side_panel)` by `glide` (`np:715-718`).
- Panel rect: from `min(col_panel.bottom + 12, content.bottom)` to content bottom (`np:723`); it slides **vertically** from +72 (`np:761`) and is clipped to not go above its top (`np:789-791`).
- Info card: in the corner while alone (glide < 0.5), by the cover when stacked; it cross-fades with `card_vis = |2·glide − 1|` (`np:722,751`).

**Variant D — Corner (wide)** (`np:692-695`, `corner_block` `np:955-977`)
- `corner_h = clamp(0.24·content.h, 96, 190)`. A square cover `corner_h` on the bottom-left, title bold `title_px` at `x = art.right+20`, `y = bottom − title_px − artist_px − 18`; artist line regular `artist_px` text_dim at `bottom − artist_px − 8`; width `max(r.right − x, 40)`. Lyrics panel above, ending `corner_h + 12` above the bottom.
- Cover click = TogglePlay; hover routes the wheel to volume (`np:964-970`).

**Variant E — fs_corner (full screen corner layout)** (`np:675-691`)
- Split at `content.right − content.w·fullscreen_panel_frac(default 0.5)`; the artwork alone fades/slides out (`art_vis`) while the corner block (cover + title, bottom-left, ending 24 left of split) fades in (`1 − art_vis`). Panel = right part.

**Info card (theme)** (`np:979-1023`): room `(clamp(0.34·content.w, 220, 420), 76)` at bottom-left (or top-left with `info_card_top`), margin `info_card_margin`. Fill `shade(info_card_look[0]=0.45)`, radius `info_card_look[1]=14` (`src/preset.rs:1074`), optional frost. Art 56×56 at +10,+10, radius 8; title `min(title_px,18)` at `art.right+12, top+14`; artists `min(artist_px,14)` at `top+40` (linked). Text-only variant: width = text + 28, height `title_px·1.3 + artist_px·1.3 + 30`, text at +14,+14.

---

### 3.3 Panel (tab) motion — exact formulas

`panel_motion` (`np:553-617`), computed once per pass:
- `want`: Art → false; UpNext/Related/Comments → true; Lyrics → `lyrics_panel_wanted(loaded, wait_done, prev_open)` (`np:533-539`): lyrics loaded & present → true; known none → `!wait_done`; still loading (`app.lyrics == None`) → keep previous open state (no flash between two songs without lyrics). Manually switching into Lyrics forces `lyrics_open = true` (`np:566-568`).
- `wait_done`: theme `now_playing.no_lyrics.center_after` seconds (default −1 = never wait) per track id (`np:580-592`, `src/preset.rs:1023,1030`): the cover stays in its panel place that long, then glides to the middle.
- `last_panel`: the last non-Art tab (so the panel that fades out is the one that was shown) (`np:560-563`).
- `p = animate_bool_with_time("np-panel", want, 0.6·speed())` → **0.39 s** linear (`np:603`); full-rate repaint while 0<p<1.
- Opening (`want`): `panel_vis = ease_out((p − 0.3)/0.7)`, `art_vis = 1 − ease_out(p/0.45)`.
  Closing: `q = 1 − p`; `panel_vis = 1 − ease_out(q/0.45)`, `art_vis = ease_out((q − 0.3)/0.7)` (`np:610-615`). I.e. the leaver goes over the first 45%, the arriver comes over the last 70%.
- Panel rect offset: `shift·(1 − panel_vis)` where shift = `(+72, 0)` (or `−72` when cover on right and not lyrics_only), `(0, +72)` when stacked_portrait (`np:760-762`). Theme `fullscreen_panel_inset [top,bottom]` trims it in full screen (`np:763-768`).

**Tab cross-fade inside the panel** (`np:769-800`), for each of Lyrics/UpNext/Related/Comments:
- `w = animate_bool_with_time("np-tab-<x>", panel_tab == tab, 0.45·speed())` → 0.2925 s linear.
- Incoming: `vis = ease_out((w − 0.35)/0.65)`, rises from `+18·(1 − vis)` pt. Outgoing: `vis = smoothstep(clamp((w − 0.45)/0.55))` (gone in the first 55%), no rise.
- Opacity = `panel_vis · vis`. Lyrics tab never drawn when `no_lyrics`.
- Panel content dispatch: Lyrics → `lyrics_panel(.., centered)`; Related → `related::panel`; Comments → `comments::panel`; UpNext → `shell::queue_list(app, ui, "np")` (queue UI: §1) (`np:794-799`).

**Tab switching UI ("header extras")** (`np:389-409,460-516`)
- Header row, left: close chevron (`icon_button` 22). Right: the **⋯ options button** (34×34, circle r=17, `glass(0.09+0.07h)`, three dots at x ∓6, r=1.9, white α `0.75+0.25h`, hover anim written 0.12) (`np:2399-2414`).
- Left of ⋯, revealed only when the pointer is near (rect from `cursor.right − full_w − 48` to `menu_right + 24`, down to `header.bottom + 24`) or a chip has keyboard focus: `t = anim_bool("np-header-extras", near||focused, 0.2)`; strip width `full_w·t` (initial `full_w = 220`), clipped, opacity `t`; 8 pt gap (`np:396-408`).
- Strip contents (right→left): full-screen toggle (`EXPAND`/`SHRINK`, icon_button 18), 8 gap, then chips: **Comments** (only with Settings › Playback › Show comments; if turned off while on Comments → Art), **Related**, **Up next**, **Lyrics** (`np:475-513`). Visual order left→right: Lyrics · Up next · Related · Comments · [⛶] · ⋯.
- Chip semantics: clicking the active chip turns it off → `NpTab::Art`; clicking another selects it (`np:491-513`). Lyrics chip on a song without lyrics: disabled, opacity 0.45, tooltip "player-no-lyrics" (or "player-video-lyrics" in video mode); the *choice* stays Lyrics so the next song with lyrics shows them (`np:502-510`).
- **Phone mapping:** hover-reveal is impossible; show the chip row permanently (or as a segmented control under the header), keep the toggle-off-to-Art semantics.

**Notch header** (`np:415-454`, desktop custom title bar with "notches"): close chevron in the start notch (16 pt), ⋯ in the window-buttons notch (`NOTCH_BUTTON = 30×24`, `src/ui/titlebar.rs:23`), extras slide out with notch width anim written 0.16, then contents fade written 0.12 after the notch has room; GAP 6; compact chips; full-screen glyph 15. **Desktop-only**; phone uses the normal header.

**Header auto-hide** (theme `header_autohide`, full screen only) (`np:325-338`): pointer still >2.5 s → `shown = anim_bool("np-header-shown", !quiet, 0.3)`; header translated up by `(44 + 20)·(1 − shown)`. Phone: hide header after 2.5 s without touch.

---

### 3.4 Cover column (artwork, title, artist)

`cover_column` (`np:1218-1497`)
- **Position**: `center_y = col.top + side/2 + max(col.h − side − 110, 0)·0.35·free` (free = 1 − stacked glide) (`np:1250`); plus theme `offset_vh·window_h + padding` (`np:1249`).
- **Open animation (theme)**: `opened = anim_bool_timed("np-cover-open", np_open, cs.open_secs=0.6)` when the theme sets `open_scale<1`, `open_slide≠0` or `open_fade`: scale `lerp(open_scale, 1)`, x-slide `open_slide·side·(1−opened)`, opacity `opened` (`np:1226-1255`). Default theme: none.
- **Full-screen enter/leave (theme)** `cover.fullscreen.enter/leave = [scale, secs]`: `p = ease_out(animate_bool(fullscreen, secs/anim_speed))`, scale `lerp(from,1,p)`, vertical shift `enter_shift_vh·(1−p)·window_h`, fade over `settle_fade` of the time (`np:1234-1258`).
- **Shape**: `Rounded` (radius `cs.radius = 3` or `radius_pct·side`, clamped ≤ side/2; `top_only` = only top corners) | `Circle` | `Record` (spinning disc) (`np:1259-1262`, `src/preset.rs:757-763,876`).
- **Shadows**: main `soft_shadow(art, radius, cs.shadow_blur=60, cs.shadow)` (default shadow 0 = none); disc >255 radius uses `disc_shadow`; optional offset; up to 4 extra `[y, blur, a]` shadows (`np:1263-1277`).
- **Record**: angle `+= dt·TAU/max(spin_secs,4)` (default spin 60 s/turn) while playing (or `spin_when_paused`), dt clamped 0..0.1, repaint 16 ms; with `record_details`: 5 groove circles r = side/2·(0.42 + 0.1·i), i=1..5, stroke 1 `shade(0.18)`; label disc r = 0.09·side `shade(0.35)`; spindle r = 0.022·side rgb(10,10,12) (`np:1284-1305`).
- **Brightness** `cs.brightness` (fullscreen override) → overlay `shade(1 − b)`; `overlay_gradient [top,bottom]` black wash; `cs.opacity`; outline `[width, white α]` (`np:1278-1334`).
- **Animated cover (canvas)** painted over the still cover with the same corner radius, alpha = fade-in (see §3.11) (`np:1312-1317`).
- **Cover hover/click** (`np:1335-1360`): hit rect = art clipped below the column top; round covers only answer inside the disc. Not in full-screen-player mode: `hover = anim_bool(0.16)`; dims cover by `shade(cs.hover_dim=0.28·hover)` (`src/preset.rs:906`); unless `cover_play_bare`, a disc of diameter `cover_play_px = 76` filled `shade(0.58·hover)`; play/pause glyph size `76·0.49 ≈ 37.2` (× `cover_play_hover` when pointer is over the disc), white α hover. **Click → `Action::TogglePlay`.** Hover routes the mouse wheel to volume (`volume_wheel.pointed`).
  Phone: tap cover = play/pause; show the disc briefly as tap feedback.
- **Theme extras on hover** (`!player`): `cover_progress` capsule — 34 tall, width `max(art.w − 40, 120)`, at `art.bottom − 34`, radius 17, `shade(0.4)`, times semibold 12 at ±14, line `(w − 110)×4`, track white 0.25, fill white, click seeks, right-click = A-B loop menu (`np:1364-1393`). `cover_controls`/`fullscreen_cover_buttons` — prev/next discs at center ±74, size `max(btn_px=44, 36)`, `shade(btn_a=0.5)` (+0.22 on hover, scale `btn_grow`), icon 20 (`np:1394-1411`).
- **Title block** (`np:1412-1470`): defaults `title_px 24` **bold** white α `title_alpha=1`, `artist_px 16` regular `text_dim` α `artist_alpha`, align **Center** (`src/preset.rs:1074`). `w = min(side, col.w, title_max_px) − 2·pad`. `title_y = min(art.bottom, col.bottom − title_px − artist_px − 24) + 22` (or `max(pad,12)` when the theme's title card is attached). Artist line at `title_y + title_px·1.4`. Title draws the explicit badge (`widgets::title_at`), optional drop shadow `[dy, α]`, optional edge fade. Artists are **individually linked** (`widgets::linked_text` → open artist page). Optional theme `title_card` box (fill, stroke, dashed 6/4, radius, shadow, attached to cover bottom).
  No album name is shown in Now playing (only in the mini card).
- **"No lyrics" note** (Lyrics tab, `no_lyrics`) (`np:1471-1496`): under the artist at `title_y + title_px·1.4 + artist_px·1.6`; text = theme `no_lyrics_text` or "player-no-lyrics"; size `max(rem·10, 12)` (rem default 1.4 → 14), `text_dim` α 0.8; optional music icon `rem·24`; centered if `rem > 2`, else left at `art.left`; wraps ≤3 lines in `col.w`. Alpha holds 3 s then fades over `secs(1.0)` unless `stays`.

**Full-screen "cover player"** (`np:1040-1212`) — when `fullscreen && art.w >= 280`, the cover itself is the transport (no player bar in full screen):
- Scale `s = clamp(side/520, 0.75, 1.2)`. Square: `row_y = art.bottom − 44s`; disc: `c.y + 0.6r`. `seek_y = row_y − 50s`; `label_y = seek_y − 16s`; `seek_w = half_w(label_y, 30s)`, seek hit height 24. `half_w(y, inset)` = chord half-width inside the disc for round covers, else `r − inset`.
- Buttons at `c.x + gap·k`, `gap = min(66s, half_w(row_y, (20s+22)/2 + 4)/2)`: shuffle k=−2 (20s), previous −1 (26s), play/pause 0 (36s), next +1 (26s), repeat +2 (20s; REPEAT/REPEAT_1). Repeat-on dot r=2 white at `+19s` below. `cover_glyph`: hit disc diameter `px + 22`; hover anim written 0.12 → white α `0.14·h` disc; press scale 0.9, hover scale `1 + 0.08h`; "off" glyph α `0.6 + 0.4h` (`np:1199-1212`).
- Volume: vertical bar — square: `x = art.right − 32s`, top `c.y − 0.26·side`, height `0.38·side`; disc: `x = c.x + 0.76r`, top `c.y − 0.4r`, h `0.6r`. Width `(6 + 5·lit)·s` growing inward (outer edge fixed at `x + 3s`), lit anim written 0.15; edge `shade(0.2)`, track white 0.28, fill white from bottom; when lit, "NN%" semibold 12s at `left − 10s`. Click/drag sets `volume = (bottom − y)/h`. Mute glyph 17s below (VOLUME_X / VOLUME_1 <0.5 / VOLUME_2), click → `toggle_mute` (stash, restore default 0.6, `mini:2321-2330`). Wheel over bar/mute = volume ±`PER_PX`.
- Visibility: `shown = anim_bool_soft("np-cover-player", (over||dragging) && !quiet, 0.4)` (0.26 s ease-in-out). `quiet` = pointer still > **2.5 s** and not busy (on a control, dragging volume/seek, popup open, or paused). Cursor hidden when quiet (`np:1064-1087`). Volume-by-wheel elsewhere wakes it (`volume_wheel.rs:138`).
- Dimming: square → `picture_wash` 0 at top → `0.42·shown` at bottom; disc → `shade(0.22·shown)` circle.
- **Resting hairline** (when `shown < 0.99` and no theme bottom progress bar): from `rest_y = art.bottom − 12s` (disc: `c.y + 0.86r`), width `half_w(rest_y, clamp(radius, 12s, 0.3r))`, thickness 2 → morphs (`lerp` by `shown`) into the seek bar at `seek_y`, thickness 3; dark edge `shade(0.3·(1−shown))`, track white `0.25·shown`, fill white α `lerp(0.9,1.0)` (`np:1098-1115`). Then the real `seek_line` takes over (`np:1137-1139`). Times semibold 12s, white 0.75 above seek ends (`fmt_time`, `fmt_end` honors `time_left`).
- **Phone mapping**: this is the natural full-screen (landscape) player; replace "pointer still 2.5 s" with "no touch for 2.5 s", tap toggles visibility.

**Theme full-screen bottom progress** (`fullscreen_progress_px > 0`) (`np:829-854`): bar along the screen bottom, track white 0.12, fill white 0.32, radius `fullscreen_progress_radius`, times semibold `clamp(px·0.55, 10, 14)` at ±12 inside; click seeks; right-click = loop menu.

---

### 3.5 Seek lines (Now playing)

`seek_line(hit, id, (pos,total), fill)` (`np:1668-1707`), used on the cover player and video full screen:
- `lit = anim_bool(hover||dragged, 0.15)`; thickness `3 + 2·lit`; track white 0.25; fill `fill` color; A-B loop overlay; knob r `6.5·lit` at the fill end.
- Hover tooltip: time under pointer `fmt_time`, semibold 12 white, box `size + (12,6)` centered 22 above, `shade(0.75)`, radius `menu_radius`.
- Primary drag → `app.seek_drag = Some(t)` (live preview); drag end or click → `seek_drag = None` + `Action::Seek(t)`. Right-button drags don't seek (reserved for the menu). Accessibility: slider widget info.
- Every seek bar registers with `seek_wheel.hover` (wheel seeking, §3.9).
- `Action::Seek` → `seek_to` + `lyric_view.resume()` (`src/ui/actions.rs:258-261`); `seek_wheel_seeked` then **holds the shown position at the target until playback reaches it (±1 s) or 2 s pass** (`src/ui/seek_wheel.rs:229-239,178-181`) — keep this on phone so the thumb doesn't snap back.

---

### 3.6 Header: Song/Video switch and ⋯ options menu

**Song/Video switch** (`np:343-362,1500-1549`)
- Shown iff `now_playing.show_video_switch` (default true) and `playback::shows_video_switch(...)`: not in a jam; and the track has a video, or this play chose a side, or it's playing as its video, or (not songs-only and the song's music video was found) (`src/ui/playback.rs:50-55`). For a plain song, the lookup `app.song_video()` fires `Req::MusicVideo(track)` once per song (`src/ui/playback.rs:556-569`) — only when the switch could show.
- Layout: 170 wide × header height, centered in the header (theme: bottom corner, `y_offset_full`). Two chips "Song" / "Video", spacing 6 (`widgets::chip`). Theme options: back pill 150×42 radius 21 (white or black α `back`, stroke, shadow, frost); selected cell 68×34 at ∓36/+34; `plain` = words (theme vector icons named "song"/"video" at 18 if present, else semibold 13.5), white when on/hovered else text_dim.
- Click on the other side → `Action::SongVideo(!picked)` (`np:1545-1548`), which plays the listed upload / music video / song version for this play only (`src/ui/actions.rs:249-257`). `picked = app.video_picked()` (`src/ui/playback.rs:546-552`).

**⋯ options menu** (`np:2399-2436`), popup width 256, closes on click outside:
1. `heard_action_icons` — the song's first actions as an icon row (like, etc.; `widgets::song_action_icons`), for **what's heard** (the song version standing in for a music video); a Like action is rewritten to `heard_like_action` (`np:2440-2449`).
2. divider; **lyric options** (only when Lyrics tab shows lyrics) (`np:2479-2524`):
   - "Lyrics source" submenu row: value = current source name with a sync-type dot; opens a 300-wide submenu listing `lyric_prefs.available(set)`; each `source_row` (ROW = 32): dot r=3 at left+16 in sync colour — Syllable `#C4A0FF`, Word `#82C8FF`, Line `#FFCD6E`, Unsynced `#AAAAAA` (`np:2377-2384`); name regular 13.5 at left+30; kind label regular 12 faint, right-aligned at right−34; check at right−16; current row `glass(0.05)`, hover `glass(0.08)`. Single source → row not openable, tooltip "player-only-lyrics-source". Picking: `lyric_prefs.pick`, `downloads::lyrics_picked(id)`, `lyric_view.reset()` (`np:2518-2523`).
   - Switch rows: "Translation (language)" ↔ `app.show_trans`; "Romanization" ↔ `app.show_roman`. Switch: track 32×18 r=9 at right−27, `lerp(glass(0.16+0.06h), accent, t)`, knob r=7 sliding `left+9 → right−9`, anim written 0.16; knob dark gray(24) on pale accents (r+g+b > 620) (`np:2596-2615`).
   - "Timing" row: `‹` (−0.1 s, "lyrics earlier"), label `+0.0s` format `{:+.1}s` with "+0.0"→"0.0" (double-click resets to 0), `›` (+0.1 s, "lyrics later"); per song+source offset `lyric_prefs.set_song_offset` (`np:2502-2517`). `mini_icon` 22×24 icon 14; `mini_text` semibold 12, h 24, radius 7 (`np:2618-2646`).
3. divider; **Video quality** rows (when a video is shown): caption + 1080p/720p/480p/360p option rows (`VIDEO_QUALITIES`, `src/ui/mod.rs:2740`; default 720 `src/ui/mod.rs:1235`) → `set_video_quality` (`np:1859-1868,2065-2074`).
4. divider; **Sleep timer** submenu (not in a jam: pausing would pause everyone): value = Off / "End of song" / "N min" left (ceil minutes); choices Off, 15, 30, 45, 60 min, End of song → `app.set_sleep` (`np:2452-2477`).
5. divider; `widgets::song_actions_rest(...)` (remaining song actions; §2.1).
- `submenu_row` geometry: ROW 32; label regular 14 at left+12; value regular 13 dim right-aligned at `right − 12 − arrow(22)`; dot r=3 at value−9; chevron-right 14 at right−18; hover `glass(0.08h)` (`np:2529-2564`). `menu_caption`: uppercase semibold 11 faint, row 26 (`np:2566-2569`).
- Phone: present as a bottom sheet with the same sections; submenus become pushed pages.

---

### 3.7 Lyrics panel hosting

`lyrics_panel(app, ui, rect, now, centered)` (`np:2146-2171`)
- `app.lyrics` is `None` (fetching): at 35% of the height, centered `widgets::loader` spinner + "player-loading-lyrics" in text_dim.
- Chosen source absent (or theme hides instrumental-only sets): at 40% height, "player-no-lyrics" semibold 20 text_dim.
- Panel rect = rect minus 4 at the bottom. `Sync::None` → `plain_lyrics`; else `synced` → `karaoke::View::show(Frame{…})` (§6). Frame fields from NP: `centered` = layout's `centered` (`np:795`), `copy_menu: true`, `soft: false`, `quick_scroll: app.quick_lyric_scroll`, `fullscreen`, own `scale/weight/deco_scale` from `lyric_prefs` (`np:2242-2246`). Time `t = lyric_clock.tick(position_smooth − lyric_latency) − offset(id, provider, word_sync)` (`np:2221-2223`).
- Clicking a line: `out.seek` → `Action::Seek(s + offset + latency)` (`np:2252-2256`). Copy menu → toasts "player-lyric-line-copied"/"player-lyrics-copied" (`np:2353-2359`).
- Romanization/translation per line: shipped (TTML) first, else fetched extras for (video, provider, target) (`decorations`, `np:2175-2213`); hidden if identical to the line (case-insensitive trim).
- **Resume-autoscroll pill** (when the user scrolled the lyrics, `out.user_scrolling`) (`np:2267-2315`): `shown = anim_bool(0.2)`; font lyric font Semibold `resume_text_px` (default 17.5); size = text + (20,10) + 2; y = `rect.top + 8 + lerp(−3·17.5, 0.5·17.5, ease_out(shown))`, centered (theme `resume_fullscreen [left, down]` alt placement); fill white (or black) α `resume_look[1]`, 1-px stroke α `resume_look[2]`, radius `resume_look[0]`, optional shadow/frost; hover anim written 0.25 → blurred text glow in the theme glow colour. Click → `lyric_view.resume()`.
- **Plain lyrics** (`np:2318-2351`): vertical ScrollArea; header "player-lyrics-unsynced" regular 13 faint, +14; each line font size `max(min(style.plain_size(), rect.w/14), 18)`, white α 0.85, gap `0.25·size`; RTL lines right-aligned; right-click (only) → copy menu; Unison credit (regular 11.5 faint, links) after +14; +80 bottom padding.
- **Lyrics beside a video** (theme `video_lyrics`, wide, Lyrics tab): video takes `video_panel_frac` (default 0.63) of the width minus 24, lyrics the rest (`np:629-637`).

---

### 3.8 Video mode (music videos)

**Which video**: `app.shown_video()` = the playing track if it has a video, not in a jam, and video on (setting or playing-as) (`src/ui/playback.rs:539-542`). In video mode, lyrics aren't shown unless the theme's `video_lyrics` and wide (`np:322-323`).

**Decoder/data flow** (`video_frame`, `np:2078-2142`)
- Not decoded while the window is hidden or the mini player is busy and not PiP (`np:2080-2082`).
- New track → `app.video = (id, None)`, clear frame/content/glow, `Req::VideoStream { video_id, max_height: app.video_quality }` (`np:2083-2089`, `src/backend.rs:121,1733-1738`). `Resp::VideoStream` → `video::Player::start(stream, http, audio_status)` if id & quality still match; `None` → clear frame + toast "status-video-unavailable" (`src/ui/responses.rs:233-247`).
- Frames are pulled by audio clock: `Player::take_due` pops every frame with `pts <= position_smooth` (`src/video.rs:517-525`); 12 frames buffered (`src/video.rs:22`). Failed → no frame (placeholder stays).
- Side effects per frame: theme `video_backdrop` → every 0.25 s set the live background art from the frame (`np:2096-2108`); `ambient_light` → glow target colours 32×18 (`np:2109-2120`, `src/video.rs:422-445`); video-fill bar detection every 0.5 s (`np:2121-2129`, `src/video.rs:451-478`).
- Quality change: `set_video_quality` drops player and re-requests; old frame stays up meanwhile (`np:2065-2074,2091`).
- Repaint 16 ms while playing; 100 ms while paused without a first frame.
- Android: use ExoPlayer/MediaCodec surface for the video synced to the audio clock, rather than CPU decode; keep 1080/720/480/360 cap semantics.

**Video stage (windowed)** (`np:1552-1637`)
- Side panel: UpNext/Related/Comments beside the video at **360 wide** (+24 gap) when `content.w > 900` and not portrait; otherwise **under** it with height `0.45·content.h` (+8 gap) (`np:1555-1560,1624-1636`). Phone portrait → panel under the video.
- Picture fit inside the stage, keeping **64 pt** below for the title; width capped by theme `video_max_frac` in full screen; vertically centered in `stage.h − 64` (`np:1561-1571`). Radius `video_radius` or cover radius (`np:1573`). No frame yet → `video_placeholder`: black + the biggest thumbnail (16:9 crop of 4:3 thumbs via uv y 0.125..0.875), then `maxresdefault` when it loads (`np:1872-1883`).
- Hover: disc r=38 `shade(0.58·h)` + play/pause glyph 37 (anim written 0.16). Click → TogglePlay. **Double-click → TogglePlay (undo the first click's toggle) + video full screen** (`np:1586-1592`).
- Hover corner buttons (`corner_button`, 40 diameter, `shade(0.5|0.75 hovered)·shown`, icon 18) at `(right−30, top+30)`: PiP "Ctrl+M" → `Action::Mini(true)`; at `(right−30, bottom−30)`: full screen "F" → `set_video_fullscreen(true)` (`np:1593-1605,1640-1647`).
- Title bold `min(title_px,22)`, artist regular `min(artist_px,15)` text_dim (linked) at `picture.bottom + 12`, aligned per theme (`np:1606-1620`). Theme `video_pill`: the currently sung line in a frosted pill (semibold 15, `shade(0.45)`, padding 24×12, at `picture.bottom − 34`), or the Unison credit after the last line (`np:1886-1933`).

**Video full screen** (`app.fullscreen && app.video_full`) (`video_fullscreen`, `np:1712-1832`)
- Black background. `Z` (no modifiers, not typing) toggles **fill** vs fit (`np:1718-1720`). Fill = scale to cover the screen using detected content UV (black-bar crop), union of detections (`np:1722-1726,1835-1839`).
- Click anywhere → TogglePlay; double-click → TogglePlay + leave full screen (`np:1733-1741`).
- Controls visible unless quiet: pointer still > **2.5 s** and not (pointer in bottom 104 or top 88, seek drag, popup, paused); `shown = anim_bool(0.25)`; cursor hidden when quiet (`np:1742-1765`).
- Top gradient 120 tall `shade(0.6·shown)`→transparent; bottom gradient 160 tall →`shade(0.75·shown)` (`np:1767-1770`). Title bold 20 white at (28, 22), artist regular 15 dim at (28, 50), width `w − 56`.
- Seek line at `bottom − 66`, hit ±8, inset 20, **accent** fill (`np:1779-1783`).
- Button row from `line_y + 10` to `bottom − 6`, inset 12, spacing 2. Left: previous (20), play/pause (24), next (20), mute (19), volume slider 90×20 (`shell::volume_slider`), 14 gap, running time regular 13.5 (`fmt_running`, tap toggles elapsed/left; width reserved for the widest). Right: exit full screen SHRINK (20, "Esc"), PiP (19, "Ctrl+M"), fill/fit MAXIMIZE_2 (18, "Z", active when filling), 6 gap, **quality button**: "720p" (actual stream height if known) semibold 13 + gear 15 at left+17; size `(text+44)×32`, radius 16, `glass(0.10+0.08h)`; menu above (TOP_END), width 170 (`np:1785-1857`).
- Phone: this is the landscape video player; tap toggles controls; PiP → Android PiP.

**Ambient light / glow** (`np:1946-1973`): 32×18 texture of eased frame colours (`k = stable_dt·2.5` per frame), painted 8% larger than the view each side, tint gray `150·readable` (darker on bright pictures), then `shade(0.25)` over it. Only when `ambient_light` and a video shows (`np:236-238`).

---

### 3.9 Wheels (desktop input) — gesture math

These run in `raw_input_hook` **before** egui sees events, in order: volume wheel, then seek wheel, then smooth scrolling (`src/ui/mod.rs:2522-2533`); skipped while middle-click autoscroll is active.

**Shared constants** (`src/ui/wheel.rs`): `NOTCH_PX = 70` pt per notch (`:16`), `GLIDE = 0.06` s time constant (`:18`), `COAST = 0.25` s (`:21`), `SPEED_WINDOW = 0.15` s (`:23`), `TOUCHPAD_SCALE = 2.5` (`:28`), `MAX_SPEED = 15000` pt/s (`:31`), `PAUSE = 0.15` s ends a scroll (`:33`).

**Smooth scrolling `Glide`** (`src/ui/wheel.rs:35-288`): wheel notches → pending pixels released each frame as `pending·(1 − e^(−dt/τ))` (exponential ease-out, settles ~0.18 s); reversing direction cancels pending; with Smooth scrolling off a notch scrolls all at once in <8-pt steps. Touchpad deltas ×2.5, and on lift-off coast at `lift_off_speed·0.25` (speed = sum of moves in the last 150 ms / elapsed, capped 15000 pt/s); click/key/touch stops a coast. macOS passes through. **Phone: not needed** — use native RN scroll physics.

**Volume wheel** (`src/ui/volume_wheel.rs`): over a cover (NP cover, corner cover, mini covers) the wheel sets the volume.
- `PER_PX = 0.05 / 70` → **5% per notch** (`:18`), same constant used by every volume control (cover player, mini volume button, card edge zone).
- A scroll is the cover's only if it *starts* on the cover (and not on a seek bar drawn over it); then all of it until a 0.15 s pause or a button press (`:68-120`). Ctrl/Cmd/Shift wheel passes through (zoom/horizontal). Momentum (macOS coast) never counts. Line units: `delta.y·70·PER_PX`; Point units: ×2.5 (not macOS) unless within PAUSE of a notch (high-res wheel part-notches).
- Effect: `audio.set_volume(clamp(vol + turned, 0, 1))`, stops page glide, wakes the full-screen cover player (`:126-146`).
- Round covers answer only inside the disc (`:28-30`).

**Seek wheel** (`src/ui/seek_wheel.rs`): wheel over any seek bar (and ←/→ keys) seeks.
- `STEP = 5 s` per notch/arrow (`:17`); touchpad `NOTCH_PT = 70/2.5 = 28` pt per step (`:19`); drift under `MIN = 1 s` ignored (`:21`); seek sent once the wheel rests `SETTLE = 0.3 s` (`:23`); shown target held until playback within `NEAR = 1 s` or `HOLD = 2 s` (`:25-27`); never closer than `END = 1 s` to the end (`:30`).
- The shown position (`app.seek_drag`) moves immediately; one seek per gesture (`:83-148,167-176`).
- Arrow key: first press seeks immediately; held repeats (or presses while one is in flight) move the target and seek after 0.3 s rest (`:153-165`). Keys ignored while typing/popups/dialogs (`src/ui/actions.rs:670-688`), when nothing plays, queue played out, pointer down, or jam guest without control (`:265-283`).
- Song change or another seek source makes the target stale → dropped (`:193-239`).
- **Phone mapping**: wheel N/A. Keep the *hold-until-landed* behaviour for tap/drag seeks (§3.5) and the 1-s end guard. Optionally map hardware keyboard ←/→.

---

### 3.10 A-B loop (`src/ui/ab_loop.rs`)

- Model: `AbLoop { id, start, end: Option<f64> }` for the song **heard** (`playing_id`), dropped when another song plays or for jam guests (`:17-22,52-54,114-118`).
- `MIN_LEN = 2.0` s (`:13`). `start_at(at)`: start = max(at,0); drops an end closer than 2 s after it (`:26-31`). `end_at(at)`: if before start+2 → start resets to 0; end = at only if ≥ 2 s (`:35-40`).
- `loop_end_at` clamps the end to `loop_latest = duration − fade − 0.5·speed`, where `fade = crossfade_secs·speed` if crossfade is on and `duration > 2·fade` (`:73-102`); refuses if that would make it too short; if already past the end, jumps back now.
- `loop_start_at` also seeks to the new start (`:66-71`).
- Runtime `keep_looping` each frame (`src/ui/mod.rs:1974`): skip while resuming, buffering, paused, or within 500 ms of its own seek; at `position_smooth >= end` → `seek_to(start)`; else schedule a repaint at `(end − pos)/speed + 2 ms` (`:114-138`). Any loop action clears the staged next track (`AudioCmd::ClearNext`) (`src/ui/actions.rs:262-272`). **This is playback logic, not UI — belongs in the core/audio service on Android (must work with screen off).**
- **UI: right-click menu on every seek bar** (`loop_menu`, `:148-175`): stores the clicked time `t` (else current pos); popup width 190 with "Loop start here" (REPEAT icon) → `Action::LoopStart(t)`, "Loop end here" (REPEAT) → `Action::LoopEnd(t)`, and when looping "Stop loop" (X) → `Action::LoopClear`. Hidden for jam guests and unknown durations. Phone: long-press on the seek bar.
- **Paint** (`paint_loop`, `:180-199`): while it loops: part before `min(x(start), x(pos))` dimmed `shade(0.55)`; band start→end `mark` α 0.35; end tick. Always a start tick. Tick: 2 pt wide × `(line.h + 8)` tall, `mark` α 0.9, radius 1, 1-pt outside stroke `shade(0.35)`. `mark` = white on NP/cover bars, `theme::text()` on mini bars.

---

### 3.11 Animated covers (canvas) and backdrop extras

- Enabled by `app.animated_covers` (Settings › Appearance › Animated covers) (`np:1998-2001`).
- Request: when the cover for track id has no `CoverClip`, create one at the drawn pixel size and send `Req::Canvas(track)` (`np:2002-2005`, `src/backend.rs:125,1741`). Backend: `canvas::find` — Apple Music catalogue search (title/artist/album matching, compilation filter), album fallback, cached in `animated_covers2.json` (found 30 days, miss 3 days, ≤3000 entries) (`src/canvas.rs:176-290`).
- `Resp::Canvas { video_id, clip }` → `c.url = clip; c.player = Loop::start(url, http, c.px)` (`src/ui/responses.rs:248-253`). Rendition = smallest H.264 variant ≥ cover px (`src/canvas.rs:342-346`).
- Playback: `Loop::take_due(now, playing)` — own clock, advances only while music plays; first frame starts the clock; >0.25 s behind → jump (`src/video.rs:829-847`); 3 frames buffered (`:775`).
- Fade-in: `shown = clamp((now − first_frame_at)/secs(0.32), 0, 1)`; drawn over the still cover with tint white·shown (`np:2048,1315-1317`).
- First frame recolours the app (accent/background) from the clip (`art::from_cover_frame`, softened), crossfading (`np:2032-2060`, `src/ui/mod.rs:1884-1892`).
- Resize: if the drawn px differs by more than 0.8..1.25× and stays within 10% for 0.5 s → restart the loop at the new size (`np:2009-2027`).
- Dropped (colours restored) when NP closes (`np:32`, `src/ui/mod.rs:1896-1900`).
- **Visualizer** (Settings › Appearance › Visualizer; playing, no video) (`np:239-261`): one bar per spectrum band along the content bottom; gap 4; width `(w − 4·(n+1))/n`; height `max(v·0.22·h, 2)`; radius `min(w,6)/2`; accent α 0.35; 30 fps.
- **Backdrop** (`np:124-245`): the background shader, layers, fullbleed cover, scrim, overlays and auto-dim are covered in §6.20. NP-specific bits: fullbleed cover crossfades between songs with `ease_in_out((now − at − crossfade_delay)/crossfade_secs)` (`np:804-826`); reCover side-by-side mask (cover square of the window height, faded to transparent between `fade[0]..fade[1]` of its width) (`np:288-311`).

---

### 3.12 Related panel (`src/ui/related.rs`)

- Data: `Req::Related { video_id, generation, epoch }` (`related.rs:42-48`, `src/backend.rs:104,1598-1606`) for **the heard track** (`playing_id`), sent when the panel is drawn and the video differs (`:67-72`). `Resp::Related { generation, epoch, shelves: Option<Vec<Shelf>> }` → `on_page` (`src/ui/responses.rs:448-450`): ignored if generation/epoch stale; `None` → Failed; empty → Empty; else Ready (`:50-63`). Account change (epoch) resets state (`:36-40`).
- States (`:73-134`):
  - Loading: label "player-loading-related" text_dim; repaint every 100 ms.
  - Empty: "player-no-related".
  - Failed: "player-related-load-failed", 6 gap, chip "ui-try-again" → re-request (new generation).
  - Ready: vertical ScrollArea (`id_salt ("np-related", video)`), for each shelf:
    - `Songs` shelf: tracks filtered by `Rows::shows` (hidden explicit etc.); skip if empty; `widgets::shelf_header(title, strapline)`; each `widgets::track_row` (full row UI incl. its own actions); row click → `Action::Open(Target::Song(t))` (plays it); 16 gap after.
    - `Cards` shelf: songs filtered the same way; header; **horizontal** ScrollArea of `widgets::card(…, width CARD = 148, liked?)`, item spacing 14, +4 under; 16 gap after.
    - 12 at the end.
- No paging, no sort. Shelf titles via `pages::browse_label`.

---

### 3.13 Comments panel (`src/ui/comments.rs`)

**Visibility**: only with Settings › Playback › Show comments (`np:487-490`). Requests are lazy: only when the panel is drawn for a new heard video (`comments.rs:351-355`).

**Backend**
- `Req::Comments { video_id }` → response arrives as `Resp::CommentsPage { token: "video:<id>", page }` (`src/backend.rs:1591-1596`); `page.commentsOff == true` → Off.
- `Req::CommentsPage { token }` → `Resp::CommentsPage { token, page }` (`:1616-1621`) for "show more", replies, and sort switches.
- `Req::CommentAction { endpoint, body, tag }` → `Resp::CommentsPage { token: tag, page }` (`:1608-1614`). Endpoints: `comment/create_comment` (body `{createCommentParams, commentText}`, tag `posted`), `comment/create_comment_reply` (`{createReplyParams, commentText}`, tag `replied:<threadId>`), `comment/perform_comment_action` (`{actions:[action]}`, tag `like:<id>:<0|1>`) (`comments.rs:408-437`).
- All dispatched to `comments::on_page(tag, page)` (`src/ui/responses.rs:447`, `comments.rs:243-328`). **The innertube JSON parsing (entities via `frameworkUpdates.entityBatchUpdate.mutations`, `commentThreadRenderer`, `continuationItemRenderer`, sort menu tokens) lives in this UI file (`comments.rs:97-224`) and the state is a global static (`:95`) — move to the Rust core and expose typed results over FFI.**

**Model**: `Comment { id, author, avatar, published, text, likes, likes_liked, replies, creator, hearted, liked, replies_token, reply_params, like_action, unlike_action, mention }` (`:23-47`); `Node = Comment(c, depth) | More { token, label, depth }` (`:49-54`). Load = Loading | Ready | Off | Failed (`:56-64`).

**States**
- Loading: "comment-loading" text_dim, repaint 100 ms.
- Off: "comment-disabled".
- Failed: "comment-load-failed" + link "ui-try-again" → reload.
- Ready (`list`, `:444-492`):
  - Header row: count text (e.g. "1,234 Comments") semibold 15; right-aligned chips **Top** / **Newest** (only when both sort tokens exist). Switching: `Req::CommentsPage{token}`; while fetching, list area shows "comment-loading"; result replaces the list; failure → note "comment-sort-failed" (`:388-397,257-264`). 10 gap.
  - Vertical ScrollArea (`id_salt (video, newest)`), contents: composer, then rows; "comment-empty" if none; 24 bottom.

**Paging**: explicit "Show more" rows only (no infinite scroll). A `More` row (`more_row`, `:733-749`): x = left + 44·min(depth,2) + pad; pending → "comment-loading" / "comment-loading-replies" text; failed → link "comment-retry"; else link with chevron-down: YouTube's own label or "comment-more" / "comment-more-replies". Row allocates 200×34. The fetched page replaces that `More` node in place (`:307-327`); replies get leading @mentions detected against known authors (`mark_mentions`, `:190-202`).

**Replies**: top-level comment with `replies_token` and replyCount ≠ "0" shows a toggle link at `ty + 30`: "▾ N replies" (`comment-reply-count`) / "▴ Hide replies" (`comment-hide-replies`) (`:644-656`). Opening inserts a placeholder `More` (depth 1) and fetches (`:233-239`); closed threads keep their loaded replies. Reply-of-reply nodes render at depth 2 (indent capped at 2 levels).

**Composer** (`:526-567`): avatar circle r=16 at (left+pad, top+4), `glass(0.14)`, account picture when signed in; x = avatar.right + 12.
- Signed out: "comment-sign-in" regular 14 + primary pill "nav-sign-in" → `app.start_sign_in`.
- Signed in with `createCommentParams`: rounded field 40 tall (radius h/2, `glass(0.10+0.04k)`, stroke `glass(0.10+0.30k)`, focus anim written 0.15, text regular 14, hint "comment-new" faint, 16 inner padding) (`field`, `:495-514`). When focused or non-empty: pills row (8 gap, right-aligned, 38 tall): Cancel (clears draft), **Comment** primary (enabled when non-blank and not sending).
- Signed in without params: "comment-compose-disabled" text_dim.
- Status note (`st.note`) regular 12.5 dim under it: "comment-posting", "comment-posted", "comment-post-failed", "comment-posting-reply", "comment-reply-posted", "comment-reply-failed", "comment-like-failed", "comment-sign-in-like", "comment-like-unavailable", "comment-unavailable", "comment-replies-unavailable", "comment-sort-failed".
- Posted comment is spliced at the top of root (reply: top of its thread, thread opened) (`:273-305`).

**Comment row** (`comment_row`, `:570-660`):
- `pad = max(row_look.pad, 8)`; indent `44·min(depth,2)`; avatar 32 (top-level) / 24 (reply), circle `glass(0.12)` then image.
- Text x = avatar.right + 12; width `max(right − pad − x, 60)`.
- Line 1 at `top + pad`: author semibold 13 (≤70% width); **creator** → author on a pill (height 20, radius 10, fill text_dim, black text, pad 6); then published time regular 12 dim at +6.
- Body at `y + 22`: regular 14, line height 20, wrap, **max 6 rows**; a leading @mention in semibold.
- Toolbar at `ty = y + 22 + body.h + 8`: like button (hit from x−4 to x+22+count+8, height 26): thumbs-up glyph `\u{e18a}` 15 at (x+8, ty+9) — filled (custom 3-polygon fill, `:664-680`) when liked; count regular 12.5 (`likes_liked` when liked); color text when liked else lerp(dim→text, hover 0.15). Hearted by creator → heart 14 in accent. Then "Reply" link.
- Row height `pad + 18 + 4 + body.h + 8 + 18 + (30 if replies toggle) + pad`. Hover fill `glass(row.hover·hk)` (anim written 0.15), radius `row.radius`; separator hline `glass(row.separator)` above rows after the first.
- **Like**: optimistic (`st.liked[id] = on`), `Req::CommentAction(perform_comment_action)`; failure reverts + note. Signed out → note "comment-sign-in-like" (`:429-437,265-271`).
- **Reply**: opens an inline `reply_box` under that comment (one at a time); replying to a reply pre-fills "@author " (`:640-643,398-403`). Reply box (`:702-730`): signed in → field 38 tall ("comment-new-reply") + pills Cancel / **Reply** (enabled when non-blank, not sending); signed out → "comment-sign-in-reply" + Cancel / Sign in.
- `link()` (`:683-697`): semibold 12.5 text, optional 14-pt glyph (+20 width), hit padded 6×4, hover pill `glass(0.10·k)` radius h/2.

---

### 3.14 Mini player (`src/ui/mini.rs`) — modes

**What it is**: the *same window* shrunk, three styles (`mini:1-16`):
1. **Strip** (default): `SIZE = 400×112`, width resizable 330..720, height fixed (`mini:31-33`).
2. **Pill** (experimental, opt-in, Windows+OpenGL only; transparent window clipped to a shape): saved in `data_dir/mini_style` = "pill"|"strip" (`mini:248-272`).
3. **Picture in picture** (video): used automatically when entering mini with NP open and a video showing (`src/ui/actions.rs:814-816`); `VIDEO_SIZE 480×270`, min 240×135, max 1280×720, keeps the video's aspect (`mini:65-88`).

**Enter/leave**: `Ctrl+M` (`src/ui/actions.rs:657,696-698`), player-bar button (shell), palette, video stage PiP buttons → `Action::Mini(on)` → `mini.request(on)` → `set_mini` (leaves full screen first; settles pending unlikes) → `Mini::toggle` (`src/ui/actions.rs:484,801-817`, `mini:868-890`). Expand button, double-click on the background, card menu items, or "playing from" link → `Action::Mini(false)`.

**Window mechanics (desktop-only, do not port)**: per-mode saved places (`mini_window`, `mini_pill_window`, `mini_video_window` JSON with physical px, scale, zoom) (`mini:302-313,345-398,763-777`); first place bottom-right of the work area with `MARGIN = 16` (`mini:39,403-409`); switch state machine Unmaximize → Resize → (Rescale) → Settle with timeouts 0.5/0.6/0.4 s and a "Blank" layout while the window resizes (`mini:450-479,899-985,1073-1177`); always-on-top `PINNED_BY_DEFAULT = true`, re-asserted after Show Desktop via a Win32 subclass (`mini:35,98-233`); PiP aspect enforcement on WM_SIZING and `SNAP_AFTER = 0.3` s elsewhere (`mini:74,640-689`); pill window region clipping (`mini:287-294,692-706`); card window growth/lift (`mini:708-761`); full-window size repair (`mini:995-1071`). Close `×` acts like the full window's close (quit / tray) (`mini:37,2482-2487`).

**Layout fade**: after a switch, a full-window overlay of the base colour (black for PiP) fades out over `secs(0.18)` with `1 − ease_out(t)` (`mini:853-864`, `src/ui/mod.rs:2239,2257,2499`).

**Persisted settings** (`mini:580-634,763-777`): `mini_pinned` (default "1"), `mini_lyrics` (default off), `mini_lyrics_autohide` (default on), `mini_cover_bg` (default on), `mini_pill_extended` (default off), `mini_cover_blur` 0..10 (default 3), `mini_cover_opacity` 0..100 (default 69).

#### 3.14.1 Strip (`strip`, `mini:1182-1342`)
- Background `theme::panel(0.18)` over the shell background; whole strip drags the window; **double-click → full window** (`mini:1186-1189`).
- Cover: `pad = 12`; square side `h − 2·12 − 4` (= 84 at 112), radius `thumb_radius + 1`; no track → `glass_panel(0.08)` + MUSIC 28 faint. Wheel over cover = volume.
- Text: `x0 = art.right + 12`, `x1 = r.right − 10`. Title semibold 14.5 at `art.top + 1` (explicit badge, tooltip full title); artists (comma-joined) regular 12.5 text_dim at `art.top + 22`. Nothing playing → "player-nothing-playing".
- Top-right buttons (revealed while pointer is on the strip or one has focus, `anim_bool("mini-btns", 0.15)`): backdrop pill from `right − 6 − 30·count − 2` to `right − 2`, `top+2..top+38`, radius 9, colour = base colour lerped 55% to black (white in light) × reveal. Buttons 28×28 at `top+6`, stepping 30 leftward from `right−6`: **close** (only with the app's custom title bar; hover fill `#C42B1C`), **full window** MAXIMIZE_2 ("Ctrl+M"), **pin** PIN/PIN_OFF (on = text colour). Hover fill `glass(0.10|0.16 pressed)·h`, radius 6; icon 14 (13 pressed); focus ring 1.5. A click counts only once `reveal > 0.5` or focused (`mini:1219-1263`).
- Transport row centred under the text: `cy = art.bottom − 17`; `gap = 36` with dislike button (rating setting) else 44; `cx = (x0+x1)/2 (+ gap/2 with dislike)`. Positions: like `cx − gap·(3|2)`, dislike `cx − 2·gap`, previous `cx − gap`, play `cx`, next `cx + gap`, volume `cx + 2·gap` (`mini:1265-1339`).
  - prev/next: `icon_button` 18 in 34×34.
  - play: 36 hit, filled circle r `18·scale` (white; text colour in light theme), `scale = 0.92` pressed, `1 + 0.05·hover` (anim written 0.15); glyph via `play_glyph` k=1.
  - like: 32 hit, hover disc r16 `glass(0.1·h)`; heart size `17·(1 + 0.25·sin(π·pop))`, `pop = anim_bool(liked, 0.3)`; outline colour lerp dim→text (hover) → RED (pop); hold-to-unlike gesture via `ratings::like_gesture` (`unlike_hint`). Applies to the **heard** track.
  - dislike: `ratings::player_button` 34×34, icon 17.
  - volume: 32 hit, disc r16 hover; VOLUME_X/1/2 at 17; tooltip "NN%"; click → mute toggle (stash; restore default 0.6); wheel over it ±5%/notch.
- Bottom seek line (§3.14.4).

`play_glyph(c, k)` (`mini:1345-1357`): `morph = anim_bool("mini-play-morph", playing||buffering, 0.18)`. Buffering: spinner = 20-point polyline arc, angle `a = now·6` rad/s, points every 0.22 rad, radius `7k`, stroke 2, 30 fps. Else morph > 0.5 → pause bars size `6.5k·max(2m−1, 0.4)`; else play triangle `7k·max(1−2m, 0.4)` (a shrink-to-40%-then-swap morph).

#### 3.14.2 Pill (`pill`, `mini:1362-1508`; `pill_row`, `mini:1518-1650`)
Constants (`mini:47-64`): `PILL_REST = 216`, `PILL_OPEN = 290 + 26 (card button, Windows) = 316`, `PILL_HEIGHT = 56`, `CARD_SIZE = 316×252`, `CARD_RADIUS = 22`, `HEADER_H = 46`, `PILL_WINDOW = 318×58`, `CARD_WINDOW = 318×254`, `CARD_TRAVEL = 196`.
- Pill rect anchored to the window's **right edge** (grows leftward), 1-pt inset (`mini:277-280`).
- `active = hovered || focused || card_on`. `open = anim_bool("pill-open", active || toast || (lyrics && pill_extended) || credit_due, 0.18)` → width `lerp(216, 316, open)`; `reveal = anim_bool("pill-buttons", active, 0.18)` (`mini:1406-1420`).
- Card grow: `grow = anim_bool("pill-card", card_on && window ready, 0.3)`; rect lerps pill→card, radius `lerp(28, 22, grow)` (`mini:1395,1421-1424`). Pill contents fade `1 − 2·grow` for grow<0.5, card contents `2·grow − 1` after (`mini:1500-1507`). Inputs disabled until settled: grow ≥ 0.99 and 0.5 s after the card was asked (double-click guard) (`mini:1426-1438`).
- Background `shell::base_color`; 1-pt inside stroke `glass(0.18)` (`mini:1444,1490`). Drag moves the window; **double-click → full window**. `Esc` closes the card.
- **Pill row** (also reused as the capsule at the bottom of the card's lyrics view):
  - Progress ring around the cover: centre `(left + 27, cy)`, r 18.5, stroke 2: track `glass(0.2)`, progress arc in accent from 12 o'clock clockwise, `ceil(frac·64)` segments (min 2). Cover 32×32 radius 16 (circle) inside. Wheel = volume.
  - Text: `x0 = c.x + 30`; width `right − 14 − (126 + shift + extra)·reveal − x0` (shift = 26 Windows, extra = 26 collapsed). Title semibold 13 at `cy − 17`, artists regular 11.5 dim at `cy + 2`. A toast replaces both (semibold 13) while not active (`mini:1408,1575-1577`).
  - Buttons (centre x = `right − dx`), hit 24 (28 in card), hover disc r13 `glass(0.12)`, icons 16 (close 13), colour dim/text/accent(lyrics on) × reveal; clickable when `reveal > 0.5`. Collapsed (Windows): previous 165, **play 132**, next 99, lyrics mic 73, card chevron 47, close 21. Collapsed (other OS, no card): 139/106/73, mic 47, close 21. In card: 139/106/73, card 47 ("Less"), close 21 (`mini:1597-1649`). Play: filled circle r15 white (text in light), glyph k=0.82. Card chevron points up if the card will open upward ("More"), down otherwise.
  - **Pill lyrics line** (mini lyrics on, pointer away, a line has started): Lucid theme's karaoke look at 13 pt, one line, anchor 0.5, black ink in light mode; area from `right − (316 if extended else 216) + 57` to `right − 14`; slides up from +18 while title/artists slide up −18 and fade (`pill-lyrics` anim written 0.22); band height `animate_value(active_h + 12, 0.2)` (`mini:1557-1573,1703-1790`).
  - **Unison credit turn** (`credit_due`, `mini:1668-1681`): after the last sung line, or `CREDIT_SECS = 6` s (×speed) before the song's end / crossfade start, whichever first; replaces title with the two credit links (semibold 13 / regular 11.5, underline on hover, open URL) (`mini:43,1582-1586,1684-1699`).
- **Card body** (`card_body`, `mini:1899-2178`) — `l = left + 18`, `rt = right − 18`:
  - Header (opacity `chrome`): `head = top + 30 − (1 − chrome)·46`. Buttons (icon_button in `size+16` box) at `rt − 8` "Less" chevron 16, `rt − 42` full window 14, `rt − 76` pin 14 (active when pinned), `rt − 110` lyrics mic 14 (active when on), `rt − 144` ⋮ menu 14 (fades in on hover, anim 0.15). Left text width `rt − 168 − l`: "Playing from" label regular 11 faint at `head − 16` + source name semibold 13 at `head − 1` (underline on hover; click → full window + open that page; Liked Music → Library › Songs) or "Now playing" semibold 13 dim at `head − 8`. A toast cross-fades over it (anim 0.2, rises 4 pt).
  - **Player mode** (lyrics off): cover 68×68 at `(l, top + 60)`, radius `thumb_radius + 4`; **click cover = play/pause**; wheel = volume. Title semibold 15 at `art.top + 6`, artists regular 12.5 dim at `+27`, **album** regular 12 faint at `+45`; width `rt − (68|34) − x0`, `x0 = art.right + 14`. Like at `rt − 44` (or `rt − 8`), dislike at `rt − 8`. Seek bar `card_seek` at `y = top + 146` from l to rt (§3.14.5). Controls at `cy = top + 192`: shuffle `cx − 104` (16; accent dot r2 at +15 when on), previous `cx − 54` (20), play `cx` (44 hit, circle r `22·scale`, glyph k=1.15, focus ring), next `cx + 54` (20), repeat `cx + 104` (16; REPEAT_1 for one; dot when on). Volume row `vy = top + 232`: speaker at `l + 6` (16; click = mute), slider `l + 30 → rt`, 20 tall.
  - **Lyrics mode** (`mini.lyrics`): karaoke view of the theme's lyric style, centered, `soft: true`, black ink in light mode; area `l → right − 38`, from `lerp(top + 46, top + 12, 1 − chrome)` to `lerp(bar.top − 8, bottom − 12, 1 − chrome)`; band height = one active line (`active_h + 12`, default 96, anim 0.2) expanding to the whole area as chrome hides (`mini:1794-1895,2014-2021`). Clicking a line seeks + resumes. Bottom capsule = pill row in a bar `(left + 7, bottom − 68) → (right − 7, bottom − 12)`, fill `panel(0.4)`, stroke `glass(0.16)`, slides down `(1 − chrome)·72`. Right-edge volume zone (`right − 36 → right − 6`): wheel ±5%/notch, shows a "NN%" tag (regular 10 on `shade(0.75)`) + 3-pt vertical level in accent, lingering `secs(1.2)` after scrolling (`mini:2037-2063`).
  - **Auto-hide chrome** (lyrics mode, `lyrics_autohide`, not on touch screens, a line is showing): `chrome = anim_bool("mini-chrome", hovered || lingering(0.35 s) || toast || menu open, 0.32)` (`mini:1909-1933`).
  - **Cover background** (`cover_bg`, when `grow > 0.5`) (`mini:1445-1489`): blurred 64×64 cover art texture (from the app's art) cropped to the card aspect; sharp cover over it tinted gray 140 (224 light) × `(1 − blur/10)`; scrim `shade(0.3)` (white 0.5 light); then the base colour at `1 − opacity·fade` with `fade = 2·(grow − 0.5)`.
  - **⋮ menu** (`card_menu`, `mini:2191-2245`, width `MENU_W = 232`, aligned under the ⋮; right-click anywhere on the card opens it, except on the seek bar, `mini:2311-2318`): heard action icons; "Add to playlist" replaced by an in-menu searchable list (back row, search field 30 tall, list down to the card bottom − 22 (≥64), rows `max(row_px,30)` with 22-pt cover radius 4 at left+19 and label regular 14 at left+40; "nav-no-results" when empty; click → `app.add_to_playlist(id, [t], Duplicates::Ask)` and close) (`mini:2250-2307`); divider; "Go to album" (DISC_3), "Go to artist" (USER) → full window + open.

#### 3.14.3 Picture in picture (`video_pip`, `mini:2384-2479`)
- Black; video frame fitted (`video_frame` keeps decoding while PiP is up); else video placeholder 16:9; else (song after a video) the cover `h − 24` square; else MUSIC icon 32. Window takes the video's aspect (`video_shape`).
- Controls on hover/focus, `reveal = anim_bool(0.15)`: overlay `black α 110·reveal`; previous/next 44 hit at `centre ∓ gap`, `gap = clamp(0.16·w, 48, 84)`, icons 22 white; play 56 hit with white disc r26 and black glyph k=1.3; top-right 32-pt buttons at `(right − 22 − 36·i, top + 22)`: close (custom title bar only), full window, pin; icons 16; hover disc white `0.16·h·reveal`. Live when reveal > 0.5. Seek line faded with reveal. Drag = move window, double-click = full window. Resizable from all edges (`src/ui/mod.rs:2237`).

#### 3.14.4 Mini seek lines
- `seek_line` (strip & PiP, `mini:2495-2536`): hit = bottom 10 pt of the window; thickness `4 + 2h` (`h = anim_bool(hover||drag, 0.15)`), square ends; track `glass(0.2)`, fill accent; A-B loop with `text` mark; hover tooltip `fmt_running(at, total, time_left)` semibold 11.5 white on `shade(0.8)` (radius menu_radius), 13 above, x clamped inside; drag preview / release seeks; right-click loop menu.
- `card_seek` (`mini:2333-2379`): hit expanded (4, 9); thickness `4 + 2h`, rounded; track `glass(0.18)`, fill accent; knob r `6h` text colour; times regular 11 faint 7 below: elapsed left, end right (tap toggles elapsed/remaining, `widgets::time_toggle`; width reserved for the widest).

#### 3.14.5 Phone mapping for the mini player
- Strip / pill → **the collapsed bottom player** (§1 player bar) is the in-app equivalent; reuse the pill's **progress ring around a round cover** and its **one-line karaoke lyric** as an optional collapsed-player style.
- Card → **expanded media notification / lock screen** via Android `MediaSession` + `MediaStyle` notification (title, artist, album art, prev/play/next, like as a custom action, seek bar). Card lyrics mode has no system equivalent; optionally a lock-screen "lyrics" activity.
- PiP → **Android Picture-in-Picture** (`setAspectRatio` = video w/h within Android's 1:2.39..2.39:1 bounds), PiP actions prev/play/next via `RemoteAction`; entering on home-press while a video plays (`setAutoEnterEnabled`).
- Pin / always-on-top / window places / close button / Show-desktop handling / resizing → **drop**.
- Keep persisted toggles that still apply (lyrics in collapsed player, cover background blur/opacity for an expanded mini sheet if built).

---

### 3.15 `src/ui/vector.rs` — vector icons and shapes

A tiny SVG path rasterizer drawing white-alpha masks into cached textures, tinted at paint time.
- **Path parser** `flatten_paths` (`vector.rs:12-127`): commands M/m, L/l, H/h, V/v, C/c, S/s, Q/q, T/t, A/a, Z/z; implicit lineto after moveto; compact numbers (`1-1.5.5`). Cubic → 12 segments, quadratic → 10, arcs → SVG endpoint-to-centre conversion, step ≤0.2 rad, 2..40 segments (`:179-212`).
- **Stroke** `stroke_outline` (`:216-236`): each segment → quad of width w, each vertex → 16-gon (round caps/joins), all same winding.
- **Fill** `coverage` (`:239-273`): non-zero rule, 4 scanlines per pixel, horizontal span coverage → alpha.
- `rasterize(icon, px)` (`:276-292`): fits `view` (with `origin`) into `px`, centered, optional horizontal `flip`; output white with alpha.
- Texture cache: size rounded to even pixels, clamp 8..256 (heart 8..320), keyed by path pointer+len+px (`:401-414`).
- **Shapes provided**:
  - `paint(name)` — theme-supplied SVG icons (`preset.app.icons`), names from `name_of`: `home, explore, library, previous, next, up_next, lyrics` (`:417-429`), plus the switch's `song`/`video` (`np:1535`). Drawn at `size·1.1` from `widgets::icon_at` when the theme has icons (`src/ui/widgets.rs:416`).
  - `dislike(filled)` — Lucide thumbs-down: cuff `M17 14V2` + hand path (`:303-304`), outline stroke 2 in a 24 box, filled variant fills the hand (`:307-319`). Used by `ratings::player_button` (`src/ui/ratings.rs:443`).
  - `heart(filled)` — parametric heart `x = 16 sin³t`, `y = −(13 cos t − 5 cos 2t − 2 cos 3t − cos 4t) − 2.5`, 64 points, 34-unit box, texture `HEART_ROOM = 1.25`× the size, outline 1.7 pt × ppp; pixel-snapped to avoid blur (#505) (`:321-371`). Used by `widgets` heart (fill + outline, `src/ui/widgets.rs:438-440`).
  - `pencil` (Lucide, `:374-380`), `SLIDERS_HORIZONTAL` (player bar speed/effects, `:384`), `WIFI_OFF` (offline page, `:387`), and `lucide(d)` = any 24-unit Lucide path stroked 2 (`:390-399`).
- **Port**: Skia `Path.MakeFromSVGString` + `Paint` (stroke 2, round cap/join) renders all of these directly; keep the heart's parametric curve and 1.7-pt outline, and a pixel-aligned draw.

---

### 3.16 Interactions summary (Now playing + widgets)

| Input | Where | Effect | Ref |
|---|---|---|---|
| Click/tap | NP cover | Play/pause | `np:1356` |
| Click | Corner cover | Play/pause | `np:964-967` |
| Wheel | Any cover | Volume ±5%/notch | `volume_wheel.rs` |
| Click | Header chevron | Close NP (+ exit full screen) | `np:383-388` |
| Click | Chips | Select tab / active → Art | `np:487-513` |
| Click | ⛶ | Toggle full screen | `np:475-480` |
| Click | ⋯ | Options menu | `np:2399-2436` |
| Click/drag | Seek lines | Preview while dragging, seek on release | `np:1693-1705` |
| Right-click | Any seek bar | A-B loop menu | `ab_loop.rs:148-175` |
| Wheel / ←→ | Seek bar / global | ±5 s, settles 0.3 s | `seek_wheel.rs` |
| Click line | Synced lyrics | Seek to line | `np:2252-2256` |
| Right-click | Lyric line | Copy line/lyrics | `np:2341` |
| Scroll | Lyrics | Free scroll; Resume pill appears | `np:2267-2315` |
| Click | Video | Play/pause; double-click → video full screen | `np:1586-1592` |
| Click/dbl | Video full screen | Play/pause; double-click leaves | `np:1733-1741` |
| `Z` | Video full screen | Fill/fit | `np:1718-1720` |
| `F`/`F11` | NP open | Full screen (video's when a video shows) | `actions.rs:652,731-733,771-780` |
| `Esc` | — | Leave full screen, else close NP | `actions.rs:735-750` |
| `L` / `Q` | — | Lyrics / Up next toggles | `actions.rs:758-793` |
| `Ctrl+M` | — | Mini player toggle | `actions.rs:657,696-698` |
| `Ctrl+↑/↓` | — | Volume ±0.05 | `actions.rs:654-655,795-798` |
| `+` | — | Like/unlike heard song | `actions.rs:651,727-730` |
| Swipe down (touch) | NP sheet | Close NP | `np:96-98`, `bar_swipe.rs` |
| Pointer still 2.5 s | Full screen cover/video/header | Hide controls & cursor | `np:1079,1755,333` |

---

### 3.17 Backend requests and responses driving these screens

| Req | Sent from | Resp handler | Purpose |
|---|---|---|---|
| `Req::Canvas(Track)` (`src/backend.rs:125`) | `np:2004` | `Resp::Canvas{video_id, clip}` → `src/ui/responses.rs:248-253` | Animated cover HLS URL |
| `Req::VideoStream{video_id, max_height}` (`backend.rs:121`) | `np:2088`, `np:2072` | `Resp::VideoStream` → `responses.rs:233-247` | Music video stream |
| `Req::MusicVideo(Track)` | `src/ui/playback.rs:569` (via `np:357`) | (§9) | Song's music video for the switch |
| `Req::Related{video_id, generation, epoch}` (`backend.rs:104`) | `related.rs:47,71,85` | `Resp::Related` → `responses.rs:448-450` → `related.rs:50-63` | Related shelves |
| `Req::Comments{video_id}` (`backend.rs:102`) | `comments.rs:354,378` | `Resp::CommentsPage{token:"video:<id>"}` → `comments.rs:247-255` | First comments page |
| `Req::CommentsPage{token}` (`backend.rs:107`) | `comments.rs:229,395` | `Resp::CommentsPage` → `comments.rs:257-327` | More / replies / sort |
| `Req::CommentAction{endpoint, body, tag}` (`backend.rs:111`) | `comments.rs:413,423,434` | `Resp::CommentsPage{token: tag}` → `comments.rs:265-306` | Post, reply, like |
| (lyrics, likes, ratings, add to playlist, sleep, seek) | via `Action::*` | other sections | — |

All of `Comments*`, `Related`, `MusicVideo` are "quiet" background requests (no error banner) (`src/backend.rs:232`).

---

### 3.18 UI-layer state that is really app logic (move to core/service)

- **Comments**: JSON parsing of innertube responses, global static state, optimistic likes, pending/failed token sets (`comments.rs:95-328,347-441`).
- **Related**: generation/epoch staleness and account-switch reset (`related.rs:27-64`).
- **A-B loop**: whole model and `keep_looping` enforcement, crossfade-safe end, staged-next clearing (`ab_loop.rs:24-144`, `src/ui/actions.rs:262-272`) — must keep running in the background service.
- **Seek wheel**: target/hold-until-landed/settle logic (`seek_wheel.rs:32-301`) — the hold part is needed for touch seeks too.
- **Animated cover**: request lifecycle, resize restart, recolouring app accent/background from the clip's first frame (`np:1997-2061`, `src/ui/mod.rs:1884-1900`).
- **Video**: decoder lifecycle, quality switching, background-art sampling every 0.25 s, glow colours, black-bar detection (`np:2065-2142`).
- **Lyrics**: offset editing and per-song source choice persisted through `lyric_prefs`, `downloads::lyrics_picked` (`np:2502-2523`); lyrics-panel open/hold state machine incl. `center_after` wait (`np:533-617`); Unison credit timing `credit_due` (`mini:1668-1681`).
- **Sleep timer** choices and "song end" (`np:2452-2477`).
- **Mute stash** (restore volume default 0.6) (`mini:2321-2330`).
- **"Heard" track** substitution for likes/menus (song version standing in for a music video) (`np:363-365,2440-2449`, `mini:1296,2102,2203`).
- **Song/Video switch** visibility and `SongVideo` action (`np:343-362`, `src/ui/playback.rs:44-55,539-569`, `src/ui/actions.rs:249-257`).
- **Mini card "Add to playlist"** direct add with duplicate prompt (`mini:2278`).
- **Mini window placement/state machine** (desktop only; not ported).

---

### 3.19 Desktop-only parts and suggested phone mapping

| Desktop feature | Phone mapping |
|---|---|
| Hover-revealed header chips (`np:389-409`) | Always-visible chip/segmented row |
| Notch header (`np:415-454`) | Not applicable; normal header |
| Window drag from NP top / full-screen top double-click (`np:73-86`) | Drop |
| Full screen = OS window full screen | Landscape immersive mode (hide system bars); the cover player (§3.4) and video full screen (§3.8) become the landscape players |
| Pointer-still auto-hide + cursor hiding (2.5 s) | No-touch 2.5 s auto-hide; tap toggles |
| Cover hover dim + play disc | Brief tap feedback |
| Mouse wheel volume/seek, smooth scrolling (§3.9) | Drop; native scroll physics; hardware volume keys drive app volume via MediaSession |
| Right-click A-B loop menu | Long-press on seek bar |
| Right-click lyric copy menu | Long-press on lyric line |
| Keyboard shortcuts (§3.16) | Optional for hardware keyboards |
| Mini strip / pill / card | Collapsed bottom player + MediaSession notification/lock screen (§3.14.5) |
| PiP window, always on top, places | Android PiP |
| Tooltips (`on_hover_text`) | Long-press tooltips or accessibility labels only |
| Swipe up/down (`bar_swipe.rs`) | **Keep exactly** (40 pt, 1.5 steepness, 1 s) — consider a draggable sheet that follows the finger, snapping with the same 0.273 s ease-out |

---

## 4. Settings

> All paths are relative to the repo root; "pages.rs" = src/ui/pages.rs, "mod.rs" = src/ui/mod.rs.

Notation used below:
- **Key** is the eframe storage key, read in `App::new` (`get(..)`, mod.rs:1045 onward) and written in `App::save` (mod.rs:2553 onward). A bool is stored as `"1"`/`"0"` (mod.rs:2566). "default ON" means `get(k).is_none_or(|v| v == "1")`, "default OFF" means `is_some_and(|v| v == "1")`.
- **File** means a plain file in the data dir, not eframe storage. These values usually only take effect after a restart.
- **Animations**: `theme::anim_bool(ctx,id,on,secs)` runs a 0→1 tween over `secs × speed() × fade()`. `speed() = 0.65 / anim_speed` (theme.rs:827, 853), `fade()` is the theme's fade factor (default 1, theme.rs:61), and the curve is ease‑out‑cubic `1-(1-t)^3` (theme.rs:815), or ease‑out‑back (C=1.70158) when the theme sets `controls.spring` (theme.rs:917-925; default false, preset.rs:1590). `anim_bool_linear` is the same without easing (theme.rs:891). `anim_bool_soft` uses ease‑in‑out‑cubic (theme.rs:820, 896). With the default animation speed, a written "0.12 s" really lasts 0.078 s.
- **Colors**: `glass(a)` is white at alpha a (black in light mode), multiplied by the theme's glass scale, which never goes below 1 (theme.rs:385). `glass_panel(a)` is the same but follows the theme's scale all the way down (theme.rs:391). `shade(a)` is black at a (theme.rs:751). `text()`, `text_dim()` and `text_faint()` are the main, secondary and faint text colors (theme.rs:41, 414, 87). The fallback accent is `RED = #FF3048` (theme.rs:20). Controls read the live accent from ctx temp data `"accent"`.
- **Corners**: `corner(px)` scales px by `menu_radius/14` (theme.rs:740). The default theme `ytm-rs` has `panel_radius: 14` (assets/themes/presets/ytm-rs.json:23) and no menu_radius, so `menu_radius = max(14,12) = 14`, `corner(px) = px`, and `menu_item_radius = 14 - MENU_INSET 6 = 8` (theme.rs:721-731).
- **Fonts**: `regular/semibold/bold(size)` (theme.rs:930/945/964).

### 4.1 How Settings opens

- Settings is not a page you navigate to. It is a sheet over the current page, and the page underneath keeps its place. `go(Page::Settings)` sets `settings_open = true`, clears `settings_query` and returns (mod.rs:1566-1570). Going to any other page sets `settings_open = false` (mod.rs:1572).
- Entry points:
  - The sidebar Settings row (shell.rs:630-633). While the sheet is open, the sidebar does not mark the page underneath as selected.
  - The account avatar and "Sign in" open the **Account** tab directly with `settings_page = true` (shell.rs:745-747, 1416-1418).
  - Command palette `Command::Setting(tab, name)` opens the given tab. If `name` is a row rather than the tab, `settings_query = name`, which jumps straight into a search (palette.rs:463-471).
  - The backup-stream prompt's "Settings" button opens Advanced with `reveal_backup_setting = true` (dialogs.rs:395-400). That scrolls to the "Backup stream" toggle and pulses it (see Network).
  - Transfer's breadcrumb opens Connections (transfer.rs:140).
- Back/Esc while the sheet is open closes it (`nav_back`, mod.rs:1593-1594). Opening Now playing also closes it (mod.rs:2468-2469).
- The sheet is drawn over the pages but above the player bar region. `region = screen minus the player bar height` (0 in full screen), so the player bar stays usable (mod.rs:2471-2472).
- `settings_sheet` (pages.rs:2095-2167):
  - Fade: `e = anim_bool_linear("settings-sheet", open, 0.16)`, linear on purpose so it doesn't hang on the way out (pages.rs:2096-2097). When `e ≤ 0.001` it returns and resets `settings_page = false`, so the next open on a narrow window starts at the category list (pages.rs:2098-2101).
  - Slide: the sheet is offset down by `(1 − ease_out(e)) × 14 px`, so it rises 14 px as it fades in (pages.rs:2114).
  - Scrim: `region` is filled with `shade(0.45 × e)`, and a click on the scrim closes Settings (pages.rs:2120-2121, 2162-2164). Clicks on the sheet itself are swallowed (pages.rs:2130). After the scrim, everything is multiplied by opacity `e` (pages.rs:2123).
  - Top inset: 44 px with the custom title bar or on macOS, else 16 px (pages.rs:2107). **Android:** use the status-bar inset instead.
  - Surface: `notes::surface()` (notes.rs:239-250) made opaque (alpha dropped, pages.rs:2125-2127). That is the theme menu color (dark default `rgb(28,28,28)`; light `surface_fill rgb(252,251,253)`), a 1 px rule stroke, `corner_radius = menu_radius` (14), and shadow `offset [0,24] blur 70 color shade(0.55)`. Narrow mode keeps only the top corners rounded and has no shadow (pages.rs:2126, 2128).
- Sizes (pages.rs:2084-2091):
  - `SETTINGS_NARROW = 860` (region width below this → narrow layout)
  - `SETTINGS_MAX = 1180×860`
  - `SETTINGS_NAV = 236` (side nav width)
  - `SETTINGS_HEAD = 56` (header height)
  - `SETTINGS_COLUMN = 760` (max content column)
  - `SETTINGS_SEARCH_H = 34`
- **Wide layout** (pages.rs:2148-2161):
  - Sheet = region inset 32 px left/right and 20 px at the bottom, centered and clamped to 1180×860 (pages.rs:2110-2112).
  - The left nav column is 236 px wide, filled `glass(0.03)` with only the left corners rounded. It has a 1 px `glass(0.07)` vertical line on its right edge.
  - Inside the nav (inset 12 h / 14 v): the search box, 6 px gap, then the nav list.
  - The main area has a 56 px header, a 1 px `glass(0.07)` hline, then the body.
- **Narrow layout** (pages.rs:2132-2147). **This is the Android layout**, since phone widths are always below 860.
  - The sheet fills the region from `top` down.
  - Header 56 px plus a 1 px hline.
  - If `settings_page && !filtering`, the body shows the chosen category.
  - Otherwise: the search box (inset 16 h / 12 v), then 6 px gap, then either the search results (when filtering) or the nav list with chevrons (inset 10 h).

#### Header (`settings_header`, pages.rs:2171-2200)

- Row inset: 10 px narrow, 24 px wide. Items are vertically centered.
- Wide: "Settings" `regular 14.5 text_dim`, a chevron-right glyph 14 px `text_faint` centered 11 px after the cursor, 22 px space, then the page name `semibold 14.5 text`.
- Narrow, on a category page:
  - Back `icon_button(CHEVRON_LEFT, 18)`. The hit area is size+16 = 34 px circle, with hover fill `glass(0.10h)` (widgets.rs:513-527). It sets `settings_page = false`.
  - Then the page name `bold 17`.
- Narrow, on the list: 6 px space, then "Settings" `bold 19`.
- Page name is `settings-search-results` ("Search results") while filtering, else the tab label.
- Right side, right-to-left:
  - Close `icon_button(X, 16)`, which sets `settings_open = false`.
  - If `restart_reasons` is non-empty: 6 px gap, then a **primary pill** "Restart to apply" (`settings-restart-to-apply`). Its hover tooltip is the reasons joined by blank lines. A click calls `app.restart()`, which sets `restart_app` and quits (integrations.rs:420-423).

#### Restart-needed reasons (`restart_reasons`, pages.rs:2203-2241)

Each pushes its own `*-restart-desc` string:

| Condition | String id | Android |
|---|---|---|
| Chosen language ≠ running language | `settings-language-restart-desc` | keep (or apply live) |
| `close_to_tray && wayland_window()` | `settings-close-to-tray-restart-desc` | drop |
| Linux title-bar choice ≠ active | `settings-title-bar-restart-desc` | drop |
| `wgpu_renderer` ≠ active renderer | `settings-renderer-restart-desc` | drop |
| Windows: `disable_rtss` ≠ active | `settings-rtss-restart-desc` | drop |
| Wayland: `mini_x11` == wayland_window && !close_to_tray | `settings-keep-on-top-wayland-restart-desc` | drop |
| OpenGL && pill mini saved ≠ active | `settings-pill-mini-player-restart-desc` | drop |
| OpenGL && backdrop supported && saved ≠ active | `settings-window-material-restart-desc` | drop |
| `proxy_saved` ≠ active proxy | `settings-proxy-restart-desc` | keep (restart the Rust core/HTTP client) |

#### Category list / nav (`settings_nav` + `settings_nav_row`, pages.rs:2382-2423)

- The list is a vertical scroll area with item spacing y = 2.
- Each group starts with a heading row: 24 px high for the first group, 34 px for the others. The text is `semibold 12 text_faint` at x+10, bottom-aligned 7 px above the row bottom.
- Rows:
  - Height 32 (wide) or **44 with chevrons** (narrow/Android).
  - Hover/selected fill `glass(0.05h + 0.09s)` with `corner(8)`. Hover anim 0.12 s, selected anim 0.15 s.
  - Icon: 16 px centered at x+20. Its color is lerp(`text_dim`→`text`, max(h,s)), then lerp to the accent by s.
  - Label: `semibold 13.5` at x+40. It is elided with "…" when longer than `width − 40 − (32 chevron | 10)`, and the full label shows on hover.
  - Chevron-right: 15 px `text_faint` centered at right−16 (narrow only).
  - Selected state only applies when there are no chevrons and no search is running.
  - 10 px bottom space.
- Clicking a row calls `settings_open(tab)`: sets the tab, clears the query, and sets `settings_page = true` (pages.rs:2327-2331).
- Groups and their order (pages.rs:1933-1941). The icon is a glyph from the icon font or a Lucide 0.460 path (pages.rs:1895-1907, 1967-1989).

| Group (`tr!`) | Tab | Label id | Icon |
|---|---|---|---|
| Listening `settings-group-listening` | Playback | `settings-playback` | glyph PLAY |
| | Sound | `settings-sound` | glyph VOLUME_2 |
| | Equalizer | `settings-equalizer` | Lucide SLIDERS |
| | Lyrics | `settings-lyrics` | glyph MIC_VOCAL |
| | Videos | `settings-music-videos` | Lucide CLAPPERBOARD |
| | Content | `settings-content-and-ratings` | Lucide SHIELD |
| Look `settings-group-look` | Themes | `settings-themes` | Lucide PALETTE |
| | Appearance | `settings-appearance` | Lucide PAINTBRUSH |
| | Mini | `settings-mini-player` | glyph PICTURE_IN_PICTURE |
| | AppIcon | `settings-app-icon` | Lucide IMAGE |
| Accounts `settings-group-accounts` | Account (**default tab**, pages.rs:1877) | `settings-account` | glyph CIRCLE_USER |
| | Connections | `settings-connections` | glyph LINK |
| | Discord | literal "Discord" | Lucide GAMEPAD |
| App `settings-group-app` | General | `settings-general` | glyph SETTINGS |
| | Downloads | `settings-downloads` | glyph DOWNLOAD |
| | Shortcuts | `settings-keyboard-shortcuts` | Lucide KEYBOARD |
| | Advanced | `settings-advanced` | Lucide WRENCH |
| | About | `settings-about` | Lucide INFO |

What each tab draws (`settings_tab`, pages.rs:2333-2378):

| Tab | Sections |
|---|---|
| Playback | playback, then Speed and effects (tempo) |
| Sound | sound |
| Equalizer | equalizer |
| Lyrics | Lyrics, Lyrics timing, Lyrics sources |
| Videos | music videos |
| Content | Content, Song ratings |
| Themes | Colors, then the theme gallery |
| Appearance | appearance |
| Mini | mini player |
| AppIcon | app icon |
| Account | account |
| Connections | connections, then transfer Import |
| Discord | `presence::settings` |
| General | Language, Song info, Window |
| Downloads | downloads |
| Shortcuts | System-wide shortcuts (hotkeys.rs), then the in-window shortcuts list |
| Advanced | Advanced, Network, Storage |
| About | Updates, About, then the sign-off (not while filtering) |

#### Search box (`settings_search`, pages.rs:2425-2469)

- Full width × 34 px, fill `glass(0.07)`, `corner(9)`.
- Search icon 14 px `text_dim` at x+16.
- Text field from x+31 to right−32/34, inset 3 px vertically. Font `regular 13.5`, no frame, left-center aligned. Hint `settings-search-box` ("Search settings") in `text_faint`.
- With text: a 24 px clear "×" button centered at right−17. Hover circle r=12 `glass(0.10h)`, 0.15 s. The icon is 13 px, lerp `text_dim`→`text`. It clears the query and refocuses.
- Empty and unfocused: a keycap hint "/" in an 18×18 box with a 1 px `glass(0.16)` stroke, `corner(4)`, `semibold 11 text_faint`.
- `/` (when no text field has focus) or a click on the box focuses it. Esc on losing focus clears the query.
- **Android:** drop the "/" keycap. The hardware back button clears focus.

#### Search matching (pages.rs:1999-2082, 4811-4847)

- The query is lowercased and split on whitespace (pages.rs:2103).
- Every word must be found (AND) in the row text **or** in its section's name, using substring match (pages.rs:2030-2037).
- British/American spellings are unified both ways: `centred→centered`, `centre→center`, `colour→color` (pages.rs:2051-2053).
- Theme cards use `theme_match` (whole-word mode). A word of ≤4 ASCII alphanumerics must equal a token, or a token minus a trailing "s". The **last** word may be a prefix of a token, since it may be half typed. Longer words still use substring match (pages.rs:2042-2047). Theme text = `name + creators + blurb` (pages.rs:3198).
- Rows:
  - A `setting_row` matches on `title + " " + desc` (pages.rs:4862).
  - Shortcut rows match on `what + keys` (pages.rs:3888).
  - Lyrics sources match on note + provider names (pages.rs:3017-3018).
  - Equalizer bands match on the hidden words `settings-equalizer-search-words` (pages.rs:4490).
  - App icon tiles match on the note (pages.rs:3660).
  - The transfer card matches on title + intro (transfer.rs:1420).
- While filtering:
  - Every tab is drawn in `SettingsTab::ALL` order (pages.rs:2259-2263).
  - Each section is laid out in a child UI with a 60 px heading allowance. It takes space only if at least one row matched (pages.rs:4828-4846).
  - `divider()` does nothing. Instead `filter_show` draws a divider before every matched row after the first in its section (pages.rs:2066-2082, 4899-4904).
  - The heading's right-hand value becomes the **category name** of the match (`settings_value`, pages.rs:4792-4794), unless it equals the title.
  - Some parts are hidden in search: the Discord preview (presence.rs:57), release notes (pages.rs:3825), the sign-off (pages.rs:2373), the Downloads "sign in finish" note (pages.rs:2506), and the themes note (pages.rs:3203).
  - Zero matches: 96 px space, a centered 36×36 slot with a SEARCH icon 32 px `text_faint`, 14 px gap, then `settings-no-match` ("No settings match "{query}"") in `semibold 16 text_dim` (pages.rs:2264-2273).
- The body scroll area is keyed per tab, or shared while filtering (pages.rs:2246).

#### Body (`settings_body`, pages.rs:2245-2290)

- Column width = `clamp(w − 48, 0, 760)`. Side margin = `min((w − col)/2, 127)`. Bottom padding is 32 px.
- **Android:** use a 16 px gutter on a phone (col = w − 32). Desktop narrow gives 24.
- Fold glide (`settle_room`, pages.rs:2298-2324): when the page gets shorter while scrolled (for example Discord switched off), empty room is added under it so the content stays under the finger, then removed with ease‑in‑out over `secs(0.45)` (0.45 / anim_speed). Optional on Android; the native equivalent is a layout animation.

### 4.2 Shared controls (exact visuals)

| Control | Spec | Source |
|---|---|---|
| **Section heading** (`section_label`) | 30 px space, a 20 px row with the title `bold 17 text` at x+2 (vertically centered), an optional right value `semibold 13 text_dim` at right−2, then 10 px space. The tab's own first section, whose title equals the tab label, shows no heading and gets 24 px space instead (the header already names it). | pages.rs:4777-4789, 4816-4820 |
| **Section note** | `widgets::note(regular 13, text_dim)` under the heading, then 12 px space. It wraps. | pages.rs:4821-4824 |
| **Card** (`settings_frame`) | Fill `glass_panel(0.06)`, 1 px stroke `glass_panel(0.05)`, radius `panel_radius()` (theme value clamped 0..32; default theme 14), inner margin **20 h / 6 v**, full width. | pages.rs:4796-4809 |
| **Setting row** (`setting_row_response`) | Title `semibold 14.5 text`. Description `regular 12.5 text_dim`, up to 3 lines (+3 per explicit `\n`), 3 px below the title. Text width = `max(w − control_w − 20, 200)`. Row height = `max(text_h + 26, 58)`. Text block is vertically centered. The control is laid out right-to-left, vertically centered, in the area right of `text_w + 20`. Default `control_w = 210`. Slider rows use `SLIDER_W = 310`. A control wider than its room widens it next frame. Disabled rows (`add_enabled_ui(false)`) fade text to alpha 0.45. Long text gets a tooltip. RTL languages right-align the text. | pages.rs:4851-4897, 4985 |
| **Divider** | A full-width 1 px rect, `glass_panel(0.07)`. In a search it is drawn by `filter_show`. | pages.rs:4899-4909 |
| **Toggle** | Size from the theme's `toggle_look.size`, default **44×26**. Track radius = h/2. Track color lerp(off=`glass(0.16 + 0.06h)` → accent, t). Knob radius = `toggle_look.knob/2`, default **10** (20 px diameter); x moves from left+h/2 to right−h/2. Knob drop shadow is the same circle offset +1 y in `shade(0.25)`. Knob is white, or `gray(24)` when the accent's r+g+b > 620 (pale accent). Disabled: alpha 0.4. Theme variants: `outline` (off = transparent with a 1.5 px `text_dim` stroke or `off_outline [px, alpha]`, knob `text_dim` while t < 0.5) and `on_outline` (on = `shade(1)` fill and a 2 px white stroke). Anim: value 0.16 s, hover 0.12 s. A click anywhere on it flips the value. Accessibility role is checkbox. | pages.rs:4912-4949; preset.rs:1890-1900 |
| **Dropdown button** | Width varies (120/140/160/180/200/210/220), height **36**. Fill `glass(0.08 + 0.05h)` with `corner(10)`. Value `regular 14 text` at x+14, elided to `w − 44`. Chevron down (up while open) 15 px at right−18, lerp `text_dim`→`text` by h. h = hover or open, 0.12 s. | pages.rs:4708-4718 |
| **Dropdown popup** | `widgets::menu_popup` = egui popup frame filled with `menu_fill` (widgets.rs:1152-1155; theme.rs:127). `menu_body(width)` sets the width and item spacing y = 2 (widgets.rs:1180-1183). Long lists go in `dropdown_list(max_h)`, a vertical scroll with a 6 px scrollbar; rows shrink to leave a gutter while it overflows (pages.rs:4722-4735). The current item is scrolled to center when opened (language, lyrics look, font). | |
| **Option row** | Full width × **34**. Hover fill `glass(0.08h)` plus `glass(0.05)` when selected, radius `menu_item_radius()` (8). Label at x+12: `semibold 14` if selected, else `regular 14`, `text`. Optional leading icon 15 px `text_dim` at x+20, which pushes the label +26. Selected rows show a CHECK 15 px at right−16. Hover 0.12 s. | pages.rs:4738-4761 |
| **Pill button** (`widgets::pill`) | Height 38, radius 19. Width = text + 36 (+24 with a leading glyph). Label `semibold 14`. Non-primary: fill `glass(button_fill 0.10 + button_hover 0.08·h)`, text color `text`. Primary, dark mode: fill gray240 → white on hover, label gray12. Primary, light mode: `text` → black. Primary with theme `accent_primary`: accent fill, `on_fill` label. Shrinks `(1 − press_scale 0.9)·10 = 1 px` per side while pressed. Hover 0.15 s. | widgets.rs:563-603; preset.rs:1590 |
| **Stepper** (`percent_stepper` / `anim_speed_stepper` / timing offsets) | egui `Button("+")` min 28×26, the value label `semibold 13`, then `Button("−")` min 28×26. Order is right-to-left (row is RTL, so it reads − value + from left to right). Buttons disable at the bounds. Tooltips: more/less (for example Larger/Smaller). | pages.rs:3079-3105, 3004-3010 |
| **Step slider** (`step_slider_home`) | Right-to-left: value label (40 px wide slot, right-aligned, `semibold 13 text`), 6 px, hi-end label (`regular 12 text_dim`), track (width `clamp(avail − lo_label − 2·spacing, 60, 170)`), lo-end label. Height 26. Track = rect width−16 × **4 px**, radius 2, `glass(0.15)`. Fill (accent) runs from `fill_from` (or lo) to the knob. Knob radius **7 + h** (h = hover/drag, 0.12 s), white, with a `shade(0.25)` shadow offset +1 y. Click or drag sets `round((lo + t(hi−lo))/step)·step`. **Double-click resets to `home`.** Scrolling over it scrolls the page. | pages.rs:4960-5022 |
| **Keycap** | Height 26, width `max(text + 18, 30)`. Fill `glass(0.08)`, 1 px `glass(0.12)` stroke, `corner(7)`. A 2 px bottom lip `shade(0.25)` inset 2 px. Text `semibold 12.5`. Keys are joined by "+" (`regular 13 text_dim`) with 6 px gaps. | pages.rs:5025-5034 |
| **Text field** (`text_field`) | Field label above it, then full width × 42. Fill `glass(0.08 + 0.03·focus)`, stroke `glass(0.06 + 0.18·focus)`, `corner(10)`, inset 14 h / 4 v, `regular 14`, hint in `text_faint`. Focus anim 0.15 s. | dialogs.rs:547-565 |
| **Note** | `widgets::note` is a wrapped label (font and color given per use); RTL aware. | widgets.rs:200-210 |
| **Loader** | Shown in place of a button while busy. The egui spinner, or the theme's morph loader. | widgets.rs:444 |
| **Switch row** (menus only: "Play on" popup) | Full width, height `max(16 + label_h (+1 + hint_h), 34)`. Leading icon 15 px at x+20. Label `regular 14` at x+38, wrapping at `w − 89`. Hint `regular 12 text_faint`. Mini switch **32×18** centered at right−27 / top+17, radius 9, knob r=7 white. Track lerp `glass(0.16 + 0.06h)`→accent. A click anywhere on the row toggles it. | pages.rs:4406-4437 |

### 4.3 Playback (tab Playback, section 1, `settings_playback`, pages.rs:2561-2624)

| # | Label id | Control | Default | Key | Effect / backend call |
|---|---|---|---|---|---|
| 1 | `settings-autoplay` | toggle | ON | `autoplay` (mod.rs:1221/2567) | Queue end → radio of similar songs (playback.rs:735-740). |
| 2 | `settings-pick-up-queue` | toggle | ON | `pick_up_queue` (mod.rs:1128/2580) | Imports the queue from other devices when idle (needs Premium). |
| 3 | `settings-resume-on-open` | toggle | OFF | `resume_on_open` (1129/2581) | Plays the last song at launch. |
| 4 | `settings-smart-shuffle` | toggle | OFF | `smart_shuffle` (1316/2568) | On → `app.smart_mix()` (playback.rs:305); off → `queue.drop_mixed()` (pages.rs:2576-2582). |
| 5 | `settings-gapless-playback` | toggle | ON | `gapless` (1351/2682) | **Disabled and shown OFF while crossfade is on** (pages.rs:2586-2594). Calls `set_gapless()`: when off, clears the staged track, then `audio.set_gapless` (playback.rs:774-779). |
| 6 | `settings-crossfade-songs` | toggle | OFF | `crossfade` (1352/2683) | `set_crossfade()`: `clear_staged` + `audio.set_crossfade(secs or 0)` (playback.rs:767-772). |
| 6a | `settings-crossfade-length` (only if crossfade) | seconds slider 1..=`CROSSFADE_MAX` 12 (mod.rs:1023), step 1, label "N s", no double-click home | 5 | `crossfade_secs` (1356/2684) | `set_crossfade()` on change. Row width `SLIDER_W 310` (pages.rs:2603-2607, 4953-4958). |
| 6b | `settings-crossfade-when-skipping` (only if crossfade) | toggle | OFF | `crossfade_skips` (1355/2685) | Also crossfades on a skip forward. |
| 7 | `settings-skip-silence` | toggle | OFF | `skip_silence` (1225/2579) | `audio.set_skip_silence`. |
| 8 | `settings-keep-screen-on` | toggle | OFF | `keep_screen_on` (1226/2582) | Asks the system to keep the display on while playing. **Android:** map to `FLAG_KEEP_SCREEN_ON` while playing. |

### 4.4 Speed and effects (tab Playback, section 2, `settings_tempo`, pages.rs:4506-4550)

- Section title `settings-playback-speed` ("Speed and effects").
- In a jam, the section note is `settings-playback-speed-jam-note`, and everything below the toggle is disabled (pages.rs:4507-4512).
- Speed, transpose and reverb are **not persisted**; they reset at every launch (mod.rs:1366-1369).
- Applied each frame by `sync_tempo` (playback.rs:751-760). In a jam or with tempo off it sends speed 1, pitch 0, reverb 0. Transpose is clamped up to `tempo::lowest_semitones(speed, keep_pitch)`. Audio calls: `set_speed`, `set_keep_pitch`, `set_pitch`, `set_reverb(amount, room)`.

| Label id | Control | Range / format | Default | Key |
|---|---|---|---|---|
| `settings-playback-speed` | toggle | | OFF | `tempo` (1365/2692) |
| `settings-speed` | step slider | 0.5..2.0 step 0.05 (tempo.rs:22-23); fill and double-click home at 1.0; format `"{round2}×"` e.g. "1×", "1.25×" (pages.rs:4557-4559) | 1.0 | none |
| `settings-keep-pitch` | toggle | | ON | `keep_pitch` (1367/2693) |
| `settings-transpose` (+desc) | step slider | −12..+12 step 1 (`MAX_SEMITONES`, tempo.rs:25); home 0; format "0", "+2", "−3" (U+2212) (pages.rs:4567-4573) | 0 | none |
| `settings-reverb` (+desc) | step slider | 0..100 step 5; home 0; format "Off" (`ui-off`) or "N%" (pages.rs:4562-4564) | 0 | none |
| `settings-reverb-room-size` | dropdown 120 | Room / Hall / Big hall (`settings-reverb-room/-hall/-big-hall`) (reverb.rs:16-45) | Room | `reverb_room` = room/hall/big_hall (1370/2694) |

The player bar also has a tempo popover (shell.rs:1780-1843). That belongs to the player-bar section of the spec.

### 4.5 Sound (`settings_sound`, pages.rs:2690-2740; stereo 4667-4705)

| # | Label id | Control | Default | Key | Effect |
|---|---|---|---|---|---|
| 1 | `settings-volume-normalization` | dropdown 120: Off / Normal / Quiet (`ui-off/ui-normal/ui-quiet`) | Normal | `normalize` = "0"/"1"/"quiet" (audio.rs:955-986; mod.rs:1222/2576) | `audio.set_normalize(level)`. The description is dynamic: `settings-normalization-{off,normal,quiet}-desc`, plus while a song plays `shell::normalization_note` ("This song: turned up X dB…", settings.ftl:129-132) (pages.rs:4653-4664). |
| 2 | `settings-logarithmic-volume` | toggle | ON | `log_volume` (1223/2577) | `audio.set_log_volume`. |
| 3 | `settings-fade-when-pausing` | toggle | ON | `pause_fade` (1224/2578) | `audio.set_pause_fade` (fade 0.2 s). |
| 4 | `settings-high-quality-audio` | toggle | ON | `high_quality` (1227/2583; also sent to the backend at startup, 1071) | `backend.set_high_quality` (256 vs 128 kbps, next song). |
| 5 | `settings-headphone-crossfeed` | dropdown 120: Off / Light / Medium / Strong (`ui-off`, `ui-crossfeed-*`) | Off | `crossfeed` = off/light/medium/strong (stereo.rs:17-52; mod.rs:1361/2689) | **Disabled and shown "Off" while Mono is on.** |
| 6 | `settings-mono-audio` | toggle | OFF | `mono` (1362/2690) | |
| 7 | `settings-balance` | step slider −100..100 step 5; home 0; format "Center" (`settings-centre`), "L n", "R n"; row width 310 | 0 | `balance` i8 (1363/2691) | Rows 5-7 send `audio.set_stereo(app.stereo)` when anything changed (pages.rs:4702-4704). |
| 8 | `settings-output-device` ("Play on") | dropdown 210 + popup menu (see Play on) | system default | `output_device` (`Destination::key`), `output_device_name` (1255-1256/2608-2609) | `audio.send(AudioCmd::SetDestination)`. Description: Windows → `settings-output-device-desc`, else `-desc-system`. |
| 9 | `settings-local-network` | toggle | OFF | `local_network` (1229/2585) | `set_local_network()`: `destination::set_allowed`, then `discover()`. When off and playing remotely, it falls back to the local default (playback.rs:939-951). |

#### Play on picker (`play_on_picker` / `play_on_menu`, pages.rs:4236-4402)

- Button: dropdown 210 showing `destination_label`.
  - Local default → `settings-windows-default` ("Windows default") or `settings-system-default`.
  - Local device by id → that device's name.
  - A missing device → `settings-not-connected` ("{name} (not connected)").
  - Remote speakers → their names joined by ", " (pages.rs:4242-4257).
- Popup: width 340, `CloseOnClickOutside`, so it stays open after picking a speaker. It repaints every 250 ms. Its list scrolls only past `max(window_h − 140, 200)`.
- On open, it lists output devices (`audio::output_devices`), calls `destination::discover()` and timestamps the open (pages.rs:4273-4283).
- Contents in order:
  1. Caption `settings-this-computer` ("This computer"). **Android: needs a new string, "This phone".**
  2. Option rows marked with MONITOR_SPEAKER: the system default, then each device. A pick closes the menu.
  3. `menu_divider` (5 px, a 1 px `glass_panel(0.08)` line inset 8, then 5 px; widgets.rs:1186-1191).
  4. Caption `settings-on-your-network`.
  5. `switch_row(AIRPLAY icon, local_network, "Find speakers on your network", hint = settings-local-network-hint while off)`. If off, the menu ends here.
  6. Speaker rows (`speaker_row`, pages.rs:4368-4402):
     - 34 px, or 52 px when there is an error line.
     - Kind icon 15 px at x+20.
     - Name at x+38: `semibold 14` if selected, else `regular 14`.
     - Kind label `regular 12 text_faint`, right-aligned at right−12, or right−36 when selected.
     - The selected row shows a CHECK, or a **spinner** while `RemoteState::Connecting` (16-point arc r=6, 1.5 px, angle = time·6, repaints every 33 ms, pages.rs:4356-4364).
     - A failure reason shows in `regular 12 text_dim` under the name.
     - A click selects it and the menu stays open.
  7. Status line for `LOOKING = 8 s` after opening: "Looking for speakers…" (none found yet), "Looking for more…" (some found). After that, "No speakers found" if still none. The spinner (r=5) is at x+20 while looking, and the text is `regular 13 text_faint` at x+38.
- Speakers are Chromecast and AirPlay; that is the Rust `destination` module. **Android:** keep the Rust discovery. It needs a `WifiManager.MulticastLock` and the `NEARBY_WIFI_DEVICES`/`ACCESS_WIFI_STATE` permissions. Change the firewall hint to a permission hint. Local "devices" on Android are the system route; consider replacing the card list with Android's output switcher, or just "This phone".

### 4.6 Equalizer (`settings_equalizer`, pages.rs:4461-4504; bands 4578-4650)

| Label id | Control | Default | Key | Effect |
|---|---|---|---|---|
| `settings-equalizer` | toggle | OFF | `eq` (1357/2686) | `set_eq()` → `audio.set_eq(on, gains, no_clip)` (playback.rs:743-745) |
| `settings-preset` (a11y name `settings-equalizer-preset`) | dropdown 180, popup 200 wide, list max 380 | shows the matching preset name, else "Custom" (`settings-custom`) | from gains | sets gains, then `set_eq()` |
| (bands) | 10 vertical sliders | all 0 | `eq_gains` = 10 comma-separated floats clamped ±12 (mod.rs:1358/2687, parse 1025-1033) | `set_eq()` on change |
| `settings-prevent-clipping` | toggle | ON | `eq_no_clip` (1359/2688) | `set_eq()` |

- Everything below the main toggle is disabled while the EQ is off (alpha 0.45 on the band graph).
- Presets (eq.rs:18-30), label ids `settings-eq-*`, gains in dB for bands 31→16k:

| Preset | Gains (dB) |
|---|---|
| Flat | 0 ×10 |
| Bass boost | 6, 5, 4, 2, 0.5, 0, 0, 0, 0, 0 |
| Treble boost | 0, 0, 0, 0, 0, 0.5, 2, 4, 5, 6 |
| Vocal | −2, −2, −1, 0, 2, 3, 3, 2, 0, −1 |
| Rock | 4, 3, 2, 0, −1, −1, 1, 2, 3, 4 |
| Pop | −1, 1, 2, 3, 2, 0, −1, −1, 1, 1 |
| Electronic | 5, 4, 1, 0, −2, 0, 1, 2, 4, 5 |
| Acoustic | 3, 3, 2, 1, 1, 1, 2, 3, 2, 2 |
| Classical | 3, 2, 1, 0, 0, 0, −1, 1, 2, 3 |
| Late night | 5, 4, 2, 0, 0, 0, 0, 1, 3, 4 |

- **Band graph** (`eq_bands`):
  - Full width × **210**. Bands are `[31.25, 62.5, 125, 250, 500, 1k, 2k, 4k, 8k, 16k]` Hz. `MAX_DB = 12` (eq.rs:12-13).
  - Left gutter 34 px with labels "+12", "0", "−12" in `regular 11.5 text_dim`.
  - Plot top = rect.top + 26, bottom = rect.bottom − 30. Column width = (w − 34)/10.
  - Center line at 0 dB: 1 px `glass(0.10)`.
  - Response curve: `eq::response(gains)` sampled at 181 points on a log axis from band 0 to band 9, a 2 px line in accent at alpha 0.55, clipped to the rect (not clamped at ±12).
  - Each band: a track 4 px wide, radius 2, `glass(0.15)`, plus an accent fill from 0 dB to the knob. Knob r = 7 + h, white, with a `shade(0.25)` shadow (+1 y).
  - Input: drag or click sets gain = `round(±12 × offset × 2)/2`, so **0.5 dB steps**, clamped ±12. Double-click → 0. The hit area is the column from top−8 to bottom+8.
  - On hover, drag or focus (0.12 s), the value shows above the column at top+9 in `semibold 12`: "0 dB" (`settings-0-db`), "+3.5 dB" or "−2 dB".
  - Frequency labels "31 … 16k" in `regular 12 text_dim` at bottom−12.
  - The cursor is ResizeVertical. a11y name e.g. "31 Hz" (pages.rs:4581).
- **Android:** the same graph, but touch drag should capture vertically only (stop the parent scroll while dragging a band).

### 4.7 Lyrics (`settings_lyrics`, pages.rs:2903-3075; prefs in lyric_prefs.rs)

Section "Lyrics":

| Label id | Control | Default | Key | Notes |
|---|---|---|---|---|
| `settings-romanization` | toggle | ON | `show_roman` (1406/2695) | |
| `settings-translation` | toggle | ON | `show_trans` (1407/2696) | |
| `settings-translate-into` | language dropdown 210 (popup 260, list 320) over `i18n::LANGUAGES` filtered by `lang.lyrics` | "en" | `lyric_lang` (lyric_prefs.rs:71/94) | `language_picker`, pages.rs:3340-3374 |
| `settings-lyrics-look` | dropdown 210 (popup 260, list 320): "Theme default" + every theme preset name | none (theme's own) | `lyric_look` (theme id, "" = none; ids that no longer exist read as none) (lyric_prefs.rs:79/101) | Uses another theme's lyric style |
| `settings-text-size` | percent stepper 60%..180% step 10% (`TEXT_SCALE`, lyric_prefs.rs:33), tooltips Larger/Smaller | 100% | `lyric_scale` "%.2f" (lyric_prefs.rs:75/98) | |
| `settings-line-weight` | dropdown 160: Theme default, Light, Regular, Medium, Semibold, Bold, Extra bold (`settings-weight-*`) | none | `lyric_weight` (Weight key, "" = theme) (lyric_prefs.rs:76/99) | |
| `settings-translation-size` | percent stepper 60%..200% step 10% (`DECO_SCALE`, lyric_prefs.rs:35) | 100% | `lyric_deco_scale` (lyric_prefs.rs:77/100) | |
| `settings-quick-line-changes` | toggle | OFF | `quick_lyric_scroll` (1408/2697) | |
| `settings-lyrics-full-frame-rate` | toggle | OFF | `lyrics_full_rate` (1409/2698) | **Android:** maps to a 90/120 Hz display mode request; else drop. |

Section "Lyrics timing" (`settings-lyrics-timing`, pages.rs:2985-3013):
- Three rows: `settings-timing-offset`, `settings-word-synced-trim`, `settings-line-synced-trim`.
- Each is "+" (tooltip `settings-later`), the value `"{:+.1} s"` with "+0.0" shown as "0.0" (`semibold 13`), then "−" (tooltip `settings-earlier`).
- Step 0.1 s, rounded to 0.1, **no bounds**.
- Keys `lyric_offset`, `lyric_trim_word`, `lyric_trim_line` "%.1f" (lyric_prefs.rs:72-74, 95-97).
- Effective offset = global + per-song + (word_trim if richsync else line_trim) (lyric_prefs.rs:160-162). Per-song offsets are in key `lyric_song_offsets` (JSON).

Section "Lyrics sources" (`settings-lyrics-sources`, pages.rs:3014-3074):
- 12 px space, note `settings-lyrics-sources-note` (`regular 12.5 text_dim`), 8 px space.
- Then one 34 px row per provider in the user's order:
  - toggle (44×26), 10 px, name `semibold 13.5` (`text` if on, `text_dim` if off), the sync kind ("syllable" / "word" / "line" / "plain", untranslated literals) in `regular 12 text_dim`.
  - Right-aligned: "↓" (tooltip `settings-lower`, disabled on the last row) and "↑" (tooltip `settings-higher`, disabled on the first), egui buttons min 28×24.
  - NetEase rows have the tooltip `settings-netease-source-desc`.
- Any change calls `lyric_prefs.share()`, which updates NetEase enabled and the download lyric choice (lyric_prefs.rs:137-140). Switching NetEase on re-requests `Req::Lyrics(track)` for the playing song (pages.rs:3070-3072).
- Key `lyric_providers` = comma-separated provider keys in order, with a `d_` prefix for disabled ones (lyric_prefs.rs:41-67/92-93).
- Default order is `Provider::ALL` (lyrics.rs:79-97): Better Lyrics (rich), Unison (rich), BiniLyrics (rich), Unison (word), QQ Music (Portato), NetEase (word), Better Lyrics (synced), Unison (synced), BiniLyrics (synced), LRCLib (synced), KuGou (Legato), NetEase (synced), Original retimed, Unison (plain), LRCLib (plain), NetEase (plain), YouTube Music.
- All are enabled except the three NetEase ones (lyric_prefs.rs:66).
- **Android:** replace the ↑/↓ buttons with drag handles if wanted, but keep the order semantics. Long-press shows the tooltips.

### 4.8 Music videos (`settings_videos`, pages.rs:2743-2788)

| Label id | Control | Default | Key | Effect |
|---|---|---|---|---|
| `settings-songs-not-videos` | toggle | ON | `play_songs` (1233/2586) | |
| `settings-show-music-videos` | toggle | OFF | `show_video` (1234/2587) | Pushes `Action::ToggleVideo` |
| `settings-video-quality` | dropdown 120: 1080p, 720p, 480p, 360p (`VIDEO_QUALITIES`, mod.rs:2740) | 720 | `video_quality` (1235/2588) | `nowplaying::set_video_quality`: when a video is open, re-requests `Req::VideoStream{video_id,max_height}` (nowplaying.rs:2065-2074) |
| `settings-ambient-light` | toggle | ON | `ambient_light` (1241/2590) | |
| `settings-animated-covers` | toggle | OFF | `animated_covers` (1243/2591) | Apple Music clips |
| `settings-hide-videos-in-search` | toggle | OFF | `hide_search_videos` (1246/2592) | |
| `settings-skip-non-music-parts` | toggle | OFF | `sponsorblock` (1350/2679) | `request_segments()` → `Req::Segments{video_id}` (playback.rs:995-1002) |

### 4.9 Content & ratings (`settings_content`, pages.rs:2627-2687)

Section "Content" (`settings-content`):

| Label id | Control | Default | Key | Effect |
|---|---|---|---|---|
| `settings-hide-explicit-songs` | toggle | OFF | `hide_explicit` (1074/2593) | `set_hide_explicit()`: filters the queue and find, `queue.drop_explicit`, `prefetch_next`, `backend.set_hide_explicit(hide, restricted)` (playback.rs:983-993) |
| `settings-show-podcasts` | toggle | OFF | `podcasts` (1080/2597) | `set_show_podcasts()`: `ytm::set_podcasts`, leaves the Library›Podcasts tab, re-requests Home and `Req::Library` (playback.rs:956-968) |
| `settings-show-comments` | toggle | OFF | `comments` (1081/2598) | Turning it off while the Comments tab is open switches NP to Art |
| `settings-use-youtubes-restricted-mode` | toggle, **disabled and shown OFF unless hide-explicit is on** | OFF | `restricted_mode` (1076/2599) | `set_hide_explicit()` |

Section "Song ratings" (`settings-song-ratings`). Keys and defaults are in ratings.rs:37-66.

| Label id | Default | Key |
|---|---|---|
| `settings-ratings-player-button` | ON | `ratings_player_button` |
| `settings-ratings-list-icons` | ON | `ratings_list_icons` |
| `settings-ratings-dim-disliked` | ON | `ratings_dim_disliked` |
| `settings-ratings-skip-disliked` | OFF | `ratings_skip_disliked` |
| `settings-ratings-dislike-notices` | ON | `ratings_dislike_notices` |
| `settings-ratings-unlike-notices` | ON | `ratings_unlike_notices` |
| `settings-ratings-safe-likes` | ON | `ratings_confirm_unlike` |
| `settings-ratings-hold-to-remove` (no description) | 600 ms | `ratings_unlike_hold_ms` |

The hold-to-remove row (pages.rs:2677-2685):
- Enabled only when Safe likes is on.
- A value label "N ms" (right-aligned, width of "8888 ms", 26 h), then `slider_track` 112 px wide, 200..3000 step 50, fill-from and double-click home at 600 (ratings.rs:22-24).

### 4.10 Themes (`settings_themes`, pages.rs:3108-3214; gallery 5037-5108)

Section "Colors" (`settings-colours`):

| Label id | Control | Default | Key | Notes |
|---|---|---|---|---|
| `settings-mode` | dropdown 160: System / Light / Dark (`ui-system`, `ui-mode-light`, `ui-mode-dark`) | System | `appearance` system/light/dark (theme.rs:427-455; mod.rs:1332/2651) | Description: `settings-mode-desc-windows` or `settings-mode-desc`. Now playing stays dark. |
| `settings-accent-colour` | dropdown 120: Theme / System (only if a system accent exists) / From file / Custom (`ui-theme`, `ui-system`, `ui-from-file`, `settings-custom`) | Theme | `custom_accent` = "" / "system" / "file" / "#rrggbb" (mod.rs:190-229, 1333/2652) | Description: `-desc-file`, `-desc-windows` or `-desc`. Picking File writes a starter `theme.conf` and opens it in an editor; File also shows an "Edit file" pill (8 px gap). Custom starts from the current base accent and shows a **color swatch button** (8 px gap) (pages.rs:3144-3186). |
| `settings-accent-coloured-controls` | toggle | OFF | `accent_controls` (1334/2660) | Play button and volume slider in the accent. |

**Android:** "From file" (theme.conf for wallust/pywal) should be dropped. "System" maps to Material You `system_accent1_500` on Android 12+.

#### Accent color picker (`colorpick.rs`)

- Button (colorpick.rs:13-21): a 30×30 hit area with a filled circle r=11 in the color and a ring r=14, 1.5 px, `glass(0.18 + 0.27h)`. h = hover/focus/open, 0.12 s. It opens an egui menu popup that closes on click outside.
- Picker (colorpick.rs:23-82), WIDTH **216**, item spacing 0:
  1. Saturation × value square, 216×**150**. x = saturation, y = 1 − value. It is a 48×48 linear texture rebuilt when the hue changes, with radius `menu_item_radius`.
  2. 12 px gap.
  3. Hue bar 216×**14** (192×1 texture).
  4. 12 px gap.
  5. Hex field 216×36: fill `glass(0.08)`, radius `menu_item_radius`, inset 12/4, `regular 14`. It shows `#rrggbb` and takes a typed or pasted value as soon as it parses.
- HSV is cached between frames so dragging through grey/black doesn't lose the hue (colorpick.rs:26-29).
- Knobs (colorpick.rs:86-91) are clamped 4 px inside: an outer ring r=9.5, 1 px, black α90, then a circle r=8 filled with the color under it, with a 2 px white stroke.
- The value is applied live while dragging.
- The same widget is used for the Flat background color.

#### Theme gallery (`themes` + `theme_card`)

- Heading: `section_label("Themes", value = current theme name)`. While searching the value is the category instead.
- Note `settings-themes-note` (`regular 13 text_dim`), then 12 px. Hidden while searching.
- Shows only matching presets while searching; each counts toward the total (pages.rs:3194-3208).
- Grid:
  - Gap 16, `cols = max(1, floor((avail + 16)/(200 + 16)))`, card `w = floor((avail + 16)/cols − 16)`.
  - Row spacing 20 (`gap + 4`) (pages.rs:5038-5044).
  - **Android phone (~360 dp column):** gives 1 column. Consider forcing 2 columns with min width 150 (this is an adaptation; the desktop rule is a 200 px minimum).
- Card (pages.rs:5059-5108):
  - Image height = `round(w × 0.625)` (16:10), card height = `img_h + 52`.
  - Background: `rect.expand(6)` filled `glass(0.04h + 0.06s)` with `corner(16)`. Hover 0.15 s, selection 0.2 s.
  - Cover: the bundled JPEG `assets/themes/covers/<id>.jpg` (480×300; 28 covers; `ytm-rs` and `classic` have none), drawn with `corner(10)`.
  - No cover (built-in look): an abstract drawing on `rgb(22,18,28)`.
    - A circle at center − (0.18w, 0) with r = 0.42·img_h, accent α0.35.
    - A circle at center + (0.2w, 0.1·img_h) with r = 0.36·img_h, `rgb(110,80,200)` α0.3.
    - A square 0.42·img_h at center − (0.22w, 0), radius 6, `glass_panel(0.25)`.
    - Three bars at x = c.x − 0.02w with lengths 0.34/0.42/0.28·w, height 0.07·img_h, y step 0.13·img_h from c.y − 0.12·img_h, radius 4, white α 0.35/0.9/0.35.
  - Hover overlay on the image: `glass(0.06h)`.
  - Selected: a 2.5 px white outside stroke around `img.expand(2)` with `corner(12)`, and a badge circle r = 12·s white at (img.right − 18, img.top + 18) with a CHECK 14·s in `gray(15)`. The badge scales in with s.
  - Name `semibold 14.5 text` at img.bottom + 10, x + 2. Byline `regular 12 text_faint` at +20: "by {creators}" (`extra-theme-author`) or "Built in" (`extra-built-in`).
  - Tooltip: "From {source}" (`extra-theme-source`). a11y name `extra-theme-accessible-name`.
- Order (preset.rs:2071-2091): `ytm-rs` (DEFAULT_ID) first, `classic` second, then the rest alphabetically by lowercase name. 30 presets in `assets/themes/presets/*.json`.
- A click sets `theme_id`. Key `theme` (mod.rs:1329/2655). Legacy `default_theme == "1"` maps to "classic". On change: `art_key = None; request_art()` (pages.rs:3209-3213).

### 4.11 Appearance (`settings_appearance`, pages.rs:3217-3300)

| # | Label id | Control | Default | Key | Android |
|---|---|---|---|---|---|
| 1 | `settings-always-show-seek-knob` | toggle | OFF | `seek_knob_always` (1347/2676) | keep (touch has no hover, so the knob could be shown always) |
| 2 | `settings-centered-search-bar` | toggle | OFF | `centered_search_bar` (1348/2677) | **hide** (no top-bar layout on phone) |
| 3 | `settings-window-material` (only when `backdrop::supported()`, Windows 11) | dropdown 160: None / Mica / Mica Alt / Acrylic; disabled unless OpenGL | None | **File** via `backdrop::save` (backdrop.rs:10-38); restart | **drop** |
| 4 | `settings-animated-background` | toggle | ON | `anim_bg` (1335/2661) | keep |
| 5 | `settings-background-speed` | percent stepper 25%..300% step 25% (`BG_SPEED`, shell.rs:144); Faster/Slower | 100% | `bg_speed` "%.2f" (1336/2663) | keep |
| 6 | `settings-background-brightness` | percent stepper 50%..200% step 10% (`BG_BRIGHTNESS`, shell.rs:145); Brighter/Darker | 100% | `bg_brightness` (1337/2664) | keep |
| 7 | `settings-flat-background` | toggle; when on, an 8 px gap and a color swatch (`settings-flat-background-colour`) defaulting to `shell::base_color` | OFF | `flat_bg` (1339/2666), `flat_color` "#rrggbb" (saved only once picked) (1340/2667-2669) | keep |
| 8 | `settings-frosted-glass` | toggle | ON | `glass_on` (1341/2670) | keep (Skia blur) |
| 9 | `settings-classic-title-bar` (only when `titlebar::custom()`) | toggle | OFF | `classic_titlebar` (1342/2671) | **drop** |
| 10 | `settings-pulse-with-the-music` | toggle | ON | `reactive_bg` (1343/2672) | keep |
| 11 | `settings-visualizer` | toggle | OFF | `visualizer` (1344/2673) → `audio.set_spectrum` | keep |
| 12 | `settings-dim-bright-covers` | toggle | ON | `dim_bright` (1345/2674) | keep |
| 13 | `settings-font` | font picker dropdown 220 | "" = theme's font | `font` (1047/2658) → `theme::set_font_choice`, reapplied next frame | keep the bundled fonts; drop "Installed on this PC" |
| 14 | `settings-zoom` | dropdown 120: 75 / 80 / 90 / 100 / 110 / 125 / 150 / 175 / 200 % | 100% | egui `zoom_factor`, saved as `"egui"` = `(options:(zoom_factor:x))` (mod.rs:2556) | map to an app UI scale, or drop and follow the system font scale |
| 15 | `settings-animation-speed` | stepper 100%..400% step 25% (`ANIM_SPEED_RANGE`, theme.rs:833), then one more step "Off" (`ui-off`) = 1000 (theme.rs:837) | 100% | `anim_speed` "%.2f" or "off" (shell.rs:155-166; mod.rs:1338/2665) | keep; also honor Android "Remove animations" |
| 16 | `settings-smooth-scrolling` | toggle | ON | `smooth_scroll` (1346/2675) | **drop** (mouse wheel only) |

Details:
- Percent stepper values are snapped to hundredths so 100% is exact (pages.rs:3079-3089). In the animation-speed stepper, "+" at 400% → Off, "−" from Off → 400% (pages.rs:3092-3105).
- Font picker (pages.rs:4186-4232):
  - Popup 220 wide, list max 360.
  - Rows: "Theme's font" (`settings-themes-font`, value ""), then `BUNDLED_FONTS` = Inter, DM Sans, Figtree, Google Sans Flex, Instrument Sans (theme.rs:1080).
  - Then 8 px, a caption "Installed on this PC" (`semibold 12 text_faint`, inset 12), 4 px, and the system fonts, loaded async with "Looking for fonts…" meanwhile.
  - The current font is scrolled to center on open.

### 4.12 Mini player (`settings_mini`, pages.rs:3563-3621). Desktop-only tab: **hide the whole tab on Android.**

The nearest Android feature is Picture-in-Picture for videos and the media notification. Rows, for completeness:

| Label id | Control | Default | Key |
|---|---|---|---|
| `settings-pill-mini-player` (disabled unless OpenGL) | toggle | off | **File** `mini_style` = "pill"/"strip" (mini.rs:253-259); restart |
| `settings-mini-autohide` | toggle | ON | `mini_lyrics_autohide` (mini.rs:585/766) |
| `settings-mini-pill-extended` | toggle | OFF | `mini_pill_extended` (587/768) |
| `settings-mini-cover-bg` | toggle | ON | `mini_cover_bg` (586/767) |
| `settings-mini-cover-blur` (if cover bg) | step slider 0..10 step 1, home 0, "N" | 3 | `mini_cover_blur` (588/769) |
| `settings-mini-cover-opacity` (if cover bg) | step slider 0..100 step 1, fill from 0, double-click → 100, "N%" | 69 | `mini_cover_opacity` (589/770) |
| `settings-keep-on-top` | toggle | `PINNED_BY_DEFAULT` | `mini_pinned`; `mini.set_pinned` |
| `settings-keep-on-top-wayland` (Wayland only) | toggle | OFF | `mini_x11` (mod.rs:1274/2634); restart |

### 4.13 App icon (`settings_app_icon`, pages.rs:3652-3670; tiles 4115-4182). Android: **map** to launcher icon switching (activity-alias), or hide.

- Section value: the current icon name.
- Note: `settings-app-icon-note` + " A pinned taskbar icon can take a moment to catch up." (an untranslated literal), or `-note-linux`.
- Tile grid:
  - Gap 12. 5 columns if `avail + 12 ≥ 5 × (92 + 12)`, else 2. Tile `w = floor((avail + 12)/cols − 12)`, h **112** (pages.rs:4115-4134).
  - Fill `glass(0.03 + 0.04h)` lerped to accent α0.14 by s. Ring 2 px inside, `glass(0.06)` → accent, `corner(12)`.
  - Icon 56×56 centered at top+46. Name `semibold 13` (12 if w < 108) centered at top+84.
  - Hover 0.15 s, selected 0.2 s.
- 10 icons in `appicon::ALL` order (appicon.rs:30-41):

| id | Name |
|---|---|
| classic | `settings-app-icon-classic` |
| official | "YT Music" |
| smilering | `-smile-ring` |
| gear | `-rust-gear` |
| wave | `-waveform` |
| vinyl | `-record` |
| lyrics | `-lit-line` |
| duet | `-duet` |
| kawarp | `-warp` |
| fluent | "Fluent" |

- A click calls `set_app_icon` (integrations.rs:335-358). It saves via `appicon::save` (data-dir **file**) and updates the window, dock and shortcut icons.
- "Preview" row (`settings-preview`): a fake dark taskbar 236×48 (pages.rs:4157-4175). **Android:** replace it with a home-screen launcher preview, or drop it.

### 4.14 Account (`settings_account`, pages.rs:2473-2558)

- While signed in and Settings is showing, `Req::Channels` is re-requested every 60 s (pages.rs:2477-2481).
- Signed in:
  - Row title = account name (fallback "YouTube Music"). Description: `settings-signed-in-desc` (Windows) or `-desc-system`; on Android `-desc-android` (the cookie is in a file in the app's private folder).
  - Control: pill "Sign out" with LOG_OUT. It calls `settle_now()` + `Req::Logout`.
  - If there are more than one channel, or the current one is missing: a divider and a "Channel" row (`settings-channel`) with a dropdown 220 (popup 300, list 320).
    - Label format: "Name (@handle)", "Name (No channel)" (`settings-no-channel`) or the name. The button shows the handle only.
    - Shows "Switching…" while switching.
    - While a transfer runs, the note `settings-channel-not-during-transfer` replaces the dropdown.
    - A pick sends `Req::SwitchChannel{page_id, epoch}`.
- Signed out: row `settings-not-signed-in` / `-desc` with a **primary** pill "Sign in with Google" (CIRCLE_USER) that calls `start_sign_in` (account.rs:69). While busy a loader shows instead, plus the note `settings-sign-in-finish` (`regular 12.5 text_dim`) under the card.
- **Android:** sign-in via an in-app WebView/Custom Tab. Change the description string (no Credential Manager; Android Keystore).

### 4.15 Connections (`settings_connections`, pages.rs:3673-3743, plus transfer.rs:1414-1442)

| Row | Control | Default | Persistence | Effect | Android |
|---|---|---|---|---|---|
| `settings-stream-deck` | toggle | OFF | `remote_enabled` (mod.rs:1049/2648) | `sync_remote` starts or stops a local socket server (integrations.rs:166-199) | **drop** |
| "Last.fm" (literal) | pill "Connect" (`settings-connect`) or "Disconnect"; loader while busy | n/a | `lastfm::init(data_dir)` (credential store) | `lastfm_sign_in` opens the browser auth flow (integrations.rs:290-301); `lastfm_sign_out` (303-309). Description is dynamic: connected `settings-lastfm-connected{name}`, `-unavailable`, busy `-allow`, else `-desc`. Toasts on result (integrations.rs:205-222). | keep (Custom Tab) |
| "ListenBrainz" (literal) | pill Connect (**primary only when a token is typed**) / Disconnect / loader | n/a | `listenbrainz::init` | When not connected, the card also shows the field "User token" (`settings-user-token`, hint `-token-hint`), a link "Get your token on listenbrainz.org" (`regular 12.5`, `#0066CC` light / `#3EA6FF` dark) → https://listenbrainz.org/settings/, 12 px, the field "Server" (`settings-listenbrainz-server`, hint `-server-hint`), 12 px. Enter in either field = Connect. `listenbrainz_connect` (integrations.rs:312-324). Description: `-connected-server{name,server}`, `-connected{name}` or `-desc`. | keep |

Transfer "Import" section (`settings_section` in transfer.rs:1414-1442; title `transfer-import`):
- A 78 px row: a Spotify badge 44×44 (green `rgb(30,215,96)`, radius 0.27·w, three black arcs; transfer.rs:17, 75-93) at the left.
- Title `transfer-title` ("Transfer from Spotify") in `semibold 14.5` at x = badge + 16, center−10.
- Intro `transfer-intro` in `regular 12.5 text_dim`, 2 lines max, width = row − x − 120.
- A **primary** pill "Open" on the right, which goes to `Page::Transfer`.
- Divider, then a Spotify account row (transfer.rs:467-509): `transfer-spotify-account` plus the sign-in status. "Sign out" pill, or primary "Sign in to Spotify" (`transfer-sign-in-spotify`), or a loader.

### 4.16 Discord (`presence::settings`, presence.rs:17-428). **Android: hide the whole tab.**

Discord RPC needs the desktop client's IPC, which isn't on Android. Full spec for parity, if it's ever bridged:
- Section "Discord", row "Rich Presence" (literal), description `discord-show-song`. Toggle, default **ON**, key `discord_enabled` (mod.rs:1048/2646) → `set_discord_enabled` spawns or kills the client (integrations.rs:11-23).
- When off, everything else **folds away**: `anim_bool_soft("discord-settings-shown", enabled, 0.3)` multiplies opacity and clips height to `full × shown` (`reveal`, presence.rs:134-159).
- Inside the first card, under the toggle:
  - `discord-show-paused` (toggle, default OFF)
  - `discord-hide-details` (toggle, default OFF)
- "Reset" link (`extra-reset`, `semibold 13`, `text_dim` → `text` on hover) at the right end of the Discord heading, shown when prefs ≠ default. It resets prefs (presence.rs:39-46, 291-300).
- Preview section ("Preview" + value "Example" / "Paused" / "Now playing"):
  - Wide (≥ 600): a 340 px profile card beside the member list. Else stacked, centered, ≤ 380.
  - Profile card (presence.rs:345-395): PAD 12, ART 76, LINE 20, TIME 22, BUTTON 32, GAP 8. Fill `glass(0.07)`, r=10.
  - Discord green `#23A55A` for the elapsed timer "♫ m:ss".
  - Member row: 52 h, avatar 34 with a green online dot.
- Section "Discord status" (disabled when hide details is on):
  - `discord-status-text`: dropdown 210 with App name / "Line 1 · <what>" / "Line 2 · <what>". Default Line1.
  - `discord-app-name`: text field 210×36, `char_limit 128`, hint "Youtube Music" (`APP_NAME`). The name is sent only when the field loses focus.
- Section "Discord card" (note `discord-card-note`):
  - Line 1: dropdown (Song title / Artist / Album / None). Default Title.
  - Line 2: dropdown. Default Artist.
  - Each line also has a 34 px round **link toggle** (r=17, accent when on, LINK icon 16). Defaults: Line 1 linked, Line 2 not.
  - Album art: toggle, default ON, plus a link toggle, default OFF.
  - Badge (enabled only with art): dropdown None / Artist's picture / App icon. Default None.
  - Line 3 (enabled only with art): dropdown. Default Album.
  - Time: toggle, default ON.
- Section "Discord buttons" (note):
  - Buttons: toggle, default ON.
  - First button and Second button: dropdowns None / Song / Artist / Album / Listen together. Defaults Song and None.
- All of it persists as JSON key `discord` (mod.rs:1110/2647). Defaults are in discord.rs:165-182.

### 4.17 General (pages.rs:2354-2358)

Section "Language" (`settings_language`, pages.rs:3326-3337):
- `settings-language`: language dropdown 210 (popup 260, list 320). The first option is "System ({language})" (`settings-language-system`), then every `i18n::LANGUAGES` locale name.
- Key `language` ("" = system) (mod.rs:2610). Takes effect after a restart (restart reason).

Section "Song info" (`settings_song_info`, pages.rs:3378-3418):
- `settings-song-info-language`: dropdown 210 over `locale::LANGUAGES`.
- `settings-song-info-country`: dropdown 210 over `locale::COUNTRIES`, named by `i18n::country_name`.
- Keys `content_language` (hl) and `content_country` (gl) (mod.rs:1078/2600-2601).
- A change calls `set_locale()`: `backend.set_locale`, clears search, mood and lists, re-requests Home and `Req::Library` (playback.rs:970-981).

Section "Window" (`settings_window`, pages.rs:3421-3510):

| Label id | Control | Default | Key | Android |
|---|---|---|---|---|
| `settings-open-on` | dropdown 200: Home, Explore, then "Library › {tab}" for Playlists, Saved, Songs(liked), Albums, Artists, Podcasts (only listed if podcasts are on or it's current), History, Uploads, Downloads (`START_PAGES`, mod.rs:151-171) | Home | `start_page` = home/explore/library/songs/liked/albums/artists/podcasts/history/uploads/downloads (1085/2637) | keep |
| `settings-close-to-tray` | toggle; `tray_error` shown below in `regular 12.5 RED` | OFF | `close_to_tray` (1267/2631) | **drop** (Android keeps playing via the foreground media service) |
| `settings-tray-click-plays` (only with close-to-tray, not on Linux) | toggle | OFF | `tray_click_plays` (1272/2633) | **drop** |
| `settings-autostart` (only if `autostart::supported()`) | dropdown 200: Off / In a window / Minimized / In the tray (`settings-autostart-*`); error shown below | Off | `autostart` off/window/minimized/tray (1268/2632) → `set_autostart` (integrations.rs:427-443; Tray also forces close_to_tray) | **drop** |
| `settings-song-notifications` (only if `notify::SUPPORTED`; disabled with `-unavailable` text if not available) | toggle | OFF | `song_notifications` (1280/2635) | **drop** (the Android media notification is always present) |
| `settings-collapse-sidebar` | toggle showing `shell::is_rail(app)`; a flip toggles `sidebar_collapsed` | OFF | `sidebar_collapsed` (1290/2638) | **drop** (phone uses bottom nav or a drawer) |

On Android the Window section reduces to just "Open on". Keep the section title, or rename it to "Startup" (that needs a new string).

### 4.18 Downloads (`settings_downloads`, pages.rs:2791-2878)

- Section note: `settings-downloads-note`.

| Label id | Control | Default | Key | Effect / Android |
|---|---|---|---|---|
| `settings-download-folder` (description = the folder path) | pill "Change" + 6 px + pill "Open" (FOLDER_OPEN) | `downloads::default_folder()` | `download_dir` ("" = default) (1061/2603) | `downloads::pick_folder`, `open_folder`. **Android:** SAF `ACTION_OPEN_DOCUMENT_TREE` for Change; drop Open, or use a share/open intent. |
| `settings-download-liked` | toggle | OFF | `download_liked` (1191/2680) | `keep_downloaded(LIKED_MUSIC, on)` (collections.rs:356) |
| `settings-folder-per-list` | toggle | OFF | `download_folder_per_list` (1062/2604) | `downloads::set_per_list` |
| `settings-file-lyrics` | dropdown 160: Timed / Words only / None (`settings-file-lyrics-synced/-plain/-off`) | Timed | `download_lyrics` synced/plain/off (downloads.rs:113-134; mod.rs:1063/2605) | `downloads::set_file_lyrics` |
| `settings-file-format` | dropdown 160: AAC (.m4a) / Opus (.opus) | AAC | `download_format` aac/opus (downloads.rs:138-158; 1064/2606) | `downloads::set_format` |
| `settings-no-opus` (only when the format is Opus) | dropdown 160: Save it as AAC / Skip it | Save as AAC | `download_opus_only` (1065/2607) | `downloads::set_opus_only` |

### 4.19 Keyboard shortcuts (pages.rs:2360-2363). **Android: hide the tab**, or show only when a hardware keyboard is attached.

System-wide shortcuts section (`hotkeys::settings_section`, hotkeys.rs:170-238): **drop on Android**. Title `extra-system-shortcuts`, note `-desc`.
- Wayland or unavailable: a single row `extra-unavailable-here` with `extra-shortcuts-wayland` or `-blocked`.
- Otherwise, one 52 px row per `Cmd::ALL`: Play/pause, Next song, Previous song, Volume up, Volume down, Recognize song (hotkeys.rs:28-37).
  - Label `regular 14`, moved up 9 px when there's a detail line.
  - Detail line: "Another app may be using this" in RED and/or a "Reset" link (`regular 12.5`).
  - Right side: pill "Change", 14 px, then keycaps.
- Defaults `shift+alt+P/N/B/=/-`, and Recognize is unset (hotkeys.rs:54-67).
- Persisted by `Bindings::save` to a **file**.
- "Change" opens a capture modal (hotkeys.rs:100-167):
  - Width `min(400, w − 48)`, padding 26/26/24/22, title `bold 22`, prompt `regular 13`, held keys `semibold 17`, error `regular 12.5 RED`, Cancel pill.
  - Requires Ctrl/Alt (or Cmd/Option on macOS) to be held.

In-window shortcuts list (`settings_shortcuts`, pages.rs:3864-3906):
- Each row is 44 px: the label in `regular 14` and keycaps right-aligned.
- Rows:

| Action (label id) | Keys |
|---|---|
| Play / pause | Space |
| Next / previous song | Ctrl + → / ← |
| Volume up / down | Ctrl + ↑ / ↓ |
| Back / forward 5 seconds | ← / → |
| Like / unlike | + |
| Command palette | Ctrl + K |
| Search | Ctrl + F |
| Find in a song list | Ctrl + Shift + F |
| Lyrics and now playing | L |
| Show / hide queue | Q |
| Full screen | F / F11 |
| Video fill | Z |
| Mini player on / off | Ctrl + M |
| Back / forward | Alt + ← / → |
| Back / forward with the mouse | Side buttons |
| Refresh | F5 / Ctrl + R |
| Zoom in / out | Ctrl + + / − |
| Zoom back to 100% | Ctrl + 0 |
| Leave | Esc |

### 4.20 Advanced (pages.rs:2364-2369)

Section "Advanced" (`settings_advanced`, pages.rs:3513-3560). **Every row is desktop-only; drop the section on Android.**
- Linux only: `settings-title-bar` dropdown 120: Automatic / Onii-Sound's / System's. Saved to the **file** `titlebar` (titlebar.rs:52-86). Restart.
- `settings-draw-with` {api}: toggle, description `extra-renderer-desc`. Saved via `renderer::save` (**file**). Restart.
- Windows only: `settings-disable-rtss`. Saved via `rtss::save` (**file**). Restart.

Section "Network" (`network`, pages.rs:3978-4112). **Keep on Android.**

| Label id | Control | Default | Persistence | Effect |
|---|---|---|---|---|
| `settings-backup-stream` | toggle | OFF | `backup_stream` (1072/2584) | `backend.set_backup_stream` |
| `settings-proxy` | dropdown 220: "Use Windows settings" / "Use system settings" (`settings-proxy-use-system[-system]`), "No proxy" (`settings-proxy-off`), "Custom" | the active proxy | **File** via `proxy::save` (proxy.rs:27-70). System/Off are saved when picked; Custom when Save is pressed. | Restart needed (restart reason) |
| (System) `settings-windows-proxy` / `settings-system-proxy` | info row; description re-read every 2 s: `settings-proxy-windows-uses{proxy}` / `-windows-none` / `-environment-sets{proxy}` / `-environment-none` (proxy redacted) | | | **Android:** read the system HTTP proxy (`System.getProperty("http.proxyHost")`) |
| (Custom) | 12 px; text field "Address" (`settings-address`, hint `http://127.0.0.1:8080 or socks5://user:pass@host:1080`, literal); 10 px; pill "Save" (primary while unsaved) or "Saved", 8 px, note `settings-proxy-password-note[-system]` (`regular 12.5 text_dim`); 12 px | | | |
| errors | `proxy_error` in `regular 12.5 RED`, then 8 px | | | |
| `settings-test-connection` | pill "Test" (`settings-test`), loader while checking | | | Spawns `proxy::test(setting)`. Description: `settings-proxy-test-desc`, then "Checking…", then `settings-test-working{ms}` or `settings-test-failed{error}` (pages.rs:4086-4111) |

- Backup-stream reveal (pages.rs:3985-3999): when `reveal_backup_setting` is set, the toggle scrolls to center and takes focus. For `HIGHLIGHT_SECS = 3` it then pulses: a 2 px accent outline around `toggle.expand(4)` with radius h/2 + 4. Alpha = `(0.2 + 0.8·(0.5 + 0.5·cos(elapsed·2π))) × min(remaining/secs(0.25), 1)`, i.e. a 1 Hz pulse that fades out over the last 0.25 s.

Section "Storage" (`settings_storage`, pages.rs:2881-2900). **Keep.**
- Row "Cache" (`settings-cache`). Description: the size (`settings-size-mb/gb/under-mb`), "Measuring…" or "Clearing…".
- Pill "Clear cache" opens the confirm dialog (`Dialog::ConfirmClearCache`, dialogs.rs:104-116; title `dialog-clear-cache-title`, buttons Clear / Clear cache).
- On finish, toast `settings-cache-cleared{size}`.

### 4.21 About (pages.rs:2370-2376)

Section "Updates" (`settings_updates`, pages.rs:3746-3861). **Android:** keep the layout only if the app ships its own APK updater. Otherwise show just "Version" (Play Store updates).

| Label id | Control | Default | Key | Effect |
|---|---|---|---|---|
| `settings-automatic-updates` (description `-desc` or `-desc-packaged`) | toggle (disabled unless an installed build) | ON | `auto_update` (1261/2611) | `tick_updates` checks 8 s after launch, then every 6 h (integrations.rs:361-395) |
| `settings-update-channel` (not in Flatpak; description `extra-channel-release-desc`) | dropdown 140: Stable / Nightly | follows the build | `update_channel` stable/nightly (1264-1266/2612) | `set_update_nightly` → `updater.set_nightly` + check (integrations.rs:399-411) |
| `settings-status` | description = state text. Control by state: Ready → primary pill "Restart to update" (SPARKLES); Available → primary pill "Download" (opens the URL); Checking/Downloading → loader; else pill "Check now" | | | `restart_to_update`, `u.check()` |
| `settings-another-copy` (Linux only) | info | | | |
| "What's new in {version}" | 26 px disclosure row: chevron (right/down) 16 px at x+8, `semibold 14` text at x+24; open by default when an update is ready. Body indented 24 px: `notes::show(md, 13.5)` + GitHub link. Hidden while searching. | | | |

Status strings: `settings-updates-dev-build`, `-checking-for-updates`, `-up-to-date{version}`, `-update-downloading{version,percent}`, `-update-ready`, `-update-available{version,step}`, `-update-rate-limited{minutes}` (plural), `-update-failed{error}`, `-version{version}`.

Section "About" (`settings_about`, pages.rs:3909-3960):
- Row "Onii-Sound {build_version}" with description `settings-about-tagline`. Control: pill "Copy" (COPY).
  - **Double-clicking the row** (not on the pill; both clicks must land on the row) also copies. Tooltip `settings-copy-version-tip`. Toast `settings-version-copied`.
  - **Android:** use long-press instead of double-click.
- Row "Log files" (`settings-log-files`): pill "Open" opens the data dir. **Android:** share the log file through the share sheet.
- Credits, info rows with no control:
  - Lyrics → `settings-about-lyrics-sources`
  - Themes → `-themes-credit`
  - Background → `-background-credit`
  - Fonts and icons → `-fonts-credit`

Sign-off (`settings_sign_off`, pages.rs:3963-3975; not shown while searching):
- 40 px space, then a 96 px block, all centered:
  - the app icon 44×44 at top+22
  - "Onii-Sound" `bold 17` at top+58
  - `settings-downloads-and-counting{count,shown}` (thousands with commas) or "Counting downloads…" in `regular 13 text_dim` at top+82

### 4.22 Desktop-only summary for Android

| Setting / tab | Android action |
|---|---|
| Mini player tab | Hide. Optionally a new "Picture-in-picture for videos" toggle. |
| App icon tab | Map to launcher alias icons; drop the taskbar preview. |
| Discord tab | Hide. |
| Keyboard shortcuts tab (both sections) | Hide, or show only with a hardware keyboard. System-wide shortcuts: drop. |
| Advanced section (title bar, renderer, RTSS) | Drop. |
| Restart reasons | Keep language and proxy only. |
| Window: close to tray, tray click, autostart, song notifications, collapse sidebar | Drop. Keep "Open on". |
| Appearance: window material, classic title bar, centered search bar, smooth scrolling | Drop or hide. |
| Appearance: zoom | Map to an app UI scale. |
| Appearance: font list | Keep bundled fonts; drop "Installed on this PC". |
| Accent: From file | Drop. |
| Accent: System | Map to Material You. |
| Connections: Stream Deck | Drop. |
| Downloads: Open folder, Log files Open | Use share/open intents. |
| Play on: "This computer" | Becomes "This phone" (new string). |
| Find speakers hint | Rewrite as permission text. |
| Keep screen on | `FLAG_KEEP_SCREEN_ON`. |
| Lyrics full frame rate | Request a high refresh rate. |
| Hover tooltips (`on_hover_text`) | Long-press. |
| Hover fills | Pressed state. |
| Double-click (sliders' home, EQ band reset, About copy) | Double-tap. |
| `/` and Esc in the search box | Drop; use Back. |

---

## 5. Dialogs and feature screens

All paths are relative to the repo root. `tr!` ids are quoted with their en-US text from `locales/en-US/*.ftl`. Sizes are egui points (treat 1 pt = 1 dp on the phone). `corner(px)` = `round(px * menu_radius / 14)` clamped 0..32 (src/theme.rs:740); `menu_radius()` = theme `menu_radius` or `max(panel_radius, 12)` (src/theme.rs:722), which is 12 with the bare struct default (`panel_radius: 8.0`, src/preset.rs:1920; `corner(10)` = 9, `corner(8)` = 7) but **14 with the shipped default theme `ytm-rs`** (`panel_radius: 14`), where `corner(px)` = px. Animation helpers: `anim_bool(id, on, secs)` runs over `secs * speed() * fade()` where `speed() = 0.65 / AnimationSpeed` (src/theme.rs:827, 853), eased by `ease_out` (cubic, `1-(1-t)^3`, src/theme.rs:815), or `ease_back` when the theme sets `controls.spring` (src/theme.rs:906-917). So a written `0.15` is about 0.0975 s at default speed.

### 5.1 Shared dialog chrome (every modal card)

- Container: `egui::Modal` with frame `notes::surface()` and backdrop `theme::shade(0.55)` (black at 55%) (src/ui/dialogs.rs:185, 361, 801, 828). Centered in the window (egui `Modal::default_area` anchor CENTER_CENTER).
- `notes::surface()` (src/ui/notes.rs:239-250):
  - Fill: light mode `theme::surface_fill()` = rgb(252,251,253) unless the theme overrides it (src/theme.rs:132); dark mode = theme `menu_color` at alpha `menu_look.dialog_alpha` or `menu_look.alpha`, forced to at least 0.85 unless the frosted-glass shader is live, falling back to gray 28.
  - Stroke 1 px `rule_color` (gray 44 dark, gray 222 light), or none if the theme draws `dialog_bottom_line`.
  - Corner radius `theme::menu_radius()` (12 by default).
  - Shadow offset (0, 24), blur 70, spread 0, color black 55%.
- `widgets::modal_extras(ctx, id)` (src/ui/widgets.rs:1137-1149): frosted-glass blur behind the card rect when the theme has `glass.dialog`; an extra 1 px bottom hairline when the theme has `dialog_bottom_line`.
- Card width: `min(440, window_width - 48)` for Add to playlist / New / Edit / duplicates / Collaborate / Song info / Description / Download (src/ui/dialogs.rs:186, 802); `min(400, window_width - 48)` for the red confirms and the backup-stream prompt (src/ui/dialogs.rs:362, 829).
- Inner padding: left 26, right 26, top 24, bottom 22 (src/ui/dialogs.rs:187, 363, 803, 830). `item_spacing = (0, 0)`, so all vertical gaps are explicit `add_space`.
- Heading: `theme::bold(22.0)`, `theme::text()` (src/ui/dialogs.rs:189). Then 18 pt gap (10 pt in `confirm` and the backup prompt) (src/ui/dialogs.rs:190, 833, 365).
- Body text: `theme::regular(14.0)`, `theme::text_dim()`, wrapped and selectable (src/ui/dialogs.rs:312, 834).
- Button row (`dialog_buttons`, src/ui/dialogs.rs:607-628): right-to-left, 10 pt gap. Rightmost is the primary: height 38, width = label width + 40, radius 19 (full pill), fill = accent mixed toward white by 12% on hover (hover fade `anim_bool 0.15`), label `semibold(14)` in `on_fill(accent)` (dark gray 15 or white, whichever contrasts more, src/theme.rs:791). Disabled: fill alpha 0.35, label alpha 0.6, no click sense, no hand cursor. Then the optional middle pill, then "Cancel" (`ui-cancel` = "Cancel") as a secondary `widgets::pill`.
- `widgets::pill` (src/ui/widgets.rs:563-626): height 38, width = text + 36 (+24 if it has an icon), radius 19. The icon is 17 pt at x+18+8. Primary pill: accent fill if the theme sets `controls.accent_primary`, else near-white (gray 240 to white on hover) with gray 12 text in dark mode (text color to black on hover with white text in light mode). Secondary: `glass(button_fill + button_hover*h)`, optional outline. Pressed: rect shrinks by `(1 - press_scale) * 10`. Focus ring when focused.
- `done_button` = a lone right-aligned primary pill "Done" (`ui-done`) (src/ui/dialogs.rs:681-683).
- `field_label` = `semibold(13)` `text_dim`, then 8 pt (src/ui/dialogs.rs:480-483).
- Dismissal (`draw_active_dialog`, src/ui/dialogs.rs:334-339): `modal.should_close()` (egui: click on the backdrop, or Escape while it is the top modal) or Escape anywhere closes the dialog with no action. The app-level Escape handler skips while a modal is the top layer (src/ui/actions.rs:734-735). Arrow-key seeking is suppressed while any dialog or download confirmation is open (src/ui/actions.rs:631, 671-673).
- Open animation: none of the app's own. The egui Area under the Modal fades in over `style.animation_time = 0.18 * speed() * fade()` (about 0.117 s at default speed, src/theme.rs:873-876). The backdrop shows at once. Closing is instant (the `Dialog` is dropped).
- One dialog at a time: `App.dialog: Option<Dialog>` (enum at src/ui/mod.rs:353-374). Download confirmations and the backup-stream prompt only draw when `dialog` is None (src/ui/dialogs.rs:84-101). Draw order each frame: `draw_dialog`, palette, hotkey capture, What's new card, release notes, search suggestions, recognize card, toast (src/ui/mod.rs:2485-2492).
- Each dialog kind gets its own egui area id (`("playlist-dialog", key, kind#)`), keyed per song for Song info and per text for Description, so a smaller dialog doesn't inherit a taller cached size (src/ui/dialogs.rs:160-182).

Phone mapping (all dialogs): render as a bottom sheet (drag handle, swipe-down = dismiss, scrim black 55%, top corners `menu_radius`, same 26/24/22 padding, full width up to 440 dp centered on tablets). Backdrop tap = dismiss, hardware Back = Escape. Keep the 38 dp buttons but give them 48 dp touch targets. Confirms (red destructive) can be centered Material alert dialogs at `min(400, w-48)` instead. The fade can become a sheet slide-up (Reanimated `withTiming` ~220 ms, `Easing.out(Easing.cubic)`), with the scrim fading over about 117 ms to match.

### 5.2 Confirm: Clear cache / Delete playlist / Delete upload (`confirm`)

Source: `confirm()` src/ui/dialogs.rs:825-858. Width `min(400, w-48)`, padding 26/26/24/22.

| Dialog | Opened by | Heading | Body | Red button label | a11y name |
|---|---|---|---|---|---|
| `Dialog::ConfirmClearCache` | Settings › Storage "Clear cache" (src/ui/pages.rs:2896) | `dialog-clear-cache-title` "Clear cache?" | `dialog-cache-freed-size` "This frees up { $size }." when the size is known (`storage.known()`), else `dialog-cache-frees-space` "This frees up space." (src/ui/dialogs.rs:105-108) | `settings-clear` "Clear" | `settings-clear-cache` |
| `Dialog::ConfirmDelete{id,title}` | collection More options › Delete (`Action::DeletePlaylist`, src/ui/actions.rs:443-446) | `dialog-delete-playlist-title` "Delete playlist?" | `dialog-delete-playlist-body` "“{ $title }” will be removed from your YouTube Music library. This can't be undone." | `ui-delete` "Delete" | `dialog-delete-playlist` |
| `Dialog::ConfirmDeleteUpload{entity,title}` | song menu › "Delete upload" on an upload (`Action::DeleteUpload`, src/ui/actions.rs:438-442; menu src/ui/widgets.rs:1421-1426) | `dialog-delete-upload-title` "Delete upload?" | `dialog-delete-upload-body` "“{ $title }” is deleted from your YouTube Music uploads. This can't be undone." | `ui-delete` | `dialog-delete-upload` |

- Layout: heading `bold 22`, 10 pt, body `regular 14 text_dim`, 22 pt, then a right-to-left row with a 10 pt gap: the red button (height 38, width text+40, radius 19, fill lerp rgb(214,40,57) to rgb(236,56,72) on hover `anim_bool 0.15`, white `semibold 14` label), then a "Cancel" pill (src/ui/dialogs.rs:836-851).
- Escape or backdrop click = Cancel (src/ui/dialogs.rs:854-856). No Enter handling.
- Results:
  - Clear cache: `App::clear_cache` (src/ui/mod.rs:1926-1930) clears `storage`, keeping a downloading or ready update. Local only, no backend request.
  - Delete playlist: `delete_soon(id)` (src/ui/undo.rs:144-151) removes the card at once, leaves the playlist's page, and shows an Undo toast "Playlist deleted" (`status-playlist-deleted`). `Req::DeletePlaylist(id)` (src/backend.rs:152) goes only when the undo settles (src/ui/undo.rs:30). Backend: src/backend.rs:1884-1890 answers `Resp::PlaylistChanged{change: Deleted}` or `Resp::DeleteFailed{error}` (src/backend.rs:597). The UI reloads the library and toasts the error (src/ui/responses.rs:686-690).
  - Delete upload: `Req::DeleteUpload{entity,title}` at once (src/ui/dialogs.rs:138). Backend src/backend.rs:1891-1897 answers `Resp::UploadDeleted(Vec<Track>)`, which replaces `uploads` and toasts "Deleted from your uploads" (`status-upload-deleted`, src/ui/responses.rs:365-368), or `Resp::DeleteFailed`.
- Phone: Material alert dialog with a destructive (red) confirm button.

### 5.3 Add to playlist (`Dialog::PickPlaylist`)

Opened by `Action::AddToPlaylist(Vec<Track>)` (src/ui/actions.rs:347-359). Signed out, it toasts `status-sign-in-edit` "Sign in to edit playlists" and opens nothing. Entry points:
- song menu "Add to playlist" (src/ui/widgets.rs:1265, 1353)
- selection bar (src/ui/pages.rs:544)
- queue header "Save queue" icon (src/ui/shell.rs:2766-2768, all queue songs once)
- recognize card (src/ui/recognize.rs:410)
- now playing options icons row

The mini player intercepts it and shows its own inline list instead (src/ui/mini.rs:2213-2221, see the menus section).

State: `tracks`, `query: String`, `ticks: Ticks` (src/ui/mod.rs:355). One song: `Req::PlaylistsWith(video_id)` is sent and `Ticks::new(Membership::Asking)` is used. Several songs: `Membership::AddOnly` (src/ui/actions.rs:350-357).

Layout (src/ui/dialogs.rs:192-253), heading `ui-add-playlist` "Add to playlist":
1. "New playlist" row: `dialog_row` with glyph `LIST_PLUS`, label `ui-new-playlist` "New playlist". Clicking it pushes `Action::NewPlaylist(tracks)` and closes this dialog, which then opens New playlist with the same tracks (src/ui/dialogs.rs:193-196).
2. 6 pt, `pages::divider` (1 pt line, `glass_panel(0.07)`, src/ui/pages.rs:4906-4909), 6 pt.
3. Search field `search_field(ui, query, 38.0)` (src/ui/dialogs.rs:525-544): full width × 38, radius 19 (height/2), fill `glass(0.08)`. Search icon 15 pt `text_dim` at x+18. TextEdit from x+34 to right-12, inset 3 vertically, `regular 14`, hint `dialog-search-playlists` "Search your playlists" in `text_faint`. Takes focus automatically when nothing else has focus. Returns `changed`.
4. 6 pt, then a vertical ScrollArea. Height `tall = clamp(window_h - 300, 120, 340)`, used as both min and max scrolled height, `auto_shrink [false, true]` (src/ui/dialogs.rs:209-215). When the query changes, the scroll resets to 0.
5. Rows: `playlists_to_add_to(query)` (src/ui/collections.rs:145-154) = the library's playlists, pinned first, only ids starting with `PL` (your own editable playlists), filtered by `find::has_words(title, query)`. Each row is `dialog_row` with cover thumbs and a tick box, inside `push_id(id)`.
6. No results: if `cards.is_empty() && !query.trim().is_empty()`, 10 pt then `nav-no-results` "No results" (`regular 14 text_dim`) (src/ui/dialogs.rs:246-249). With an empty library and an empty query, the list is just empty (no message).
7. 18 pt, then "Done" (`done_button`). There is no Cancel: each tick applies at once (src/ui/dialogs.rs:250-252).

`dialog_row` (src/ui/dialogs.rs:756-790):
- Height 52, full width. Hover fill `glass(0.08*h)` radius `corner(10)`, h = `anim_bool 0.12`. Hand cursor.
- Art: 40×40 centered at x+28, radius `corner(6)`, `paint_cover`. A glyph row draws a `glass_panel(0.1)` square with an 18 pt icon instead.
- Label at x = art.right+14, y = center-9, `semibold 14`, `text`, truncated to the space before the tick.
- Tick box: 20×20 centered at right-22, radius 6. Off: 1.5 px stroke `text_dim`. On: filled `text()` with a 14 pt `CHECK` in `on_text()`. on/off fade `anim_bool 0.15`. Alpha 0.4 while `Tick::Unknown` (still asking YouTube). The label is clipped 12 pt left of the box.

Tick semantics (`Ticks`, `Membership`, `Tick`; src/ui/dialogs.rs:687-752):
- `Membership::Asking`: waiting for `Resp::PlaylistsWith`. Unticked rows show `Unknown` (faint box).
- `Known`: `on` = every playlist that has the song (from YouTube) plus ones ticked here. Unticking removes the song.
- `AddOnly`: several songs, or YouTube didn't answer. Ticked rows show `Stays`: checked, and a click does nothing.
- Click on `Off`/`Unknown`: if one song and an Undo for removing that song from this playlist is pending (`removal_pending`), call `self.undo()` (re-tick = Undo). Otherwise `add_to_playlist(id, tracks, Duplicates::Ask)`. Then insert into `on` (src/ui/dialogs.rs:222-233).
- Click on `On` (Known): remove from `on` and `untick(id, track)` (src/ui/collections.rs:90-109). That removes the song's rows locally and shows an Undo toast `status-removed-playlist`. `Req::RemoveFromPlaylist` is sent when the undo settles (src/ui/undo.rs:29).
- Press-held guard: a pointer press that started while `Asking` doesn't untick on release (`held`, src/ui/dialogs.rs:203-208, 234, 245).

Backend:
- `add_to_playlist` (src/ui/collections.rs:74-85): optimistic local add (`lists.added`), card count sync, kept-download handling, then `Req::AddToPlaylist{playlist_id, tracks, duplicates}` (src/backend.rs:144). Handler src/backend.rs:1844-1855:
  - `Ok(true)`: `Resp::AddedToPlaylist{error: None}`, then `on_playlist_changed(Added)` (src/ui/responses.rs:703-706).
  - `Ok(false)`: `Resp::AlreadyInPlaylist{id, tracks}`, then `already_in_playlist` (src/ui/collections.rs:112-142). This opens Confirm duplicates or toasts.
  - `Err`: `Resp::AddedToPlaylist{error: Some}`. The tick is removed again, the local add is undone, the list reloads and the error shows (src/ui/responses.rs:719-733).
- `Req::PlaylistsWith(video_id)` (src/backend.rs:146, handler 1856-1859) answers `Resp::PlaylistsWith{video_id, ids: Option<HashSet>}`, then `ticks.answered(ids)` if the dialog is still open for that one song (src/ui/responses.rs:711-717).
- `Resp::RemoveFailed{id, video_ids}`: `ticks.put_back(id)` (src/ui/responses.rs:691-702). An Undo of a removal also re-ticks it (src/ui/undo.rs:227-236).
- `Resp::AddedToPlaylist` toasts and other feedback are covered in §8.3.

Phone: a full-height bottom sheet (snap 60% / 92%). The search field is sticky at the top, the list is a FlashList, and the 52 dp rows keep their tick boxes (or use a Material checkbox). Keep "New playlist" as the first row and "Done" in a sticky footer. The keyboard should not open automatically on phones (desktop autofocuses, src/ui/dialogs.rs:540-542), or should open only once the user taps search. That is a deliberate adaptation; mark it for review.

### 5.4 New playlist (`Dialog::NewPlaylist{title, tracks}`)

Opened by `Action::NewPlaylist(tracks)` (src/ui/actions.rs:398-401). Signed out, it toasts `status-sign-in-create` "Sign in to create playlists". Entry points:
- Add to playlist's first row (with tracks)
- Library › Playlists "New playlist" pill (src/ui/pages.rs:1847-1849)
- sidebar "+" (src/ui/shell.rs:768-774)
- command palette (src/ui/palette.rs:502)

Layout (src/ui/dialogs.rs:254-267), heading `ui-new-playlist` "New playlist":
- `text_field(label "Name" (dialog-name), title, single-line, hint "My playlist" (dialog-my-playlist))`. It is focused whenever nothing else has focus.
- 8 pt, then `dialog-private-desc` "Private · only you can see it" (`regular 12.5`, `text_faint`).
- 24 pt, then `dialog_buttons(primary "Create" (ui-create), enabled = !title.trim().is_empty())`.

`text_field` (src/ui/dialogs.rs:547-565), shared with Edit playlist:
- `field_label`, then a box of full width × 42 (single-line) or 96 (multiline, `desired_rows 4`). The TextEdit is inset (14, 4) single-line or (14, 10) multiline, `regular 14`, frameless, hint in `text_faint`.
- Background: fill `glass(0.08 + 0.03*focus)`, 1 px inside stroke `glass(0.06 + 0.18*focus)`, radius `corner(10)`. `focus` = `anim_bool 0.15` on `has_focus`.

Interaction:
- Enter (single-line: the field loses focus and Enter is pressed) or a click on Create, with a non-blank title, sends `Req::CreatePlaylist{title: trimmed, video_ids}` (src/backend.rs:139). The dialog closes at once, without waiting.
- Cancel, Escape or a backdrop click closes.
- Validation: blank or whitespace-only title disables Create (alpha 0.35).

Backend: src/backend.rs:1804-1812 calls `create_playlist` (0 or 1 song) or `create_playlist_with` (many) and answers `Resp::PlaylistCreated{id, songs}` (src/backend.rs:591). The UI requests the library again, toasts `status-playlist-created` "Playlist created" or `status-new-playlist-tracks` "Tracks added to new playlist: { $count }", and navigates to `Page::Playlist(id)` (src/ui/responses.rs:661-668). An error comes through `Resp::Error` and a toast.

Phone: bottom sheet with an autofocused TextInput (`returnKeyType="done"`, `onSubmitEditing` = Create), KeyboardAvoidingView. Create is disabled while blank.

### 5.5 Edit playlist (`Dialog::EditPlaylist{id, title, description, privacy, thumbs, cover}`)

Opened by `Action::EditPlaylist` from collection More options › "Edit" (`ui-edit`, own playlists only; src/ui/pages.rs:1361). It prefills title and description from the current collection, sets `privacy: None` (unchanged) and `cover: None`, and resets `picked_cover` (src/ui/actions.rs:403-415).

Layout (src/ui/dialogs.rs:268-309), heading `dialog-edit-playlist` "Edit playlist":
1. Picture (`cover_picker`, src/ui/dialogs.rs:497-521):
   - `field_label` "Picture" (`dialog-picture`), then a row 88 high.
   - Cover 88×88, radius 8 (passed straight in, not `corner`): the picked JPEG, an empty placeholder if Removed, else the current thumbs.
   - Buttons start at art.right+18, left-to-right, 8 pt gap: pill "Change picture" (`dialog-change-picture`, icon UPLOAD), then pill "Remove" (`dialog-remove-picture`), which is hidden once the picture is set to Removed.
2. 16 pt, then `text_field` "Name" (`dialog-name`), hint "Playlist name" (`dialog-playlist-name`).
3. 16 pt, then `text_field` "Description" (`dialog-description`), multiline 96 high, hint "Add an optional description" (`dialog-optional-description`).
4. 16 pt, then `field_label` "Visibility" (`dialog-visibility`), then `privacy_picker` (src/ui/dialogs.rs:568-592):
   - Segmented track: full width × 38, fill `glass(0.08)`, radius `corner(10)`.
   - 3 segments (PRIVATE "Private", UNLISTED "Unlisted", PUBLIC "Public"): width `(w-6)/3`, inset 3, height 32, radius `corner(8)`.
   - Selected fill lerps to `text()` (`anim 0.15`). Hover fill `glass(0.06*h)` (`anim 0.12`).
   - Label `semibold 13`: `text` at 70% alpha (100% hovered), or `on_text` when selected.
   - Clicking the selected segment deselects it (None = keep the current setting).
   - When None, 8 pt then `dialog-visibility-prompt` "Unchanged. Pick one to change who can see it." (`regular 12.5 text_faint`).
5. 26 pt, then `dialog_buttons(primary "Save" (settings-save), enabled = !title.trim().is_empty())`.

Picking a cover:
- `pick_cover` (src/ui/account.rs:25-34) opens an `rfd` native file dialog on a thread, title "Change picture", filter Images jpg/jpeg/png/webp. It reads the file, converts it with `crate::art::playlist_cover` to a JPEG, and stores `(playlist_id, Result)` in the `picked_cover` mutex.
- The dialog polls the slot each frame (src/ui/dialogs.rs:269-283). `Ok` gives a fresh `bytes://playlist-cover-N.jpg` URI (`PICKS` counter, src/ui/dialogs.rs:487) and forgets the previous picked image. `Err` toasts `status-picture-unreadable` "Couldn't read that picture. Try a JPEG, PNG or WebP."
- On close, the picked image is forgotten (src/ui/dialogs.rs:337-339).

Save sends `Req::EditPlaylist{id, title: trimmed, description, privacy, cover: Option<CoverChange::{Set(jpeg)|Remove}>}` (src/ui/dialogs.rs:300-307; src/backend.rs:141). Backend src/backend.rs:1813-1843:
- `edit_playlist` first, then the cover (upload blob, then set, or remove).
- A cover failure still sends `Resp::PlaylistChanged{Updated}` and then `Resp::Error("…Change picture…")`.
- Success: `Resp::PlaylistChanged{id, change: Updated}`, handled by `on_playlist_changed` (src/ui/responses.rs:1013, see §8.3).

No Enter handling (multiline). Escape, backdrop or Cancel discards.

Phone: a full-screen modal (form-like), with Save in the header (disabled while the name is blank) and Cancel/Back on the left. Change picture uses `expo-image-picker` (library; camera optional), then JPEG conversion through the Rust `art::playlist_cover` via FFI. Visibility is a 3-segment control.

### 5.6 Already in the playlist (`Dialog::ConfirmAddDuplicates{playlist_id, playlist_title, tracks, duplicates}`)

Opened by `already_in_playlist` on `Resp::AlreadyInPlaylist` (src/ui/collections.rs:112-142):
- `duplicates` = the one song's title. For several songs: the titles found in the playlist if it's loaded in full, else empty.
- `playlist_title` comes from library or sidebar cards, else the loaded list.
- It opens if no dialog is open and the mini player isn't busy. It also replaces an open Add to playlist dialog whose track set equals these `tracks` and has more than 1 song.
- Otherwise it toasts `status-not-added-duplicates` ("Not added: it's already in “{ $title }”" / "Nothing added: some of these songs are already in “{ $title }”").
- Signing in or out closes it (src/ui/responses.rs:1098-1100).

Layout (src/ui/dialogs.rs:310-326), heading `dialog-add-duplicates-title` "Already in the playlist":
- Body: `duplicates_body` (src/ui/dialogs.rs:596-603). With no names: `dialog-add-duplicates-some` "Some of these songs are already in “{ $title }”. Add them anyway?". Otherwise `dialog-add-duplicates-body` with the first 3 titles joined by ", " and `more` = count-3 (plural forms in locales/en-US/dialogs.ftl:48-55).
- 22 pt, then buttons. More than 1 track: primary "Skip duplicates" (`dialog-skip-duplicates`) = `Duplicates::Skip`, middle "Add anyway" (`dialog-add-anyway`) = `Duplicates::Add`, Cancel. One track: primary "Add anyway", Cancel.
- Either choice calls `add_to_playlist(id, tracks, how)` (re-sends `Req::AddToPlaylist` with the new `duplicates`) and closes.

Phone: alert dialog with 2 or 3 buttons (stacked vertically if they don't fit).

### 5.7 Collaborate (`Dialog::Collaborate{id, info, busy, confirm_off}`)

Opened by `Action::Collaborate` from collection More options › "Collaborate" (own playlists, src/ui/pages.rs:1362). It sends `Req::Collaboration(id)` and opens with `info: None, busy: true` (src/ui/actions.rs:417-422).

Heading `ui-collaborate` "Collaborate". Body `collaborate_dialog` (src/ui/dialogs.rs:406-477):
- Loading (`info` None): "Loading…" (`ui-loading`, `regular 14 text_dim`), 24 pt, "Done".
- Confirm off (`confirm_off`): `dialog-stop-collaboration` "Turn off collaboration?" (`semibold 15 text`), 6 pt, `dialog-stop-collaboration-desc` "Collaborators will be removed from the playlist. Songs they added stay." (`regular 13 text_dim`), 24 pt, then `dialog_buttons("Turn off" (dialog-turn-off), enabled !busy)`. OK sends `CollabChange::Collaborate(false)`. OK or Cancel returns to the main view.
- Main view (all inside `add_enabled_ui(!busy)`; disabled rows fade to 0.45 alpha, src/ui/pages.rs:4878):
  - `pages::setting_row` "Collaborate", with description `dialog-collaboration-allow-private` "Collaborators can add songs. Makes this private playlist unlisted." if private and off, else `dialog-collaboration-allow` "Collaborators can add songs.". Toggle on sends `Collaborate(true)`. Toggle off sets `confirm_off = true`.
  - If on: `setting_row` "Allow new collaborators" (`dialog-new-collaborators`), "Turn off to stop new people joining with the link." Toggle sends `CollabChange::AllowNew(on)`.
  - If on: 10 pt. If there is an invite link and new collaborators are allowed: primary pill "Copy invite link" (`dialog-copy-invite`, icon LINK). It copies to the clipboard and toasts `dialog-invite-copied` "Invite link copied. Whoever opens it can add songs.". Then 8 pt and `dialog-invite-instructions` "Send the link to the people you want to add. They join from YouTube Music." (`regular 12.5 text_faint`). Otherwise `dialog-invites-off` "New collaborators can't join. Turn on Allow new collaborators for an invite link.".
  - 16 pt, `field_label` "Collaborators". Empty: `dialog-no-collaborators` "No one has joined yet." (`regular 13.5 text_dim`). Otherwise one selectable `regular 14` name per line, with a 4 pt gap.
  - 24 pt, then "Done". No Cancel: switches apply at once.
- `setting_row` geometry (src/ui/pages.rs:4861-4897): row height `max(text_h + 26, 58)`. Title `semibold 14.5`, description `regular 12.5 text_dim` (up to 3 lines). Control column 210 pt, right-aligned. `toggle` is 44×26 by default, track `glass(0.16+0.06h)` to accent, `anim 0.16` (src/ui/pages.rs:4912-4935).
- Any change sets `busy = true` and sends `Req::SetCollaboration{info, change}` (src/backend.rs:159; handler 1907-1910, which re-fetches). The answer `Resp::Collaboration(c)` sets `info` and clears `busy` when `id == c.playlist_id` (src/ui/responses.rs:749-756). On an error, `on_error` clears `busy` and closes the dialog if `info` was never loaded (src/ui/responses.rs:1176-1182).

Phone: bottom sheet. Replace "Copy invite link" with the Android share sheet (`Share.share({url})`), keeping copy as a secondary action. Confirm off becomes an in-sheet sub-view or an alert.

### 5.8 Song info (`Dialog::SongInfo{track, credits}`)

Opened by `Action::SongInfo(track)` from the song menu's last row "Song info" (`ui-song-info`, icon MUSIC), shown only when `crate::jam::is_video_id(&t.id)` (src/ui/widgets.rs:1418-1420).
- With no duration and this song playing, it takes the stream's duration (src/ui/actions.rs:424-428).
- Uploads (`ytm::upload_entity`) use `SongCredits::None`. Otherwise `Req::Credits(track)` is sent and the state is `Loading` (src/ui/actions.rs:429-435).

Layout (`song_info_dialog`, src/ui/dialogs.rs:631-668), heading "Song info". All labels are selectable (`selectable_labels = true`).
- Title `semibold 15 text`, 2 pt, artist line `regular 13 text_dim`, 18 pt.
- If there is a duration: `field_label` "Duration" (`ui-duration`), `fmt_time(d)` in `regular 14`, 14 pt.
- Credits:
  - `Loading`: "Loading…".
  - `Failed`: `dialog-credits-failed` "Couldn't load the credits.".
  - `Loaded([])`: `dialog-no-credits` "YouTube Music has no credits for this one. Only songs have them, not videos.".
  - `Loaded`: ScrollArea max height 360. Per role: `field_label(role)`, then each name `regular 14` with a 4 pt gap, and 14 pt between roles.
  - `None`: nothing.
- 24 pt, then "Done".

Backend: src/backend.rs:1898-1905 resolves the song version for a music video (`song_version`), then `ytm::credits`, and answers `Resp::Credits{video_id, credits: Option<Vec<Credit>>}`. The dialog moves to Loaded or Failed if it's still open for that track (src/ui/responses.rs:742-748).

Phone: bottom sheet. Long-press to copy text (selectable `Text`).

### 5.9 Description (`Dialog::Description{title, text}`)

Opened by the "More" link (`player-more`) under a collection header's 2-line clamped description, when it is elided (src/ui/pages.rs:1274-1283).

Layout (src/ui/dialogs.rs:671-678): the heading is the collection title. ScrollArea with max height `clamp(window_h - 260, 120, 420)` holds the full description (`regular 14 text_dim`, wrapped, selectable). 22 pt, then "Done". No backend.

Phone: bottom sheet (scrollable, 90% max height).

### 5.10 Download confirmation (queue of `DownloadConfirmation`)

Source: src/ui/dialogs.rs:14-81, 342-356, 792-821. Pushed on `Resp::ConfirmDownload{target, title, tracks, count, kept}` (src/backend.rs:550; src/ui/responses.rs:407-412). The backend asks this for a large download (`Req::DownloadMany{confirmed: false}`, src/ui/actions.rs:336-338, threshold set in backend `queue_downloads`, src/backend.rs:1721). A kept-downloaded check that is no longer pending is dropped.
- Queue merge: the same playlist target merges. A manual request upgrades a kept-only entry (src/ui/dialogs.rs:38-51). It shows only when no other `Dialog` is open, one at a time, FIFO (src/ui/dialogs.rs:84-88, 77-80).
- Heading "Download" (`settings-download`). Body: `dialog-download-collection-body` "Tracks left to download from “{ $title }”: { $count }. Downloads run in the background and start with the current track." when there is a target, else `dialog-download-body`. 22 pt, then `dialog_buttons(primary "Download ({ $count })" (dialog-download-count))` and Cancel.
- Width `min(440, w-48)`.
- Answer (src/ui/dialogs.rs:344-355): `ok` = accept. Cancel or `should_close` (Escape or backdrop) = decline. For a kept playlist, accept calls `request_kept_download(id, title, tracks, true)` and decline calls `keep_downloaded(id, false)` (turns Keep downloaded off). Otherwise accept re-sends `Req::DownloadMany{confirmed: true, tracks: Some(tracks)}`.
- Ancillary: `cancel_kept`, `clear_kept`, `contains_kept` (src/ui/dialogs.rs:57-75) are called when Keep downloaded is toggled elsewhere.
- Phone: alert dialog. Mention mobile data, or use the same text.

### 5.11 Backup stream prompt ("Playback stopped")

Shown when `backup_prompt == BackupPrompt::Open` and no `Dialog` and no download confirmation is queued (src/ui/dialogs.rs:88-94). It is opened by `offer_backup_stream` after a bot-check interruption. It does not open if the backup stream is already on, the prompt was dismissed this session, the user is a jam guest, or nothing is current. Opening it pauses audio and holds the track at its position (src/ui/playback.rs:503-515). If `backup_stream` is already true it goes straight to `Hidden`.
- Width `min(400, w-48)`, padding 26/26/24/22. Heading `settings-backup-stream-prompt-title` "Playback stopped" `bold 22`, 10 pt. Body `settings-backup-stream-prompt-body` "YouTube stopped this song with a bot check, which can happen on a VPN. A backup stream can play it instead. It comes with the video, so it uses more data." 22 pt.
- Right-to-left pills with a 10 pt gap: primary "Turn on and retry" (`…-enable`), "Settings" (`…-settings`), "Not now" (`…-dismiss`) (src/ui/dialogs.rs:369-375).
- Any button, a press outside the card, or `should_close` sets the prompt to `Dismissed` (src/ui/dialogs.rs:379-386).
  - Enable: `backup_stream = true`, `backend.set_backup_stream(true)`, and replay from `resume_at` (src/ui/dialogs.rs:387-394).
  - Settings: clears the settings search, sets `SettingsTab::Advanced` and `reveal_backup_setting = true`, then goes to `Page::Settings` (src/ui/dialogs.rs:395-401).
- While it is open, mouse back/forward buttons don't navigate (src/ui/actions.rs:633, 641-644).
- Phone: alert dialog with 3 actions (Material stacked buttons).

### 5.12 Hotkey capture modal (Settings › System shortcuts; see §4.19)

src/ui/hotkeys.rs:145-166: the same chrome, width `min(400, w-48)`. Heading = the command label `bold 22`, 6 pt, "Press the new shortcut." (`extra-shortcut-press`), 16 pt, the held keys `semibold 17` or "Waiting for a key" (`extra-shortcut-wait`), an optional error in red `regular 12.5`, 20 pt, then a Cancel pill. Phone: not applicable (no global hotkeys). Drop it.

### 5.13 Release notes modal and What's new card (see §2.16)

- `notes::dialog` modal, width `min(540, w-48)`, padding 28/28/24/18 (src/ui/notes.rs:267-290).
- `notes::card`: a Foreground Area 330 wide at the bottom right (right-24, above the bar +20). It slides up 16 pt and fades in (`anim_bool 0.35`) (src/ui/notes.rs:361-384).

### 5.14 Command palette (see §1.8)

Modal anchored CENTER_TOP at `max(h*0.12, 24)`, width `min(560, w-32)`, backdrop 45% (src/ui/palette.rs:291-310).

### 5.15 Sign-in (Google / Spotify)

There is no egui dialog. `start_sign_in` and `start_spotify_sign_in` (src/ui/account.rs:52-83) spawn `crate::login::spawn(site, profile, cb)`. That opens a separate native webview window (child process, 480×720, title from `Site::title`; src/login.rs:1-9, 83, 304-305) at:
- Google: `accounts.google.com/ServiceLogin?service=youtube&continue=…music.youtube.com` (src/login.rs:45)
- Spotify: `accounts.spotify.com/en/login?continue=…open.spotify.com` (src/login.rs:46)

The callback receives one of:
- `Outcome::Cookie(c)`: Google sends `Req::SetCookie(c)` (src/backend.rs:163). Spotify calls `transfer.set_cookie(Some(c))`.
- `Cancelled`: nothing.
- `Failed(e)`: `backend.report_error(tr!("login-failed" | "login-spotify-failed", error))`.

A busy flag (`signing_in` / `transfer.signing_in` AtomicBool) prevents a second window. Triggers include src/ui/pages.rs:1690, 2511, src/ui/shell.rs:739, src/ui/comments.rs:438 and src/ui/transfer.rs:507.

Phone: a full-screen `react-native-webview` modal (or Custom Tab plus cookie capture is impossible, so use a WebView with `sharedCookiesEnabled` and read HttpOnly cookies through `@react-native-cookies/cookies` / CookieManager). It closes when the URL lands on `music.youtube.com/` or `open.spotify.com/`. Then hand the cookie to Rust over FFI.

Upload picker: `pick_uploads` (src/ui/account.rs:11-20) uses an rfd multi-file dialog filtered to mp3/m4a/flac/ogg/wma (src/ui/account.rs:87). `upload_files` (src/ui/account.rs:36-50):
- signed out: toast `status-sign-in-upload`
- no valid files: `status-upload-formats`
- otherwise: `status-uploading` and `Req::Upload(files)` (src/backend.rs:75)

Phone: `expo-document-picker` (`type: audio/*`, multiple).

### 5.16 Listen together page (`Page::Jam`)

Entry:
- the sidebar nav item (icon USERS). Its label is `jam-listening-count` "Listening: { $count }" while active with members, else `nav-listen-together` "Listen together" (src/ui/shell.rs:694-698)
- the palette (src/ui/palette.rs:174)
- the start-page setting "jam" (src/ui/mod.rs:1480)
- a jam deep link `Link::Jam(code)` calls `jam::open_link` (src/ui/actions.rs:537; src/ui/jam.rs:241-252). It goes to the page and fills in the code (normalized if valid) but does not join: Join must be pressed. If a different jam is active, it toasts `jam-leave-before-joining` "Leave this jam to join the one in the link".

Page frame (src/ui/jam.rs:817-832): content width `min(avail, 720)`, centered. `page_title` "Listen together" (14 pt top space, `bold 34`, src/ui/pages.rs:804-807). Then the lobby or the room.

Shared parts:
- `section_label`: 30 pt top, a 20 pt row with title `bold 17 text` left at x+2 and an optional value `semibold 13 text_dim` right at -2, then 10 pt (src/ui/pages.rs:4777-4789).
- `settings_card`: fill `glass_panel(0.06)`, 1 px stroke `glass_panel(0.05)`, radius `panel_radius` (8 by default), inner margin 20 horizontal, 6 vertical (src/ui/pages.rs:4796-4809).
- `dim()` = `regular 13.5 text_dim` (src/ui/jam.rs:834-836).

#### Lobby (not in a jam) — src/ui/jam.rs:838-902

1. `jam-intro` "Start a jam and friends hear what you play, at the same moment. Everyone listens on their own Onii-Sound, and anyone can add songs." (dim).
2. `section_label` "Start a jam" (`jam-start`), then a card:
   - `setting_row` "Your name" (`jam-name`), "What others in the jam see." (`jam-name-desc`). Control: a 200×36 field, fill `glass(0.08)`, radius `corner(10)`, inset (12, 4). TextEdit `regular 14`, `char_limit(32)`, hint = account name or "Guest" (`jam-guest`). It binds to `app.jam.name` (saved, `pub name`).
   - divider
   - `setting_row` "Host a jam" (`jam-host-session`), "You get a code and a link to share. You control playback." Control: primary pill "Start" (`jam-start-button`, icon USERS) calls `jam::start`.
3. `section_label` "Join a jam" (`jam-join-session`), then a card:
   - 12 pt, then dim `jam-join-desc` "Type the code from the host, or open the link they shared.", 10 pt.
   - A row 42 high, right-to-left: primary pill "Join" (`jam-join-button`), 10 pt, then a code field filling the rest × 42 (fill `glass(0.08)`, radius `corner(10)`, inset (14, 4), `semibold 16`, hint "ABC234" faint).
   - Editing clears `error`. Enter (after losing focus) or Join calls `jam::join(code)`.
   - Error (if any): 8 pt, then the error text `regular 13` in `theme::RED`. 14 pt bottom.

Validation (`crate::jam::normalize_code`, src/jam.rs:56-60): strips whitespace and '-', uppercases, accepts 6 chars from `ABCDEFGHJKMNPQRSTUVWXYZ23456789` (no 0/O/1/I/L), or the 8-char `JM`-prefixed Morphe form. An invalid code sets `error = jam-code-length` "Codes are 6 letters and numbers" (src/ui/jam.rs:153-156). Joining the code already connected does nothing.

#### Room (active) — src/ui/jam.rs:904-994

Status: not yet welcomed shows `jam-connecting` "Connecting…". Reconnecting shows `jam-reconnecting` "Connection lost, reconnecting…".

1. Code card:
   - 16 pt, dim: `jam-share-code` "Share this code or link with friends" (host) or `jam-you-joined` "You're in the jam" (guest). 6 pt.
   - The code with characters space-separated (e.g. "A B C 2 3 4"), `bold 40 text`.
   - If status: a horizontal `widgets::loader` (spinner or a morphing blob per theme, src/ui/widgets.rs:444) with the dim status text.
   - 10 pt, then a horizontal row: primary pill "Copy link" (`ui-copy-link`, icon LINK) sets `share_pending = share_link(code)` (copied to the clipboard at the end of the frame, src/ui/mod.rs:2223) and toasts `status-link-copied` "Link copied". 8 pt, then pill "Copy code" (`jam-copy-code`, icon COPY), which copies the code and toasts `jam-code-copied` "Code copied". 16 pt.
   - Link format: `https://vancci-sloth.github.io/ytm-rs-mobile/jam/?c={code}` (src/jam.rs:33-35; changed in the working tree).
2. `section_label` "Playback" (`settings-playback`), then a card:
   - Host:
     - `setting_row` "Guests can add songs" (`jam-allow-add`), "Songs they play go into the queue, right after the current one." with a toggle.
     - divider
     - `setting_row` "Guests can control playback" (`jam-allow-control`), "Play and pause, skip, go back, seek, and jump to a song in the queue." with a toggle.
     - Both call `set_control(on, queue)`, which sends `{"t":"control","on","queue"}` (src/ui/jam.rs:641-647; src/jam.rs:215-217).
   - Guest: `setting_row` "Following the host" (`jam-follow-host`), with a description by `(queue, control)`: both → `jam-guest-can-do-both`, add only → `jam-guest-can-add`, control only → `jam-guest-can-control`, neither → `jam-host-controls`. No control.
   - divider, then `setting_row`. Host: "End the jam" / "Everyone leaves; your music keeps playing." / pill "End jam" (icon LOG_OUT). Guest: "Leave the jam" / "The music keeps playing here, on your own." / pill "Leave". Both call `jam::leave`.
3. `section_label` "People" (`jam-people`), with value "Listening: N". Card: 6 pt, then per member a row 40 high:
   - Icon 17 pt at x+12: CROWN in the accent for the host, HEADPHONES `text_dim` for others.
   - Name at x+34, `semibold 14.5`, with " (you)" appended for yourself. That string is hardcoded English and not localized (src/ui/jam.rs:986). The port should add a `tr!` id.
   - The host's row has "Host" (`jam-host`) right-aligned at -4, `regular 12.5 text_dim`.
   - 6 pt bottom.

Elsewhere:
- Host queue header `order_row` (src/ui/jam.rs:615-631, called from src/ui/shell.rs:2828-2830): chips "As added" / "By listener", each with a tooltip description (`jam-order-*-desc`), and an icon button SHUFFLE 14 pt "Shuffle once" (`jam-shuffle-once`).
- Queue rows show who added a song (`entry.jam.by`), covered in §1.5 and §2.1.
- Discord presence includes the jam link (src/ui/integrations.rs:47).

Toasts:
- `jam-started` "Jam started: share the code or link"
- `jam-joined` "Joined the jam"
- `jam-became-host` "You're the host now"
- `jam-guest-added` "{ $name } added “{ $title }”" and `jam-guest-queued-next`
- `jam-explicit-skipped`
- guest gating: `jam-host-only-playback`, `jam-adding-off`, `jam-queue-limit` (5), `jam-added`, `jam-next`, `jam-add-one` "In a jam, add songs one at a time", `jam-host-only-queue`
- server notices (`denied` / `rate` map to `jam-host-only*` / `jam-slow-down`)
- close reasons: `jam-host-ended`, `jam-connection-lost`, `jam-not-found`, `jam-code-taken`, `jam-full`

A close before the welcome shows as the lobby's red error. After the welcome it is a toast (src/ui/jam.rs:332-340).

Protocol (src/jam.rs; does not go through `backend::Req`):
- WebSocket `wss://ytm-rs-jam.grapedjuice.workers.dev/jam/{code}?create=0|1&name=…&v=1` (src/jam.rs:26, 425-428), through the proxy, with a 10 s connect timeout.
- Keepalive "ping" every 25 s. The connection counts as dead after 60 s of silence. Clock-sync pings `{"t":"ping","c"}` every 200 ms right after joining.
- Reconnect after 2·n s, up to 6 retries, emitting `Event::Reconnecting` (src/jam.rs:385-405).
- Outgoing: `state`, `tick`, `control`, `req{cmd}`, `end`, `bye` (src/jam.rs:202-232).
- Incoming `In::{Welcome, Members, Control, State, Tick, Req, Pong, Error{code,msg}, Ended}` (src/jam.rs:238-264) become `Event::{Welcome, Members, Control, State, Tick, Req, Notice, Closed, Reconnecting}` (src/jam.rs:139-157).
- `Cmd` (`k` tag): `add{track}`, `next{track}`, `toggle`, `skip`, `prev`, `seek{pos}`, `jump{index}`. `is_control()` is true for all but add and next (src/jam.rs:119-137).
- UI-facing states to name in the port:
  - `Idle` (no conn)
  - `Connecting` (`conn` set, `!welcomed`)
  - `InRoom{host|guest}`
  - `Reconnecting`
  - `Closed(reason)`, which goes back to Idle with an error or toast

Phone mapping: same scrolling page. "Copy link" becomes the Android share sheet (`Share.share`, message plus url), with "Copy code" kept. The incoming link is an Android App Link / intent filter on `vancci-sloth.github.io/ytm-rs-mobile/jam/?c=` that routes to `open_link` (fill in, don't auto-join). The code field uses `autoCapitalize="characters"`, `maxLength` 9 (to allow "JMAB-C234"), and `returnKeyType="go"`.

UI-layer state that is really app logic (move to a store or service, or to Rust):
- the whole `jam::Session` (src/ui/jam.rs:39-121)
- host sync: `host_tick` / `host_state` / `host_send`, with a signature hash, a resend every 15 s (`TICK_EVERY`), a jump resend if more than 1500 ms off, a window of `BEFORE` 20 / `AFTER` 100 songs (src/ui/jam.rs:19-27, 349-422)
- guest follow: `apply_state`, `sync`, drift correction at 350 ms `MAX_DRIFT`, adaptive `load_ms`, initially 800 and averaged with the measured start time, min 200, cap 8000 (src/ui/jam.rs:651-756)
- `host_request` placement and the 5-song guest limit (src/ui/jam.rs:434-494)
- `by_listener` ordering (src/ui/jam.rs:589-612)
- `guest_action` interception of player actions (src/ui/jam.rs:790-813, called from src/ui/actions.rs:76)
- `tick()` is driven every frame (src/ui/mod.rs:2029). On a phone, run it on a JS interval or a native timer and keep it running in the background (foreground service while in a jam).

### 5.17 Spotify transfer page (`Page::Transfer`)

Entry:
- Settings › Import "Open" (`settings_section`, §4.15)
- the sidebar card while a transfer runs (src/ui/transfer.rs:1458-1504)
- start-page "transfer" (src/ui/mod.rs:1479)
- the "Back to transfer" banner on Search

Frame: content width `min(avail, 1080)`, centered (src/ui/transfer.rs:176-197). The view is chosen by `transfer.job.phase`:
- None: setup
- `Review` and `xfer.reviewing`: review
- `Done`: done
- `Failed(e)`: failed
- anything else (Reading, Searching, Checking, Review-not-opened, Saving): running

Backend: the transfer engine is `crate::transfer` (src/transfer/mod.rs). It runs on the backend runtime but is not `Req`/`Resp`. The UI calls these methods on `Arc<Transfer>`: `ensure_account`, `look_up`, `start(source, dest, resume)`, `set_paused`, `cancel`, `dismiss`, `decide`, `decide_with`, `edit_match`, `finish_review`, `discard_saved`, `set_cookie` (src/transfer/mod.rs:288-560). It reads shared mutex state: `job: Mutex<Option<Job>>`, `account: Mutex<Account>`, `resumable`, `lookup`, `signing_in`. Types: `Phase`, `Search::{Pending, Found, Unsure, Missing, Skipped}`, `Decision::{Keep, Pick(k), Skip}`, `Dest::{Playlist(name), Liked}`, `Account::{Unknown, SignedOut, Loading, SignedIn{name, library}, Failed}` (src/transfer/mod.rs:40-200). The port must expose these over FFI as observable state (poll or subscribe).

Shared widgets:
- `breadcrumb`: "Settings › Connections › Transfer from Spotify" in `regular 13`, `text_dim` (`text` on hover), clickable. It goes to Settings with the Connections tab (src/ui/transfer.rs:133-144).
- `badge`: Spotify logo, a green rgb(30,215,96) rounded square (radius 0.27·w) with 3 drawn arcs in rgb(11,11,11) (src/ui/transfer.rs:74-93).
- `small_caps(step, text)`: "N · TEXT" in `bold 11.5 text_faint`, then 8 pt (src/ui/transfer.rs:103-106).
- `dim` = `regular 13 text_dim`.
- `radio`: a 9 r circle with a 2 px stroke lerping `glass(0.35)` to the accent, and a filled 5·on dot (src/ui/transfer.rs:95-100).
- `big_button`: height 50, radius 25, accent fill (+12% white on hover), label `bold 16` in `contrast(accent)`. Disabled: `glass(0.10)` with `text_faint` (src/ui/transfer.rs:121-131).
- `tag`: a 20 high chip, radius `corner(5)`, `bold 10.5` (src/ui/transfer.rs:113-119).
- `fmt_n` adds thousands commas (src/ui/transfer.rs:146-156).
- `fmt_secs`: `<60` gives "{n} s", a whole minute or ≥600 s gives "{n} min" (rounded), else "{m} min {s} s" (src/ui/transfer.rs:166-172).

#### Setup (`setup`, src/ui/transfer.rs:201-423)

- 6 pt, breadcrumb, 6 pt. Header row: badge 40×40, 6 pt, "Transfer from Spotify" `bold 30`. 4 pt, then dim `transfer-intro`, 18 pt.
- Signed out of YouTube Music: a single card `setting_row` "Sign in to YouTube Music first" / "The songs go into your YouTube Music account." with primary pill "Go to Settings" (sets the Account tab). Nothing else (src/ui/transfer.rs:217-228).
- Resumable: a card `setting_row` "Pick up “{name}” where it stopped" / "Searched {done} of {total} tracks. The search resumes where it stopped." with pills "Discard" (secondary) and "Resume" (primary). They call `start(…, resume = true)` or `discard_saved`. 18 pt after.
- Two columns if the available width is over 820 (left = `(w-18)*0.58`, gap 18), else stacked with an 18 pt gap.
- Left card "1 · WHAT TO COPY":
  - Library list: rows 64 high. A ScrollArea shows up to 5 rows (`show_rows`, height `64*min(n,5) + spacing`).
    - Empty library: "Your Spotify library has no playlists."
    - Unknown or Loading: loader with "Reading your Spotify library…"
    - SignedOut or Failed: `transfer-spotify-sign-in-desc`
  - 14 pt, then dim "Or paste any playlist link", 6 pt, then a field full width × 42 (`glass(0.08)`, `corner(10)`, inset (14, 4), `regular 14`, hint `https://open.spotify.com/playlist/…`). Editing clears `picked`. A non-empty link calls `look_up` every frame (src/ui/transfer.rs:264-268).
  - Lookup states: pending shows a loader with "Looking it up…". An error shows red `regular 13` (e.g. `transfer-error-not-spotify-link`, `…-playlist-not-found`). Ok shows a `source_row` for the pasted playlist.
- `source_row` (src/ui/transfer.rs:430-465):
  - 64 high. Fill `glass(0.04h + 0.06s)`, radius `corner(12)`. Selected adds a 1.5 px accent stroke.
  - Image 48×48 at x+10, radius 8. Liked Songs get a purple rgb(80,56,200) square with a white 22 pt heart.
  - Name `semibold 15` at y-19. Meta `regular 13 text_dim` at y+2: "N songs" / "Liked songs" / "Playlist · owner · Songs (N)".
  - Radio at right-22. Click sets `picked`.
- Right column:
  - Card "2 · SPOTIFY ACCOUNT", `spotify_account_row(compact = true)` (src/ui/transfer.rs:467-509):
    - SignedIn: title = name or "Signed in", desc "Signed in · works with Free and Premium", pill "Change" signs out and straight back in.
    - SignedOut: "Not signed in" / `transfer-private-sign-in`, primary "Sign in to Spotify".
    - Unknown or Loading: "Checking your sign-in…".
    - Failed: the error.
    - Busy signing in: a loader instead of the button, plus dim `settings-sign-in-finish`.
  - 18 pt, then a card with `destination` (src/ui/transfer.rs:511-566):
    - Liked Songs, or a playlist named "liked songs"/"likes" (`is_likes`): "3 · WHERE SHOULD THEY GO?" with two radio rows, 62 high: "Add to your Liked Music" (desc `transfer-dest-liked-desc`) and "Make a new playlist" ("A private playlist with these songs."). Radio at x+18, text at x+38, title `semibold 14.5` at top+11, desc `regular 12.5` up to 2 lines at top+31. Fill `glass(0.03h + 0.05on)`, radius `corner(10)`. Liked hides the name field.
    - Otherwise: "3 · NEW YOUTUBE MUSIC PLAYLIST".
    - Name field: dim "Name", 6 pt, field 42 (hint "Same as on Spotify"). It follows the picked source as "{name} from Spotify" until edited (`name_for`). 10 pt, then dim "Private · only you can see it".
  - 18 pt, then `big_button` "Start transfer", full width. Enabled when something is chosen and it isn't Liked Songs while signed out of Spotify.
  - 8 pt, centered dim estimate:
    - needs sign-in: "Sign in to Spotify to copy your Liked Songs."
    - count known: `transfer-estimate` "Search time for {count} tracks: about {time}. You can keep listening." with `secs = max(n/20, 5)`
    - chosen but count unknown: `transfer-listen-while-running`
    - nothing chosen: "Pick a playlist to copy."
- Start: `xfer.start(source, Dest::Liked | Dest::Playlist(name.trim()), false)`, and resets tab, pick, focus, scrolled_to, show_matched and seen (src/ui/transfer.rs:411-422).

#### Running (`running`, src/ui/transfer.rs:570-776)

- Header: breadcrumb, then a left column (width `avail - 400` if review is ready, else `avail - 230`, min 200):
  - Title `bold 28`. Reading: "Reading from Spotify" or "Reading {name}". Saving: "Adding to your Liked Music" or "Creating the playlist". Otherwise "Copying {name}".
  - 2 pt, then dim "Every song's been searched. Look over the matches below, then check the ones that need a look." (Review ready) or "Keep listening or browse anywhere. This keeps running, and the sidebar shows its progress.".
  - Right side, right-to-left: pill "Cancel", 8 pt, then either `big_button` "Check tracks ({n})" 220 wide (Review ready; sets `reviewing = true`) or pill "Pause"/"Resume".
- 16 pt, then the progress card:
  - 16 pt. Big number `bold 34`, 4 pt, then "of {total} · {state}" `regular 15 text_dim`, with an ETA or status dim, right-aligned.
  - 10 pt, then a bar full width × 8: track radius 4 `glass(0.12)`, fill accent, width animated `theme::anim("xfer-bar", frac, 0.3)`.
  - 12 pt, then a wrapped step list separated by "—": "Read from Spotify[ · {s.s} s]", "Search YouTube Music", "Check doubtful songs", "Add to your Liked Music" / "Create playlist". Done steps show "✓ label" in `text`, the current step `semibold`, future steps `text_dim`, all 13 pt. 14 pt.
  - Value table by phase (src/ui/transfer.rs:623-644):
    - Reading: read/total, "Read from Spotify".
    - Saving while waiting: "…" / "waiting for the likes being changed in the app to finish".
    - Saving with redo: done/of "Liking again: YouTube Music dropped these likes", ETA "checking Liked Music".
    - Saving: saving/of "Liked"/"Added".
    - Checking: searched/total "Searched", frac 1, "checking the doubtful ones".
    - Review: searched/total, frac 1.
    - Searching: frac = searched/total, ETA "about {time} left" (`Job::eta`: needs ≥8 done and >1 s).
    - Paused overrides with "Paused". Rate limited (`api().limited()`) shows "YouTube Music is limiting requests; carrying on in a moment" and repaints every 1 s.
- 14 pt, then `stat_row` (src/ui/transfer.rs:793-809): 4 tiles, gap 12, each 66 high, radius `corner(12)`, `glass_panel(0.06)`. Value `bold 22` at (16, 12), label `regular 12.5 text_dim` at (16, 41). Tiles: Matched, "Needs a look" (accent 1.5 px ring if >0), "Not found yet", "Duplicates, added once".
- 16 pt. If total is 0, stop. Otherwise chips: "All", "Matched (n)", "Needs a look (n)", "Not found (n)". 10 pt.
- List frame: `glass_panel(0.04)`, radius `panel_radius`, margin (10, 8).
  - Header 28 high: "#", "SPOTIFY", "YOUTUBE MUSIC", "STATUS" in `bold 11 text_faint`. Columns from `columns()`: status 140 wide, num at +8, Spotify at +52, arrow, YT (src/ui/transfer.rs:812-831).
  - Empty filter: dim "Nothing here" (`nav-empty`).
  - Rows are virtualized (`visible_rows`), 56 high (`song_row`, src/ui/transfer.rs:833-883): number `regular 12.5 faint`; Spotify art 38, name `semibold 13.5` at top+9, artists `regular 12` at top+29 ("· local file" for local files); CHEVRON_RIGHT 16 faint; YT art 38 (hover shows a dark overlay `shade(0.45)` and a play triangle, click plays the match); title and "artist • album"; or "No result"; status dot r4 plus label `semibold 13`:
    - Searching…: `glass(0.2)`
    - Matched: `text`
    - Needs a look: accent
    - Not found: faint
    - Skipped: faint
  - Row hover `glass(0.04)`, radius `corner(8)`.
- Cancel calls `transfer.cancel()` and toasts "Transfer canceled". Pause toggles `set_paused` (src/ui/transfer.rs:778-786).

#### Review (`review`, src/ui/transfer.rs:887-1151)

- Header: title "Check tracks ({left})" or "Everything's checked" `bold 28`. Dim `transfer-review-intro`. Right: pills "Keep current picks for the rest" (calls `finish_review`) and "All songs" (icon CHEVRON_LEFT, tooltip "Back to the full list of matches"; sets `reviewing = false`).
- 12 pt, then a progress bar 6 high, radius 3, decided/total in the accent. 14 pt.
- Wide (>820): a left queue 260 wide in a frame `glass_panel(0.04)`, margin 10, height matched to the card (`card_h`):
  - Chips "Needs a look (n)" / "Matched (n)".
  - 46 pt rows: art 34 radius 4, name `semibold 13`, artists `regular 12`, a right mark "✓" or "Skipped". The current row gets fill `glass(0.08)`.
  - The list auto-scrolls to center the current song. Clicking a doubt row focuses it. Clicking a matched row calls `edit_match(i)`, which opens it as a new doubt.
- Card (`settings_card`):
  - 18 pt. Head 64 high: Spotify art 64 radius 8. Overline "ON SPOTIFY · {i} OF {n}[ · SKIPPED|KEPT|PICKED]" `bold 11.5 faint`. Name `bold 21` at +17. Artists `regular 14` at +45, plus a "LOCAL FILE" tag.
  - 10 pt, 1 px rule `glass_panel(0.10)`, 12 pt.
  - "PICK THE RIGHT ONE ON YOUTUBE MUSIC" `bold 11.5 faint`, with pill "Search YouTube Music" (icon SEARCH, tooltip "Not in the list? Find it yourself") on the right.
  - 8 pt, then a candidates ScrollArea of fixed height `clamp(window_h - 560, 182, 416)` (52×3.5 to 52×8).
    - If the first search's pick isn't among the candidates, it is shown first.
    - `loading` shows a loader with "Finding other versions…". Empty shows "Nothing on YouTube Music looks like this song.".
  - `candidate_row` (src/ui/transfer.rs:1213-1255):
    - 52 high, fill `glass(0.04h + 0.05s)`, radius `corner(10)`, selected accent stroke 1.5.
    - Radio at x+20. Art 40 at x+40; its hover overlay plus play triangle plays the candidate.
    - Right side: duration "m:ss" `regular 13`, then a "VIDEO"/"SONG" tag (`glass .16`/`.10`), then a "CURRENT PICK" tag (accent 35%) if current.
    - Title `semibold 14.5` at top+7. Meta "artists • album" or "• Views: N" `regular 13` at top+28.
  - 12 pt, then the bottom row:
    - pill "Skip this song" (tooltip "Skipped songs are listed at the end")
    - "‹ Previous song" if at > 0
    - right: `big_button` 200 wide, "Use selected" (picked ≠ current), "Keep current pick" (has a current), or "Leave it out"
  - 14 pt.
- Decisions:
  - Debounce: a decision, back or finish within 0.4 s of the last is ignored (src/ui/transfer.rs:1134-1137).
  - After a decision, focus moves to the next undecided song after this one, wrapping (src/ui/transfer.rs:1107-1108, 1144-1147).
  - Search: sets `xfer.picking = Some(at)` and `signed_out_query`, then goes to `Page::Search("{name} {first artist}")`. The search page then shows `pick_banner`.
- `pick_banner` (src/ui/transfer.rs:1155-1197): a frame filled with accent 12%, 1 px accent 35% stroke, radius `panel_radius`, margin 14. Art 52 r6. "CHOOSING A MATCH FOR" `bold 11.5 faint`. "{name} · {artists}" `semibold 15` (truncated). Dim "Click a song to use it. Click a cover to play it.". Right pill "Back to transfer". A picked search result calls `use_pick`, which runs `decide_with`, advances and returns to Transfer (src/ui/transfer.rs:1200-1210).

#### Done (`done`, src/ui/transfer.rs:1259-1382)

- Header row:
  - Cover 120×120 (Liked: purple square with a 48 pt heart; else the first match's thumbs, radius 10), 18 pt.
  - Column: 22 pt, "TRANSFER COMPLETE" `bold 13` accent, the title `bold 32` (dest name or "Liked songs"), then a line `regular 14 dim`. Liked: "Liked (n) · Already liked (n) · finished in t". Playlist: "Private playlists (n) · Songs (n) · finished in t".
  - Right: pill "Transfer another" (`dismiss` and reset), primary pill "Open playlist" / "Open Liked Music" (icon PLAY). Liked goes to Library › Songs. A playlist opens the first created playlist.
- 20 pt, then `stat_row`: Added/Liked, [Already liked], "Duplicates, added once", "Skipped in review", "Not on YouTube Music". 20 pt.
- If there are missed songs: a frame `glass_panel(0.04)` margin (16, 12):
  - Header "NOT ADDED (N)" `bold 11.5 faint` with pill "Copy list" (copies "name - artists" lines and toasts "Copied the list").
  - Virtualized 56 pt rows: art 36 r4, name and artist, right side a "Search" pill (icon SEARCH; goes to Search with a signed-out query) and the reason dim.

#### Failed (`failed`, src/ui/transfer.rs:1384-1409)

Breadcrumb, `page_title` "Transfer stopped", 10 pt, then a card `setting_row` "Something went wrong" / the error, with pills "Start over" (`dismiss`) and "Try again" (primary, only if resumable for the same source: `dismiss` then `start(resume = true)`).

#### Sidebar card and notifications

- `sidebar_card` (src/ui/transfer.rs:1458-1504):
  - 58 high, fill `glass(0.06 + 0.04h)`, 1 px `glass(0.10)`, radius `corner(12)`. Badge 20 at (icon_x, 22).
  - "Spotify transfer" `semibold 13` at x+48, y+14. Status right `regular 12`: "Reading", "N%"/"Paused", "Checking", "Review" (in the accent), "Re-adding"/"Adding", "Done", "Stopped".
  - Progress 4 high at the bottom (inset 12, 10 from the bottom), radius 2.
  - Click goes to Transfer.
  - Visible while running, and for 6 s (`DONE_LINGER`) after Done.
- `poll` (src/ui/transfer.rs:1507-1550), once per phase change:
  - Review and not on the page: toast "Spotify transfer: tracks to review ({n})".
  - Done: request the library and liked songs, and toast "Finished copying {name} from Spotify" if not on the page.
  - Failed and not on the page: toast `transfer-failed-notice`.
  - Leaving Review resets `reviewing`.
- Phone mapping:
  - The page becomes a stack: Setup (single column, as the <820 layout), then a Running screen, then Review as a full-screen step (one song per screen, candidate list as a FlatList). The left review queue becomes a "All / Needs a look / Matched" bottom sheet.
  - The song table drops to 2 lines (Spotify above, YT below) instead of 4 columns.
  - The sidebar card becomes a persistent mini banner above the player bar, plus an Android foreground-service notification with progress (the transfer runs in the background for minutes).
  - "Copy list" uses the share sheet.
- UI-layer logic to move out:
  - `Setup` (src/ui/transfer.rs:20-59), including the name-follows-source rule (514-520) and `likes_like`
  - the estimate formula (376)
  - the review navigation and debounce (1106-1150)
  - `use_pick` advance (1200-1210)
  - the `poll` toasts and library refresh (1507-1550)
  - `DONE_LINGER`

### 5.18 Recognize song card

Source: src/ui/recognize.rs. Triggers (`toggle`):
- search box HEADPHONES button at right-25 (30×30), accent while busy, tooltip "Recognize song · Experimental" / "Cancel" (src/ui/shell.rs:1324-1337)
- global shortcut `Cmd::Recognize` (src/ui/hotkeys.rs:71)
- tray (src/ui/integrations.rs:526)
- palette `Act::Recognize` (start only, src/ui/palette.rs:503)

Start (`start`, src/ui/recognize.rs:59-76):
- It pauses our playback if playing and not in a jam, and skips the first 400 ms of capture (`PAUSE_SETTLES`).
- `recognize.start(backend, skip)` (src/recognize/mod.rs:109) records system output loopback. It asks Shazam at 4, 8 and 12 s (`ASK_AT`), counts 10 s of silence as "nothing playing" (`QUIET`), and needs ≥2 s of audio (`ENOUGH`) (src/recognize/mod.rs:22-27).
- `Phase::{Listening{hearing}, Identifying, Found(Track), Unsure(Heard), NoMatch, Failed(Problem)}` (src/recognize/mod.rs:30-42).

Placement:
- In app (window focused, not hidden, mini player not busy): Foreground Area pivot RIGHT_BOTTOM at (screen.right-16, screen.bottom-104), size = `mini::SIZE` 400×112 (src/ui/mini.rs:31), radius 12, shadow (0, 8) blur 24 black 45% (src/ui/recognize.rs:209-232).
- Otherwise: a separate always-on-top, undecorated, transparent, non-activating 400×112 OS window, placed beside the mini player or at the bottom right of the work area, inset 16 (src/ui/recognize.rs:175-207, 435-448). Clicking the card body brings the app forward.

Card (`card`, src/ui/recognize.rs:298-373):
- Fill `shell::base_color` plus `theme::panel(0.18)` with a 1 px `glass(0.14)` inside stroke.
- Padding 12. Art square = `height - 2·12 - 4` = 84, radius `thumb_radius + 1`.
- No track yet: a `glass_panel(0.08)` square. While listening and hearing (pulse 1.1 Hz) or identifying (1.8 Hz), 2 expanding rings radius 20→34, 2 px, accent alpha 0.55·(1-t), phase-offset 0.5, repainted every 33 ms. Then a 20 r disc (accent when pulsing, else `glass_panel(0.10)`) with a 20 pt HEADPHONES icon (or X when failed or no match).
- Title at (art.right+12, art.top+1) `semibold 14.5` with an explicit badge. Line `regular 12.5 text_dim` at +22, 1 line when buttons show, else 2.
- Title and line by phase:
  - `Listening{false}`: "Waiting for sound…" / "Play the song in another app"
  - `Listening{true}`: "Listening…" / "Hearing it, keep it playing"
  - Identifying: "Identifying…" / "Asking Shazam"
  - Found: track title / artists
  - Unsure: Shazam title / artist
  - NoMatch: "No match" / "Shazam doesn't know this one"
  - Failed: "Couldn't recognize it" / the problem text (`recognize-unsupported`, `-headset-output`, `-no-device`, `-nothing-playing`, `-device-changed`, `-offline`, `-no-answer`, `-rate-limited` with secs) (src/ui/recognize.rs:450-461)
- Bottom row at cy = art.bottom-17:
  - Found and not already playing: pills "Play" (primary, icon PLAY, hidden if explicit is hidden) and "Add to playlist" (icon LIST_PLUS), 8 pt gap.
  - Already the playing song: "Now playing" `semibold 11.5` accent.
  - Otherwise a 24-bar meter (`BARS` = 24) 24 high, gap 3. Bar height `3 + (h-3)·level`, a vertical gradient from the accent (top) to lerp(accent, #A99CFF, 0.6) (bottom), or flat `glass_panel(0.14)` when failed. Bars rise instantly and fall with `1 - e^(-6·dt)` (src/ui/recognize.rs:112-115, 377-397).
- Close button 28×28 at (right-34, top+6), revealed on card hover or focus (`anim 0.15`): backdrop radius 9, hover fill rgb(0xC4,0x2B,0x1C) radius 6, X 14 pt. Name "Cancel" while busy, else "Dismiss". It only accepts a click once more than 50% revealed (src/ui/recognize.rs:354-371).

Lifecycle (`tick`/`answer`/`apply`, src/ui/recognize.rs:90-159, 401-430):
- On the answer, the app always navigates to `Page::Search("{title} {artists}")`. Found plays the track if we had paused ours (and explicit isn't hidden); otherwise our playback resumes.
- The answer stays up `HOLD` = 8 s (longer while hovered).
- After Play or Add to playlist it stays `ACTED_HOLD` = 3 s, then fades over `FADE` = 0.4 s (smoothstep, src/ui/recognize.rs:161-166) and closes.
- Coming back to the app closes the answer.
- Cancel while listening resumes our song if still paused.

Phone mapping:
- Android cannot capture other apps' output without MediaProjection (`AudioPlaybackCapture`, API 29+, and apps can opt out). Use the microphone instead (`RECORD_AUDIO`) and feed PCM to the Rust signature or Shazam code over FFI. The `HeadsetOutput`/`Unsupported` problems map to mic permission denied.
- Show the card as a floating card above the mini player (the same 400×112 scaled to `min(400, w-32)`), entering with a slide-up and fade.
- The out-of-app popout window becomes a heads-up notification with Play / Add to playlist actions.
- Trigger from the search bar icon and a Quick Settings tile (optional).
- UI-layer logic to move out: the `Recognizing` state (pause / settled / resume, src/ui/recognize.rs:35-56, 116-122), answer auto-play (139-159), and the HOLD/ACTED_HOLD timers.

### 5.19 Developer hooks (src/ui/dev.rs)

There is no visible overlay. Env-var-driven test hooks only:
- `YTM_SKIP` auto-skip (dev.rs:12-29)
- `YTM_THEME_TOUR` / `YTM_SCREENSHOT[_AT|_BURST]` screenshots (33-133)
- `YTM_SCRIPT` synthetic input script (m/c/d/u/md/mu/r/t/k/w/f/s/q steps, 138-233)
- `YTM_PROBE` title-bar hit logging (261-279)
- `YTM_MEM` memory logging (285-323)
- `dev_var` reads `YTM_*` once (249-256)

Feature hooks:
- `YTM_JAM_HOST/JOIN/SCRIPT` (src/ui/jam.rs:184-237)
- `YTM_JAM_SERVER` (src/jam.rs:424)
- `YTM_TRANSFER_LINK/START` (src/ui/transfer.rs:246-249, 402-410, 1509-1514)

Phone: drop them, or map to a debug-build-only settings screen. Maestro/Detox replaces `YTM_SCRIPT`.

### 5.20 Other floating surfaces in src/ui (inventory, with owner hints)

| Surface | file:line | Kind | Notes |
|---|---|---|---|
| Playlist dialogs, confirms, download, backup | src/ui/dialogs.rs:185, 361, 801, 828 | Modal | this section |
| Hotkey capture | src/ui/hotkeys.rs:145 | Modal | §4 |
| Release notes | src/ui/notes.rs:284 | Modal | §2.16 |
| What's new card | src/ui/notes.rs:376 | Area Foreground | slides up 16, `anim 0.35` |
| Command palette | src/ui/palette.rs:304 | Modal (top-anchored) | §1.8 |
| Selection bar | src/ui/pages.rs:521-582 | Area Foreground, pivot CENTER_BOTTOM at area.bottom-18-inset | see the menus list |
| Search suggestions dropdown | src/ui/shell.rs:1426-1445 | Area Foreground, `anim 0.15`, optional grow 0.85→1 | §1.3 |
| Compact volume popup | src/ui/shell.rs:2600-2611 | Area Foreground 140×40 r `corner(20)` | §1.4 |
| Recognize card | src/ui/recognize.rs:217 / viewport 195 | Area Foreground / OS window | this section |
| Row drag ghost | src/ui/row_drag.rs:278 | Area Tooltip | §2.13 |
| Toast | src/ui/shell.rs:2890-2912 | Tooltip layer | §1 |
| Window buttons / notch | src/ui/titlebar.rs:597, 635, 798 | Foreground / Tooltip | titlebar (desktop only) |
| Color picker popup | src/ui/colorpick.rs:20 | Popup menu, 216 wide | §4 |
| Settings dropdowns (normalization, video quality, file lyrics/format/opus, lyrics look, line weight, mode, accent, zoom, language, song-info language and country, open on, autostart, title bar, window material, update channel, proxy, font, output device, EQ preset, reverb room, crossfeed) | src/ui/pages.rs:2541, 2696, 2759, 2828, 2850, 2866, 2925, 2962, 3119, 3147, 3310, 3350, 3385, 3401, 3426, 3472, 3521, 3633, 3784, 4009, 4191, 4261, 4474, 4538, 4675; src/ui/presence.rs:163 | `menu_popup` dropdowns | §4 |

Menu look (all menus): frame `theme::menu_frame` = egui popup frame filled with `menu_fill` (theme `menu_color` at alpha ≥0.85, default rgb(38,34,42)) (src/theme.rs:120-129). Rows come from `menu_row` (src/ui/widgets.rs:1204-1238):
- height `max(menu_look.row_px, 26)` (36 by default), 2 pt gap between rows (`menu_body`, src/ui/widgets.rs:1100-1103)
- hover fill `glass(menu_look.hover = 0.12)`, radius `menu_row_radius`
- icon 16 pt at x+19 (`text_dim`, `text` hovered), label `regular 14 text` at x+40
- clicking closes the menu
- `menu_divider` = 5 pt, a 1 pt `glass_panel(0.08)` line inset 8, 5 pt
- default min width `menu_look.min_px` = 260 (src/preset.rs:1812)
- open animation (`popup_extras`, src/ui/widgets.rs:1104-1133): a theme `menu_look.pop` [from-scale, secs] scale-in with `ease_out`, plus optional row slide-in over 0.2 s. The default theme has neither, so it appears instantly.

Phone mapping for every menu below: a bottom action sheet (`@gorhom/bottom-sheet`) with 48 dp rows, icon left, same order and dividers. Opened by long-press (instead of right-click) or by the ⋮ button.

### 5.21 Context menus as the user sees them

1. Song menu (`song_menu` / `song_actions` / `song_actions_rest`, src/ui/widgets.rs:1252-1427). Opened by right-click on a song row or ⋮ (src/ui/widgets.rs:1881, 1888), right-click on the player bar song or its ⋮ (src/ui/shell.rs:2370, 2406), and song cards (via `card_menu_contents`).
   - "Like song" / "Remove like" (icon HEART). An unlike needs a press-and-hold gesture when `confirm_unlike` is on (`like_gesture`). Sends `Action::Like(t, !liked)`.
   - "Dislike song" (THUMBS_DOWN): `Action::Dislike`.
   - "Add to playlist" (LIST_PLUS): `Action::AddToPlaylist([t])` opens the Add to playlist dialog.
   - "Remove from playlist" (LIST_MINUS), only for a row of your own playlist: `Action::RemoveFromPlaylist([row])` or `RemoveQueuedFromPlaylist(row)`.
   - "Save to library" / "Remove from library" (LIBRARY), only when the row carried YouTube's library flag (`ytm::in_library`): `Action::SaveToLibrary(Song, bool)`.
   - "Copy link" (no icon): `Action::Share(Song)`, which copies the URL (src/ui/actions.rs:321).
   - Downloaded: "Show in folder" (FOLDER_OPEN) runs `downloads::show_file`, and "Delete from downloads folder" (TRASH_2) sends `Action::DeleteDownload`. Not downloaded: "Download" (DOWNLOAD) sends `Action::Download(t)`.
   - divider
   - "Play next" (SKIP_FORWARD): `PlayNext(t)`, or `QueueNext(i)` for a queue row.
   - "Add to queue" (LIST_MUSIC): `Enqueue`. On a queue row it is "Remove from queue" (LIST_MINUS), `QueueRemove(i)`.
   - "Start radio" (RADIO): `Radio(t)`.
   - divider if album or artist
   - "Go to album" (DISC_3): `Open(Album)`
   - "Go to artist" (USER): `Open(Artist)`
   - "Song info" (MUSIC), video ids only: `SongInfo` opens the dialog.
   - Uploads: divider, then "Delete upload" (TRASH_2) sends `DeleteUpload`, which opens the confirm.
2. Card menu (`card_menu_contents`, src/ui/widgets.rs:1023-1074) for album, playlist, artist and other cards. Opened by right-click on a card (src/ui/widgets.rs:954; src/ui/pages.rs:1164-1166), the card's ⋮ (src/ui/widgets.rs:951) and right-click on a search suggestion (src/ui/shell.rs:1678). Song cards show the song menu.
   - "Play" (PLAY): `PlayCollection(t, false)`
   - "Shuffle play" (SHUFFLE): `PlayCollection(t, true)`
   - Album/Playlist: "Play next" (SKIP_FORWARD) `QueueCollection(t, true)`, "Add to queue" (LIST_MUSIC) `QueueCollection(t, false)`
   - "Open": `Open(t)`
   - Album (not uploaded) whose saved state is known: "Save to library" / "Remove from library" (LIBRARY)
   - Album/Playlist: "Download" (DOWNLOAD): `DownloadMany(Some(t), title, None)`, which may trigger the Download confirmation
   - If it has a download folder: "Show in folder" (FOLDER_OPEN)
   - Playlists where pinning is offered: "Pin playlist" / "Unpin playlist" (PIN / PIN_OFF): `Pin(id, bool)`
   - If shareable: divider, then "Copy link": `Share(t)`
   - Close behavior: CloseOnClick for collections, CloseOnClickOutside for songs.
3. Collection page "More options" ⋮ (`more_pill` 38×38 round, `glass(0.10 + 0.08h)`; menu width 190; src/ui/pages.rs:1339-1365):
   - If it has tracks: "Play next" / "Add to queue"
   - If shareable: "Share" (LINK)
   - If it has downloads: "Show in folder"
   - If Keep downloaded applies: "Keep downloaded" (CHECK when on, else DOWNLOAD): `KeepDownloaded(id, !kept)`
   - Own playlist only: "Edit" (SETTINGS) opens Edit playlist, "Collaborate" (USERS) opens Collaborate, "Delete" (TRASH_2) opens the Delete confirm.
4. Sort menus (width 190):
   - App sorts `sort_pill`: `menu_choice` rows with a CHECK on the active order; the pill label is "Sort" / "Sort: {name}" (src/ui/pages.rs:428-447).
   - Own playlist `saved_sort_pill`: YouTube's saved sorts. Picking an inactive one sends `SortPlaylist`. The label becomes "Sorting…" while running, and the pill is disabled while busy (src/ui/pages.rs:451-476).
5. Selection bar (not a menu; a floating action bar, src/ui/pages.rs:497-582):
   - Frame `menu_fill_solid`, radius `menu_corner_radius`, margin L20 R10 T8 B8, shadow (0, 8) blur 24 black 45%.
   - "Select songs" / "Selected: N" `semibold 14`, then 10 pt.
   - When something is picked: "Add to playlist" (primary), "Remove from playlist" (own), "Like" / "Remove like" (hold-to-unlike if all are liked), "Add to queue", "Download" (not on Downloads).
   - "Select all" / "Select none", then an X "Done selecting".
   - Labels show over 820 wide, icon buttons with tooltips below. Escape ends selection. Any action clears the selection.
   - Phone: a contextual action bar (top app bar replaced) or a bottom bar. Long-press a row to enter select mode.
6. Seek bar right-click (A-B loop, width 190; src/ui/ab_loop.rs:161-176): "Start loop here" (REPEAT) `LoopStart(t)`, "End loop here" (REPEAT) `LoopEnd(t)`, "Stop looping" (X, while looping) `LoopClear`. `t` = the clicked time. Phone: long-press on the seek bar.
7. Lyric line right-click (src/ui/karaoke.rs:1322-1340): "Copy line" (COPY, non-instrumental lines with words) and "Copy lyrics" (COPY). Phone: long-press the line, then a sheet or the system copy.
8. Now playing Options ⋮ (34×34 round or notch-size; width 256; CloseOnClickOutside; src/ui/nowplaying.rs:2399-2438):
   - an icon row (`song_action_icons`, 5 cells × 36 high: like, dislike, add to playlist, copy link, download/show in folder; src/ui/widgets.rs:1311-1385)
   - divider
   - with lyrics: "Lyrics source" submenu (current source plus a sync-color dot; the others open beside it), switches "Translation · {language}" and "Romanization", and a "Timing" row with ‹ / {±0.0s} / › at ±0.1 s (double-click the value to reset) (src/ui/nowplaying.rs:2479-2525); then divider
   - with a video: "VIDEO QUALITY" caption plus `{q}p` option rows; then divider
   - not in a jam: "Sleep timer" submenu: Off, 15/30/45/60 min, End of song (src/ui/nowplaying.rs:2452-2477); then divider
   - `song_actions_rest` (Play next, Add to queue, Start radio, Go to album or artist, Song info)
9. Video quality button menu (width 170, align TOP_END; src/ui/nowplaying.rs:1841-1867): caption plus `{q}p` rows.
10. Mini player ⋮ menu (centered BOTTOM, CloseOnClickOutside, width `MENU_W`; src/ui/mini.rs:2191-2244): the icon row, then "Go to album" / "Go to artist", which also exit the mini player. Add to playlist doesn't open the dialog: it swaps the menu to an inline searchable list (`pick_playlist`: "‹ Add to playlist" back row, `search_field` 30 high, `pick_row`s with 22×22 covers, "No results"). A click adds with `Duplicates::Ask` and closes (src/ui/mini.rs:2249-2290). Phone: no mini player. Drop it.
11. Player bar output ("Play on") menu (align TOP_END, width 320; src/ui/shell.rs:2574-2576) and tempo popup (speed/transpose/reverb sliders plus room chips, width 248; src/ui/shell.rs:1802-1830). Detailed in §1.4.

### 5.22 Desktop-only aspects summary (for the porting checklist)

- Escape to close, Enter to submit, Ctrl/Shift-click selection, right-click menus, hover-revealed buttons and hover fills: on the phone these become Back, IME action, long-press, and always-visible controls.
- `rfd` native file pickers (src/ui/account.rs:14, 28) become Expo document and image pickers.
- Login child-process webview windows (src/login.rs) become an in-app WebView modal.
- The recognize popout OS window (src/ui/recognize.rs:175-207) becomes a notification. System-output capture becomes the microphone.
- Clipboard copy (`ctx.copy_text`, `share_pending`) for links becomes the Android share sheet (jam link, collaboration invite, Copy link, transfer missed list).
- Tooltips (`on_hover_text`) become long-press tooltips or accessibility labels only.
- The jam deep link (`Link::Jam`) and the start-page settings become Android intent filters.

---

## 6. Karaoke lyrics and animated background

### 6.1 Scope and sources

This section specifies the synced-lyrics renderer and the animated album-art background so they can be rebuilt in React Native Skia + Reanimated without reading Rust. Every claim cites `file:line` in the repo (`C:\Users\arisa\.t3\projects\god-music`).

- `src/ui/karaoke.rs` (4280 lines). This is the karaoke renderer, ported from Better Lyrics `@braccato/core` 1.16 (engine.js, inject.js, instrumental.js, lyrics.css, variables.css) (karaoke.rs:1-20).
- `src/ui/autoscroll.rs` (745 lines). This is desktop middle-click autoscroll. The lyrics view touches it only through `probing()`. It does **not** apply on Android (see "autoscroll.rs").
- `src/shader.rs` (931 lines). This holds the Kawarp background shader (GLSL plus a WGSL twin) and the "frosted glass" dual-Kawase blur.
- `src/art.rs`. This is the cover processing that feeds the shader: a 64×64 tinted, blurred texture, the accent colour and the brightness.
- `src/backdrop.rs`. It is unrelated to the shader: it only handles the Windows 11 Mica/Acrylic window material (backdrop.rs:1-4). When that material is active the page background is not drawn (shell.rs:231-234). Android port: ignore it.
- Supporting files: `src/lyrics.rs` (data model), `src/preset.rs` (`LyricStyle` and `Background` theme knobs plus defaults), `src/theme.rs` (easing and colour helpers), `src/ui/nowplaying.rs` (clock, Frame construction, resume button, plain lyrics, now-playing background), `src/ui/shell.rs` (page background, bg clock), `src/ui/lyric_prefs.rs` (clock smoothing, offsets), `src/audio.rs` (position, latency, level).

Units: egui "points" are logical pixels, so **1 pt = 1 dp** on Android. Themes are written in YouTube Music units where **1 rem = 10 px** (preset.rs:4-6). The default theme `ytm-rs` sets `rem: 16` (assets/themes/presets/ytm-rs.json `lyrics.rem`).

---

### 6.2 Constants

#### karaoke.rs

| Name | Value | Unit | Meaning | file:line |
|---|---|---|---|---|
| `EASE` | cubic-bezier(0.25, 0.1, 0.25, 1) | – | CSS `ease`, the default curve everywhere | karaoke.rs:87 |
| `EASE_IN` | (0.42, 0, 1, 1) | – | CSS `ease-in` | karaoke.rs:88 |
| `EASE_OUT` | (0, 0, 0.58, 1) | – | CSS `ease-out` | karaoke.rs:89 |
| `EASE_IN_OUT` | (0.42, 0, 0.58, 1) | – | CSS `ease-in-out` | karaoke.rs:90 |
| `DECO_EASE` | (0.25, 1, 0.5, 1) | – | `blyrics-decoration-in` (translation/romanization entrance, relayout shifts) | karaoke.rs:92 |
| `SCROLL_EASE` | (0.86, 0, 0.2, 1) | – | Scroll curve when "Quick line changes" is on (and the theme default) | karaoke.rs:94 |
| `RICHSYNC_OFFSET` | 0.150 | s | The clock is shown this far **ahead** for word-synced lyrics | karaoke.rs:99 |
| `LINE_OFFSET` | 0.115 | s | The same for line-synced lyrics | karaoke.rs:100 |
| `ENDING_THRESHOLD` | 0.5 | s | A line within 0.5 s of its end stops counting for the scroll centre | karaoke.rs:102, 1553 |
| `TIME_JUMP` | 0.5 | s | Clock drift beyond this counts as a seek ("jump") | karaoke.rs:103, 1427 |
| `SWIPE_LEAD` | 0.1 | × word dur | Sweep starts 10 % of the word early (letter-wave plan) | karaoke.rs:105, 2551 |
| `SWIPE_DURATION` | 1.6 | × word dur | Sweep runs 1.6× the word's duration | karaoke.rs:106 |
| `SWIPE_START` | (-0.2, 1.4) | word fraction | Gradient **start** stop: from → to | karaoke.rs:107 |
| `SWIPE_END` | (-0.1, 1.5) | word fraction | Gradient **end** stop: from → to (soft edge = 0.1 word) | karaoke.rs:108 |
| `GLOW_RATIO` | 1.2 | × word dur | Glow decay length (`animating` check) | karaoke.rs:109 |
| `GLOW_MIN` | 1.2 | s | Shortest glow decay | karaoke.rs:110 |
| `FADE_OUT` | 0.5 | s | Lit words fade back after a line exits; instrumental fill fade | karaoke.rs:111 |
| `LETTER_WAVE_CREST` | 0.4 | fraction | Point in a letter's float where it crests | karaoke.rs:112 |
| `LONG_WORD` | 1.5 | s | "Held" word threshold at flow time; overwritten by `letter_wave.long_secs` | karaoke.rs:114, 784, 1086 |
| `LINE_SYNC_DELAY` | 0.05 | s | Test-only; production uses `line_stagger` (default 0.05) | karaoke.rs:116-117, 1010 |
| `LONG_GROUP_CHARS` | 20 | chars | A word group longer than this may break mid-group and doesn't wobble | karaoke.rs:119, 752 |
| `USER_SCROLL_RESUME` | 25.0 | s | Autoscroll resumes this long after the last user scroll | karaoke.rs:120, 1634 |
| `DECO_ENTRY` | 0.35 | s | Translation/romanization fade-in and relayout slide duration | karaoke.rs:121 |
| `ROMAN_REM` | 1.6 | × deco rem | Romanization font size | karaoke.rs:123 |
| `TRANS_REM` | 2.0 | × deco rem | Translation font size | karaoke.rs:124 |
| `DECO_ALPHA` | 0.6 | alpha | Translation/romanization text alpha (`--blyrics-translated-color`) | karaoke.rs:125 |
| `GLOW_INVISIBLE` | 0.5/255 | alpha | A glow alpha below this is skipped entirely | karaoke.rs:269 |
| `UNISON_DIM` | 0.6 | × alpha | Unison credit alpha relative to the songwriters (until hovered) | karaoke.rs:902 |
| `BAND` (in `EdgeFade::mesh`) | 2.0 | pt | Height of slices used to fade geometry at the view edges | karaoke.rs:2300 |
| `ROW_FADE` | 0.3 | s | Pill mode: fade of the row just left | karaoke.rs:2794 |
| `SLOT_STEP` | 64 | px | Glow/blur texture sizes are rounded up to multiples of 64 | karaoke.rs:2988 |
| `SPARE_SLOTS` | 8 | count | Recycled textures kept | karaoke.rs:2990 |
| aura `STEPS`, `RINGS` | 48; [(0,1),(0.32,0.57),(0.59,0.27),(0.76,0.1),(1,0)] | – | Aura ellipse mesh (radius fraction, alpha) | karaoke.rs:3225-3226 |
| mini "soft" ladder | [[0.86,1.1],[0.6,2.0],[0.38,3.0],[0.22,4.0]] | [opacity, blur px] | Mini card neighbour lines; anchor forced to 0.5 | karaoke.rs:287-293 |
| Fill::Word flip | 0.18 | s | Word-fill colour transition | karaoke.rs:2486 |
| instrumental fill-in | 0.15 | s | Dots/ring/note fill opacity ramp | karaoke.rs:2893, 3629 |
| instrumental wave period | 1.25 | s | Note wave morph high↔low | karaoke.rs:3639 |
| note glow σ | 5 | viewBox units (24 = 1 em) | `feGaussianBlur stdDeviation=5`, drawn at 0.6 | karaoke.rs:3647-3648, 3679 |
| hover transition | 0.3 | s | `:hover { transition: all 0.3s ease }` | karaoke.rs:1782-1783 |
| scroll anim lifetime | 2.0 | s | ScrollAnims older than this are dropped | karaoke.rs:1640 |
| coast clamp / decay / stop | ±6000; ×(1−3·dt); <20 | pt/s | Touch flick coasting | karaoke.rs:1617, 1624-1625 |
| early select | 2.0 (playing) / 0 (paused) | s | A line is "selected" this long before its start | karaoke.rs:1433 |
| line end pad | 0.05 | s | A line stays selected until max(next.start, own end + 0.05) | karaoke.rs:1439 |
| stale exit | end + 0.5 + 0.05 | s | Exit animation only if exit happens before this | karaoke.rs:1447 |
| scroll trigger threshold | 2.0 | pt | A new scroll target closer than this doesn't animate | karaoke.rs:1593 |
| cull margin | 40 | pt | Blocks fully outside rect ± 40 aren't drawn | karaoke.rs:1688 |
| content inset | 0.25 em each side | pt | Text starts `size*0.25` in from the block's left (and wraps 0.5 em narrower) | karaoke.rs:988, 1692 |
| decoration gap | em/6 | pt | Space above a romanization/translation ("8px at 48px") | karaoke.rs:1033 |
| edge fade zone | min(1.6·size, 0.15·view_h), ≥1 | pt | Top/bottom fade of the lyric column | karaoke.rs:2255 |
| width cap | max(panel_w/12, 22) | pt | Font size cap (≈12 CJK chars per row) | karaoke.rs:309 |

#### Theme defaults that act as constants (`LyricStyle::default`, preset.rs:579-724)

These are the values when a theme leaves a field out. The default theme `ytm-rs` overrides only `rem: 16`, `opacity_transition.secs: 0.195` and `blur_transition.secs: 0.35` (ytm-rs.json `lyrics`).

| Field | Default | Meaning | preset.rs |
|---|---|---|---|
| `agent_align` | Stock | v2/v3 right, v1000 centre | 582 |
| `weight` | Bold | line weight | 583 |
| `font` | "inter" | lyric family | 584 |
| `rem` | 10.0 (ytm-rs: **16**) | pt per rem | 585 |
| `font_rem` | [[0, 3.0]] | font size in rem by min window width | 586 |
| `fullscreen_scale` | 1.0 | | 588 |
| `line_height` | 1.333 | × size | 589 |
| `letter_spacing_em` | 0 | | 590 |
| `line_padding_rem` | 2.0 | space above **and** below each line | 591 |
| `padding_inline` | [0, 0] px (×rem/10) | column inline padding | 592 |
| `anchor` | 0.37 | active line centre at 37 % of view height | 593 |
| `fill` | Sweep | | 594 |
| `dim_alpha` | 0.3 | unsung word alpha | 595 |
| `sung_color` | "white" | | 596 |
| `past`, `upcoming` (+ `_line_synced`) | [] → (1, 0) | [opacity, blur] ladders | 599-602 |
| `opacity_transition`, `blur_transition` | {frac 0, secs 0.2, delay 0} | (ytm-rs: 0.195 / 0.35) | 278-281, 605-606 |
| `scroll_opacity` | 1.0 | | 614 |
| `line_fade_secs` | 0.33 | line-synced word fade | 619 |
| `rest_scale` / `active_scale` / `scale_secs` | 0.95 / 1.0 / 0.166 | line scale | 622-624 |
| `letter_wave` | on, crest 0.05 em, settle 0.02 em, secs 0.9, emphasis 1.11, long_secs 1.5, min_secs 0, max_letters 0, rest_scale 1.0, glow_rem 0 | | 327-331 |
| `wobble` / `wobble_secs` | true / 1.0 | | 629-630 |
| `word_rise_px` / `word_rise_secs` | 0 / 0.4 | | 632-633 |
| `word_rest_scale` | 1.0 | | 634 |
| `active_alpha` | 1.0 | | 637 |
| `sweep_lead` / `sweep_ratio` | 0.1 / 1.6 | | 638-639 |
| `glow_ratio` / `glow_min_secs` | 1.2 / 1.2 | | 640-641 |
| `glow_color` / `glow_alpha` / `long_glow_alpha` / `glow_rem` | "white" / 0.5 / 0.5 / 0.8 | | 643-646 |
| `sweep_band_width` | 0.6 | | 648 |
| `background_em` / `background_alpha` / `background_weight` | 0.75 / 0.78 / Semibold | background vocals | 651-653 |
| `instrumental` | Note | | 654 |
| `credits_alpha` | [0.2, 0.85] | [rest, focused] | 658 |
| `rest_saturate` | 1.0 | | 674 |
| `line_stagger` | 0.05 | s between line-synced words | 676 |
| `background_gap_em` | 0.1 | | 686 |
| `word_shadow_blur` | 1.0 | | 688 |
| `credits_weight` | Regular | | 696 |
| `resume_look` | [10 px radius, 0.10 fill, 0.2 outline] | resume button | 701 |
| `scroll_secs` / `scroll_ease` / `scroll_offset` / `early_scroll` | 0.75 / [0.86,0,0.2,1] / 0.5 / 0.54 | `--blyrics-scroll-*` | 719-722 |

#### autoscroll.rs (desktop middle-click autoscroll)

| Name | Value | Unit | Meaning | file:line |
|---|---|---|---|---|
| `DEAD_ZONE` | 14.0 | pt | Pointer within this distance of the marker: no scroll | autoscroll.rs:17 |
| `PROBE` | 0.05 | pt | Invisible nudge sent to test whether anything scrolls | autoscroll.rs:19 |
| `SPEED` | 5.0 | pt/s per pt | Linear speed past the dead zone | autoscroll.rs:21 |
| `ACCEL` | 0.04 | pt/s per pt² | Quadratic term | autoscroll.rs:22 |
| `MAX_SPEED` | 6000.0 | pt/s | Cap | autoscroll.rs:23 |
| `EASE` | 0.08 | s | Time constant for smooth-scroll easing of the speed | autoscroll.rs:25 |

#### shader.rs / art.rs / lyrics.rs

| Name | Value | Meaning | file:line |
|---|---|---|---|
| `SIZE` | 64 | Background art texture is 64×64 RGBA | art.rs:17 |
| `TINT` | 0.45 | Dark pixels pulled up to 45 % toward the accent | art.rs:20 |
| `TINT_LUMA` | 110 | Tint target accent capped at this luma (0-255) | art.rs:24 |
| `VIVID_SCORE` | 0.05 | Pixel scoring threshold for the vivid bucket | art.rs:26 |
| `VIVID_SHARE` | 0.015 | A hue group must hold ≥1.5 % of pixels | art.rs:29 |
| `HUE_BINS` | 12 | 30° hue sectors | art.rs:32 |
| `ACCENT_LUMA` | 90 | Minimum UI accent luma | art.rs:34 |
| `GREYSCALE` | 0.05 | Below this colourfulness = greyscale | art.rs:36 |
| `READABLE_KNEE` / `READABLE_CAP` | 0.2 / 0.3 | "Dim bright covers" curve | art.rs:375-377 |
| `WGPU_DRAWS` | 8 | Uniform buffers per frame (wgpu only) | shader.rs:265 |
| `LEVELS` | 6 | Frosted-glass mip levels | shader.rs:679 |
| uniform buffer | 48 bytes = 12 f32 | WGSL `U` layout | shader.rs:117-129, 345 |
| `INSTRUMENTAL_GAP_MS` | 5000 ms | Gaps longer than 5 s become instrumental lines | lyrics.rs:1335 |
| `Background::default` | mode CoverStatic, intensity 1.0, saturation 1.5, speed 1.0, scale 1.2, np_dim 0.25, page_dim 0.5, reactive 1.0, audio_speed 0, scrim 0, crossfade_secs 1.4, crossfade_delay 0, beat_threshold 0, auto_dim 0, dither 0.006, blur_passes 6, np_contrast 1.0 | theme background defaults | preset.rs:144-177 |
| Onii-Sound background | mode **kawarp**, solid #0c0a0e, **np_dim 0.85**, **scrim 0.3** | default theme | ytm-rs.json |

---

### 6.3 Data model consumed (lyrics.rs)

```
enum Sync { None, Line, Word }                         // lyrics.rs:183-187
struct Part  { start: i32 ms, dur: i32 ms, text: String, bg: bool }  // :191-197  (syllable, word or several words; bg = background vocal)
struct Line  { start: i32 ms, dur: i32 ms, text, parts: Vec<Part>,   // :200-215
               agent: Option<"v1"|"v2"|…|"v1000">, instrumental: bool,
               translations: Vec<(lang, text)>, romanization: Option<String>, timed_roman: Vec<Part> }
struct Lyrics { lines, sync, provider, language, songwriters: Vec<String>, unison: Option<UnisonCredit> } // :224-234
struct UnisonCredit { video_id, submitter: Option<(displayName, keyId)> }  // :238-252
struct LyricsSet { sources: Vec<Lyrics> }                                 // :277-281
```

- **Sync type** (`derive_sync`, lyrics.rs:265-273). It is `Word` if any non-instrumental line has a part with `dur != 0`. Otherwise it is `None` if every line has `start == 0`, and `Line` in all other cases.
- **Instrumental lines** are synthesized (lyrics.rs:1338-1373). A line with `dur < 0` runs to the next line's start, or to the song's end for the last line. A gap longer than 5000 ms before the first line, between lines, or after the latest end becomes `Line{instrumental:true, start, dur}` with empty text.
- **Duets** come from `agent`. `v1000` means everyone. An instrumental line takes the agent of the nearest sung line: the first one after it with an agent, else the last one before it (`nearest_agent`, karaoke.rs:2195-2197).
- **Translation**: the shipped `translations` match the target language exactly, then by base language (`shipped_translation`, lyric_prefs.rs:166-174). Otherwise the fetched extras are used. Both are skipped when they equal the line text (case-insensitive, trimmed) (nowplaying.rs:2183-2208).
- **Romanization**: `romanization` (text). When `timed_roman` is non-empty it renders as **timed karaoke words** (`Roman::Timed`), else as plain text (`Roman::Text`). Extras are the fallback. Both are skipped for instrumental lines and when equal to the text (nowplaying.rs:2185-2196, karaoke.rs:843-846).
- **Copy text**: `line_words`, the main parts joined with whitespace collapsed, then the background parts (lyrics.rs:375-383).

**How the three sync types render:**

| Sync | Renderer | Words | Fill |
|---|---|---|---|
| `Word` | karaoke view, `richsync = true` (karaoke.rs:2165) | provider parts split on whitespace, time pro-rated by characters | sweep per word (gradient wipe) with letter wave, wobble and glow |
| `Line` | karaoke view, `richsync = false` | `line_synced_parts_with(line, line_stagger)`: each whitespace token is a zero-duration word starting `line.start + k·stagger` (k = word index; whitespace chunks reuse the next start) (karaoke.rs:669-688) | whole-word fade-in over `line_fade_secs` (0.33 s), staggered 50 ms per word, plus a glow that decays over `glow_min_secs` |
| `None` | `plain_lyrics`, a plain scroll list, not the karaoke view (nowplaying.rs:2159-2160, 2318-2353) | – | none |

---

### 6.4 Clock and timing

The display clock `t` passed to the view is built in nowplaying.rs:2219-2223:

```
pos   = audio.position_smooth() - audio.lyric_latency()       // audible position
pos   = lyric_clock.tick(pos, playing, now, speed)            // smoothing, never backwards
t     = pos - (global_offset + song_offset[video|source] + (richsync ? word_trim : line_trim))
// inside the view (karaoke.rs:1424):
t_view = t + (richsync ? 0.150 : 0.115)
```

- `position_smooth()` takes the engine position, updated every ~100 ms, and extrapolates it while playing by `min(age, 250 ms) * speed` (audio.rs:203-210).
- `lyric_latency()` is the output buffer latency × playback speed. It is 0 when casting (audio.rs:233-242).
- **Clock.tick** (lyric_prefs.rs:184-203):
  ```
  if !playing || !wasPlaying || firstFrame: shown = pos
  else: dt = now - wall; predicted = shown + dt*speed; err = pos - predicted
        if |err| > 0.25: shown = pos            // snap
        else: shown = max(predicted + err*min(dt*6,1), shown)   // ease toward audio, never backwards
  ```
- The offsets are user settings stored at 0.1 s steps (lyric_prefs.rs:72-74, 145-163). They are all **subtracted**, so a positive offset makes lyrics later.
- **Scroll clock**: `scroll_time = t_view + scroll_offset` (default 0.5 s) (karaoke.rs:1474). Scrolling therefore runs 0.5 s ahead of the highlight.
- **Jump detection** (karaoke.rs:1426-1430): `drift = playing && wasPlaying ? (t - last_t) - (now - last_wall) : (t - last_t)`, and `jumped = |drift| > 0.5 || first frame`.
- **Seek on click** returns the line's own start in lyric time (`line.start/1000`) (karaoke.rs:2078-2079). The caller converts it back: `at = s + offset + latency` (nowplaying.rs:2253-2256).

---

### 6.5 Resolved style per frame (`Cfg::new`, karaoke.rs:298-487)

**Font size** (karaoke.rs:299-326):
```
rem   = style.rem
steps = last font_rem entry whose min_width <= viewport_w        (viewport = window width)
vw    = first font_vw_steps entry with viewport_w < below_px → [lo,vw,hi], else font_vw
full  = font_vw_full if fullscreen
step  = (full ?? vw) ? clamp(viewport_w*vw/100/rem, lo, hi) : (steps ?? font_rem[0][1] ?? 3.0)
size  = step*rem * (fullscreen && !full ? fullscreen_scale : 1)
cap   = max(panel_w/12, 22);  if size > cap { rem *= cap/size; size = cap }
if own.size (compact views): fixed=round(own.size); rem *= fixed/size; size = fixed
rounded = max(round(size * own.scale), 1); rem *= rounded/size; size = rounded   // whole points only
```
`own.scale` is Settings › Lyrics text size, range 0.6-1.8 in steps of 0.1 (lyric_prefs.rs:33). `own.deco_scale` is the translation size, 0.6-2.0 (lyric_prefs.rs:35).

**Derived values:**
- `padding` (above and below each line). If `line_padding_vh = [lo,vh,hi]` it is `clamp(viewport_h*vh/100, lo, hi)`. Otherwise it is `rem * (fullscreen ? fullscreen_padding_rem ?? line_padding_rem : line_padding_rem)`, and `own.padding` overrides either (karaoke.rs:327-330, 349).
- `line_h = size * line_height` (karaoke.rs:500-502).
- `spacing` (letter-spacing) `= letter_spacing_em * size` (karaoke.rs:351).
- `target_ratio = clamp(own.anchor ?? style.anchor, 0.1, 0.7)` (karaoke.rs:352).
- `deco_rem = size/3 * deco_scale`. Romanization font = Semibold `deco_rem*1.6`; translation = Semibold `deco_rem*2.0` (karaoke.rs:490-526).
- Background vocal font = `bg_weight` at `size*background_em` (karaoke.rs:518-520).
- `pad` (column inline padding): `fullscreen_inline` in fullscreen, else `padding_vw → clamp(viewport_w*vw/100, lo, hi)` on both sides, else `padding_inline[i]*rem/10` (karaoke.rs:395-402).
- `active` colour = `paint(sung_color, accent)` with alpha `active_alpha` (karaoke.rs:339). `glow` = `paint(glow_color, accent)` (karaoke.rs:342). `paint()` maps `"accent"|"cover"` to the accent colour, `"white"|""` to white, and `"#rrggbb"` to that hex (preset.rs:2050-2056).
- `ink` (compact views) replaces every colour (karaoke.rs:332-385).

**Onii-Sound at text scale 1 on a wide window:**

| Value | Amount |
|---|---|
| size | 3·16 = **48 pt** |
| line_h | **63.98 pt** |
| padding | 2·16 = **32 pt** |
| single-row block height | 32 + 64 + 32 = **128 pt** |
| glow radius | 0.8 rem = **12.8 pt** (σ = 6.4 pt) |
| deco_rem | 16 |
| romanization font | **25.6 pt** semibold |
| translation font | **32 pt** semibold |
| background vocal font | **36 pt** semibold |
| content inset | 12 pt on each side |
| letter crest / settle | 2.4 pt / 0.96 pt |
| wobble shift | 2.4 pt |
| edge fade zone | min(76.8, 0.15·view_h) |

---

### 6.6 Layout algorithm

#### Tokenizing (karaoke.rs:629-659, 669-688)

- **`split_part(Part)`** splits a part's text into whitespace runs and non-whitespace runs. A non-space run of n characters gets `start = part.start + round(part.dur*cursor/total)` ms and `end = part.start + round(part.dur*(cursor+n)/total)` ms, where `cursor` counts the non-space characters before it and `total` is the part's non-space character count. Time is converted to seconds, and `bg` is inherited from the part.
- **Line-synced lines** get synthetic parts with `dur = 0` and starts staggered by `line_stagger`.

#### Flow (`flow`, karaoke.rs:710-840)

1. **Over-long tokens.** A token that is not a space, not a joining script (Arabic, Syriac, Thaana, NKo, Mongolian, Arabic presentation forms; karaoke.rs:691-693) and not RTL, has 2 or more characters, and is wider than `max_w` is split into single characters. They share its time evenly: `start_i = start + dur*i/n`, `dur_i = dur/n` (karaoke.rs:719-730).
2. **Groups.** Consecutive non-space tokens with the same `bg` flag form a *group* (`.blyrics-word-group`) (karaoke.rs:731-740).
3. **Space width** `space_w = max(width(" "), font.size*0.25) + word_gap` (karaoke.rs:741).
4. **Greedy wrap.** For each group, `w = Σ (tokenWidth + spacing*charCount)`. The group is `long` when its text exceeds 20 characters, and `breakable = long || w > max_w`. A non-breakable group that doesn't fit (`x>0 && x+sp+w > max_w`) moves whole to a new row. Breakable groups break between tokens wherever a token would overflow (karaoke.rs:747-797).
5. **Word geometry.** Each word gets `pos = (x, row*line_h + (line_h - glyphH)/2)`, so it is vertically centred in its row. It also records `w`, `h`, `group`, `letters`, `rtl`, `spacing`, `long = dur > 1.5`, and `line_synced = dur <= 0` (karaoke.rs:777-792).
6. **`letters`** (per-letter mode) is false for joining scripts and RTL text (karaoke.rs:754). It is later also turned off if `letter_wave.on` is false, if `dur < wave.min_secs`, or if the word has more letters than `wave.max_letters` (when that is non-zero) (karaoke.rs:1080-1092).
7. **Groups record** `{first, words: range, wobbles: !long}` (karaoke.rs:796).
8. **Bidi.** In an RTL line every row is mirrored: `x = rowW - x - w`. Within any row, a run of ≥2 consecutive words whose direction differs from the line's (for example Latin inside Hebrew) is reversed back to keep its order (karaoke.rs:803-826).
9. **Row alignment.** Right shifts a row by `max_w - rowW`; Centre shifts it by `(max_w - rowW)/2` (karaoke.rs:828-836).
10. **Size.** `height = rows * line_h` (0 if there are no words); `width` = the widest row (karaoke.rs:837-839).

**Optional `balance`** (`text-wrap: balance`, karaoke.rs:858-886). If the full-width flow has ≥2 rows, binary-search 6 iterations between `max_w/rows` and `max_w` for the narrowest width with the same row count. Then shift the words back to the column edge or centre.

#### Block (one lyric line, `build_block`, karaoke.rs:969-1114)

- **Alignment** (karaoke.rs:972-985). The base is Center if the view is `centered`, else Left. The agent then decides:
  - `Stock`: v2/v3 → Right, v1000 → Center.
  - `OnlyV1Left`: v1/none → Left, anything else → Right.
  - `Same`: the base.

  An RTL line (`rtl_base(text)`) then swaps Left↔Right.
- **Width.** `full_w = max(width - 0.5*size, 40)`, where `width` is the panel width minus inline padding. Lines are wrapped at `content_w = max(full_w / max_scale, 40)`, with `max_scale = max(active_scale, hover_scale ?? 1, 1)`, so a scaled-up active line never overflows (karaoke.rs:986-989). After layout, every item is shifted by the inset (`Right: full_w - content_w`, `Center: half that`) (karaoke.rs:1094-1112).
- **Vertical stack**, starting at `y = padding`:
  1. **Main words**: `flow(main tokens, main font, content_w, line_h, align, rtl, spacing, word_gap)` (karaoke.rs:1014-1020).
  2. **Background vocals**, if any non-space bg token exists: `y += size*background_gap_em` (0.1 em). Then `flow` with the bg font, **the same `line_h` as the main row**, `spacing*bg_em` and `word_gap*bg_em` (karaoke.rs:1021-1032).
  3. **Romanization pill**: `y += size/6`.
     - Padding `pad = (0.75·deco_rem, 0.25·deco_rem)`; `inner_w = content_w - 2·pad.x - 2`.
     - Timed: a left-aligned `flow` with row height = the font's row height and no spacing.
     - Text: a wrapped paragraph whose rows are aligned to the line's alignment (`deco_galley`/`align_rows`, karaoke.rs:942-966).
     - Pill size = `inner + 2·pad + (2,2)`, x by alignment within `content_w`. Timed words are offset by `pill.min + pad + (1,1)` (karaoke.rs:1034-1066).
  4. **Translation**: `y += size/6`. A paragraph wrapped at `content_w` with rows aligned, x by alignment (karaoke.rs:1067-1078).
  5. `height = y + padding` (karaoke.rs:1079).
- **Instrumental block**: `height = 2·padding + line_h` and no words (karaoke.rs:1006-1009).

#### Credits block (karaoke.rs:2122-2149)

It is appended after the last line if there are songwriters or a Unison credit.
- Text: "Written by X" or "Written by A, B and C" via `tr!`.
- Font: `credits_weight` (Regular) at `max(size*0.4, 12)`.
- Unison credit font: Regular `max(writers_size*0.7, 11)` (karaoke.rs:897-899). It sits one row if it fits, else one row per linked part (karaoke.rs:907-928). The gap below the writers is `0.4·font.size`.
- Height = `writers + gap + unison + credits_margin_rem*rem + 2·padding`.
- Align: Center if `centered || credits_center`, else Left.

#### Document layout (`relayout`, karaoke.rs:2103-2187)

- Blocks are stacked with no gaps: `top_i = Σ heights` (the padding lives inside each block).
- `pad_top = max(view_h*target_ratio - first_h/2, padding_top)`, so the first line's centre sits at the anchor.
- `pad_bottom = max(want - content, view_h - content, view_h*(1-ratio) - trailing, 0)`, where `want = lastCentre + view_h*(1-ratio)` and `trailing = creditsH + lastLineH/2` (karaoke.rs:2157-2164).
- `content_h = pad_top + content + pad_bottom`; `max_scroll = max(content_h - view_h, 0)`.

**Relayout in place.** If the line count, sync type, starts and word counts are unchanged (`same_lines`), for example when translations arrive or the window resizes, line states are kept. Each block whose top moved by more than 0.5 pt (with an unchanged width) gets a `Shift{start, delta}` that slides it into place over 0.35 s with `DECO_EASE`, and the view re-scrolls (karaoke.rs:2166-2179). Otherwise all state is reset.

---

### 6.7 Line state machine (karaoke.rs:1432-1457)

For each sung or instrumental line `i` (credits excluded):

```
next   = start of line i+1 (∞ if last)
end    = max(next, start + dur + 0.05)
early  = playing ? 2.0 : 0.0
selected_now = t + early >= start && t < end
if  selected_now && !st.selected: st.selected = true;  st.exit = None
elif !selected_now && st.selected:
      st.selected = false
      st.exit = ((playing || jumped) && t <= end + 0.55) ? Some(now) : None   // exit animation start (wall clock)
      st.exit_t = t                                                            // which words had started
elif !selected_now && jumped: st.exit = None
if st.exit && now - exit > max(exit_fade.secs + exit_fade.delay, scale_secs, line_exit.secs): st.exit = None
sung_now = st.selected && t >= start          // the "active" (on) line
```

Note: a line stays selected, and so lit, **until the next line starts** (or its own end plus 50 ms, whichever is later). Overlapping duet lines can be selected at the same time.

---

### 6.8 Line-level visuals (paint loop, karaoke.rs:1669-2089)

#### Transform (`Xf`, karaoke.rs:2224-2248)

- `block_rect = (x0, top, line_w, height)`, where `x0 = rect.left + pad.0` and `line_w = rect.w - pad.0 - pad.1`.
- `content = (x0 + 0.25·size, top)`.
- `top = rect.top - scroll_top + pad_top + block.top + dy`, where `dy` is the scroll and shift animations.
- Scale origin: Left → (block.left, block.centerY); Right → (block.right, block.centerY); Center → (max(block.centerX, content.x), block.centerY).
- `point(p) = origin + (content + p - origin) * scale`.

#### Line scale (karaoke.rs:1834-1849)

```
if st.selected && t >= start:  scale = lerp(rest_scale 0.95, active_scale 1.0, scale_ease(EASE)((t - start)/scale_secs 0.166))
elif st.exit:                  scale = lerp(1.0, 0.95, scale_exit_ease(EASE)((now - exit)/0.166))
elif hover_scale (pointer):    scale = lerp(0.95, hover_scale, EASE(anim_bool(hovered, 0.3)))
elif user scrolling && scroll_scale: scale = scroll_scale
else scale = 0.95
```
Entry is driven by **song time**, exit by **wall time**.

#### Opacity and blur ladders (karaoke.rs:1747-1811)

- The tables are `past`/`upcoming` for word-synced lyrics, and `past_lines`/`upcoming_lines` for line-synced (falling back to `past`/`upcoming`).
- `ladder(table, d)` returns `table[d-1]`, or the last entry, or (1, 0) if the table is empty (karaoke.rs:272-274).
- `first_active` = the first line in the scroll-active set. `last_sung_now` = the latest line with `selected && t >= start`.

```
on = sung_now
target =
  on                                         → (line-synced ? active_opacity_line_synced ?? 1 : 1, 0)
  (hovered && hover_reveal) || pre_sharp     → (1, 0)      // pre: t ∈ [start - pre_sharp_secs, start)
  user scrolling || (panel_reveal && pointer in panel) → (scroll_opacity, 0)
  i < first_active                           → ladder(past, first_active - i)
  i > last_sung_now                          → ladder(upcoming, i - last_sung_now)
  no first_active && is_past                 → ladder(past, lines_n - i)
  nothing sung yet                           → ladder(upcoming, i + 1)
  else                                       → (1, 0)
if hover_opacity && hovered && !on: target.opacity = hover_opacity
```

- `is_past = i < first_active`, or, when nothing is active, `t >= line0.start`.
- **Transition timing.** A hovered line with `hover_reveal` uses (0.3 s, 0). Otherwise the duration is `line_dur*frac + secs` with `delay`, taken from `active_*_transition` (on), `past_*_transition` (past), or `opacity_transition`/`blur_transition`. While user scrolling, `scroll_transition` (and `scroll_opacity_transition`) replace them. The curve is `line_ease` ?? EASE (karaoke.rs:1780-1800).
- **`Trans`** (karaoke.rs:1135-1167) is a CSS transition. The first `set` snaps to the target. A later target change starts from the current value: `value = lerp(from, to, ease(clamp((now - start - delay)/dur)))`.
- **Blur target** is forced to 0 while the line is exiting (karaoke.rs:1802).
- **`active_blur_from`**: while `sung_now && t < start + blurDur`, `blur = lerp(from, 0, EASE((t-start)/blurDur))` (karaoke.rs:1805-1811).
- **Theme edge fade** (`edge_fade` [top, bottom] fractions, default 0) multiplies opacity by `clamp((centreY - rect.top)/(rect.h*top))·clamp((rect.bottom - centreY)/(rect.h*bottom))` (karaoke.rs:1812-1816).

**Unsung ("dim") alpha** (karaoke.rs:1817-1823):
- `hover_dim_alpha` if hovered and not on.
- `hover_unsung_alpha` if hovered and on.
- `reveal_dim_alpha` while user scrolling, hovered, or panel-revealed.
- `past_dim_alpha` for past lines.
- Otherwise `dim_alpha` (0.3).

**Dim tint** (karaoke.rs:1824-1832):
- `past_color` for past lines that aren't on.
- Otherwise the singer's unsung tint: white, or the agent colour if `dim_from_agent`.
- If `rest_saturate < 1` and the line isn't on, the tint is desaturated by `lerp(rest_saturate, rest_saturate_far, min((|a - i| - 1)/3, 1))`, where `desaturate(c, k)` = lerp(grey(0.299,0.587,0.114), c, k) (karaoke.rs:2526-2529).

**Singer colours** (`agent_color`, karaoke.rs:504-513): `v<n>` maps to `agent_colors[n-1]` as (lit, unsung = `dim_from_agent ? c : white`). With no entry it is (active, white).

#### Blurred lines (karaoke.rs:1973-2028)

- If `blur > 0.05`, the whole line is drawn as **one Gaussian-blurred image** with σ = `round4(blur)` pt, where `round4(x) = round(x·4)/4` (CSS `filter: blur(r)` has σ = r) (karaoke.rs:1986, 3207-3208).
- The image contains every word at alpha `dim` (bg words at `dim*background_alpha`), the timed romanization words at `dim`, text decorations at 0.6, and the romanization pill (5 % fill plus 1 px 10 % border) (karaoke.rs:1995-2019, 3422-3442).
- It is tinted `dim_tint` at `opacity*(1 - sharp)`.
- **`sharp`** (karaoke.rs:1975-1983): it is 1 if `blur ≤ 0.05`. For the on line it is `1 - clamp(blur/from)` with `from = max(0.05, active_blur_from, upcoming[0].blur, past[0].blur)`. Otherwise it is 0.
- So a line that isn't on and is blurred shows **only** the blurred image, which never shows lit words. A line turning active cross-fades from its blurred copy to the sharp karaoke render as the blur transition runs.
- Skia: render the line's dim content into a `saveLayer` with `ImageFilter.MakeBlur(σ, σ, clamp)`, alpha `opacity*(1-sharp)`. Draw the sharp render at `opacity*sharp`.

#### Edge fade of the whole column (always on, karaoke.rs:2254-2361, call at 2098)

- `zone = max(min(1.6·size, 0.15·view_h), 1)`.
- Each lyric vertex (everything painted after the column overlays) is multiplied by `k(y) = s((y - top)/zone) · s((bottom - y)/zone)` with `s(x) = smoothstep = x²(3-2x)`, x clamped to [0, 1].
- Geometry crossing a zone is sliced into ≤2 pt bands so the fade is smooth.
- Skia: draw all lyrics into a `saveLayer`, then draw a rect with a vertical gradient alpha `k(y)` in `BlendMode.DstIn`. The gradient is a smoothstep, so use many stops or a tiny runtime shader `return half4(k(y))`.

#### Other per-line theme decorations (only when the theme sets them)

| Knob | What it draws | file:line |
|---|---|---|
| `column_overlays` | Soft ellipses under the column (`overlay_light`: 4 rings (0,1),(0.4,0.55),(0.72,0.18),(1,0), 40 steps) | karaoke.rs:1663-1665; shell.rs:283-303 |
| `hover_box [alpha, radius px]` | Box behind the hovered line, shrunk 0.4·padding vertically, white `alpha·k` (k = anim_bool 0.2 s), radius `r·rem/10`. Optional `hover_box_pop [from, secs]` scales `lerp(from, 1, bezier(0.34,1.56,0.64,1))`; `hover_box_line` = 1 px outline alpha | karaoke.rs:1867-1881 |
| `aura [alpha, bleed px]` | On the active line: an ellipse mesh, brightest at 16 % from the left, over the block expanded by (bleed, 0.4·bleed)·rem/10. With `aura_colors` there are n pools, each `1.5/n` wide, at `k/n - 0.1` | karaoke.rs:1882-1897, 3224-3245 |
| `marker_px [w,h,alpha,left]` | Bar left of the active line, centred vertically, radius w/2. Multiple `marker_colors` give vertical gradient segments; `marker_colors_alt` for right-aligned singers; `marker_hover` alpha on a hovered line | karaoke.rs:1898-1906, 2532-2546 |
| `active_glow [px, alpha]` / `hover_glow` | Whole-line blurred copy under the words. Per colour ci: radius `round4(px·rem/10·(1+ci)·4)`, alpha `a·k·opacity/n·2`; k = anim_bool 0.3 s. Only when blur ≤ 0.05 | karaoke.rs:1907-1940 |
| `line_exit [rem, secs]` | Exiting line slides x by `±rem·rem_pt·EASE((now-exit)/secs)` (`line_exit_by_side` flips it for right-aligned lines) | karaoke.rs:1852-1855 |
| `line_enter [rem, secs]` | Entering line slides from `side·rem·(1-EASE((t-start)/secs))`, side = +1 for Right, −1 otherwise | karaoke.rs:1857-1865 |

---

### 6.9 Per-word fill (`paint_words`, `word_look`, karaoke.rs:2426-2510, 2740-2885)

#### Draw order per line

1. One mesh holds every word's **dim copy**, colour `tint.unsung` at alpha `dim*opacity`, or `dim*background_alpha*opacity` for bg words. Optional word shadows go under it (karaoke.rs:2758-2791).
2. Then, per word: a glow placeholder followed by the **lit copy** (karaoke.rs:2809-2884). The glows are rasterized at the end of the frame and inserted at their placeholders, so each glow is **under its own lit text and above all dim text** (karaoke.rs:2878, 2097).

The lit copy is the same glyphs in `tint.lit` at alpha `look.opacity * opacity`, masked by a horizontal linear gradient.

#### LitState (karaoke.rs:2387-2411)

`live = (sung_now || st.selected) && !exit`. `exit = (now - exitWall, exit_t)`.

#### word_look

```
glow_alpha = long ? long_glow_alpha : glow_alpha                 // 0.5 / 0.5
NONE = {opacity 0, start -0.2, end -0.1, glow 0}
FULL(o) = {opacity o, start 1.4, end 1.5, glow 0}

if exit:                                                          // lit words fading back
   if exit_t < w.start: return NONE                               // never started: reset
   p = max(since - exit_fade.delay, 0)/exit_fade.secs              // default 0 / 0.5 s
   look = FULL(min(lerp(1, sung_fade?[0] ?? 0, EASE(p)), 1))
   if glow_fade_secs > 0: look.glow = glow_radius((exit_t - start) + since,
                                min(max(dur*glow_ratio, glow_min), glow_fade + exit_t - start), glow_rem*rem, glow_ease)
   return look
if !live: return NONE
e = t - (fill == Line ? line.start : w.start)
if e < 0: return NONE
glowR = glow_alpha < 0.5/255 ? 0 : (letters && wave.glow_rem > 0 ? wave.glow_rem : glow_rem) * rem
base = match fill:
  Word  → FULL(EASE(e/0.18))  with glow = glow_radius(e, glow_min, glowR)
  Line  → FULL(EASE(e/line_fade_secs)) with glow = glow_radius(e, glow_min, glowR)
  Sweep & line_synced (dur==0) → FULL(EASE(e/line_fade_secs)) with glow = glow_radius(e, glow_min, glowR)
  Sweep:
     d  = max(dur, 0); sd = d*sweep_ratio(1.6)
     p  = sd <= 0 ? 1 : clamp((e + d*sweep_lead(0.1)) / sd, 0, 1)        // linear!
     start = lerp(-0.2, sweep_end[0] (1.4), p)
     end   = sweep_soft ? start + sweep_soft : lerp(-0.1, sweep_end[1] (1.5), p)
     glow  = glow_radius(e, max(d*glow_ratio, glow_min), glowR)
     opacity = 1
then modifiers, innermost first (karaoke.rs:2456-2481):
  sung_fade [a, secs]: if e > d: opacity = lerp(opacity, a, EASE((e-d)/secs))
  background_sung_alpha a: if bg && e > d: opacity = lerp(base.opacity, a, EASE((e-d)/0.3))   (overrides sung_fade's opacity)
  background_lit_alpha a: if bg && e <= d: opacity *= a
  word_bounce.from_alpha f > 0: opacity *= lerp(f, 1, EASE(e / bounce_secs))
glow_radius(e, dur, from, ease) = (0 <= e < dur) ? from*(1 - ease(e/dur)) : 0     (karaoke.rs:2513-2518)
```

**Sweep timing with the defaults.** The gradient's leading stop `end = -0.1 + 1.6p` reaches 0 at e = 0 and reaches 1 at e = d. The wipe therefore enters the word exactly at the word's start and finishes exactly at its end. The trailing stop finishes at e = 1.1d. The soft edge is 0.1 of the word width, plus 1 pt.

**Skipping.** A word is skipped if `opacity ≤ 0 || end ≤ 0` (karaoke.rs:2830).

#### Gradient mask (`lit_gradient`, karaoke.rs:2714-2737)

The alpha is a linear ramp, never a hard box:
- **Word mode**: `xs = wordLeft + W·start`, `xe = wordLeft + W·end + 1`. Alpha is 1 for x ≤ xs, 0 for x ≥ xe, linear between.
- **RTL word mode**: mirrored from the right. `xs = wordRight - W·start`, `xe = wordRight - W·end - 1`.
- **Letter mode** (`w.letters`): the ramp is in **letter-index space**, so every letter covers an equal 1/n slice regardless of glyph width. For glyph `i` of `n` with screen box `[l, l+gw]`, `x_at(v) = l + (v·n - i)·gw`, then `xs = x_at(start)`, `xe = x_at(end) + 1`. Each glyph therefore gets its own ramp segment.
- `word_box` is the word's box after wobble and line transform (karaoke.rs:2833-2837).

Skia: draw the word's lit glyphs with a `LinearGradient` shader (stops [xs:α1, xe:α0]) as a `DstIn` mask inside a `saveLayer`, or set the paint's shader to a gradient of `litColor`→transparent. Letter mode needs a separate gradient per glyph, or one runtime shader that maps x to letter-index space using a glyph-boundary array.

#### Optional effects inside paint_words

- **Stroke** (`stroke_em > 0`): 4 copies of the lit glyphs offset by ±`stroke_em·size` in x and y, in `stroke_color`, with the same gradient (karaoke.rs:2844-2850).
- **Sweep band** (`sweep_band` colours): while the sweep is running and not exiting, a triangular-profile band of each colour sits behind the leading edge. With `step = band_width/stops·W` and `lead = wordLeft + W·start`, band `si` spans `[lead - step(si+1), lead - step·si]` with a peak in the middle (karaoke.rs:2852-2863).
- **Word shadow `[down px, alpha]`**: two black copies on the dim layer, offset down by `down·(1 - 0.4·word_shadow_blur)·rem/10` at 0.6·a and `down·(1 + 0.2·word_shadow_blur)·rem/10` at 0.4·a. With `word_shadow_unsung` it is drawn only before a word is lit (karaoke.rs:2773-2783).
- **Pill `active_row` mode**: only the row of the latest started word lights. The row above fades out over 0.3 s after the next row's first word starts, and bg words never light (karaoke.rs:2792-2829).

---

### 6.10 Per-letter and per-word motion (`word_glyphs`, karaoke.rs:2632-2683)

The transforms are applied in this order to each glyph rect (in line-content coordinates, before the line transform). `em = word font size`, `e = t - w.start`.

1. **Base**: `w.pos + glyph.pos + (spacing·glyphIndex, rise)`.
2. **Rise** (theme `word_rise_px`/`word_rest_em`, defaults 0): `rise = (rise_px·rem/style.rem + rest_em·em)·(1 - EASE(max(e,0)/(rise_secs + dur·rise_ratio)))`, pushing the word down until it is sung. Not applied to line-synced words (karaoke.rs:2640-2641, 361).
3. **Rest scale** (`word_rest_scale < 1`): scale about the word centre by `lerp(rest, 1, EASE(max(e,0)/rise_secs))` (karaoke.rs:2643, 2656-2659).
4. **Bounce** (`word_bounce`, only while live and not line-synced):
   ```
   secs = b.secs + dur·b.dur_ratio
   p = min(e/secs, 1);  if e < 0 → (0, 1);  if p >= 1 → (settle, 1)
   shape = spring ? sin(1.5πp)·(1-p)·1.4 : sin(πp)
   lift = settle·p + b.lift·shape;  scale = lerp(1, max(b.scale,0.1), max(shape,0))
   side = side_em·sin(clamp(e/secs)·π)
   ```
   The word is scaled about its centre by `scale` and translated by `(side·em, -lift·em)` (karaoke.rs:2606-2617, 2644, 2660-2664).
5. **Letter wave** (`w.letters && live && !exit && t ≥ line.start`). Plan per letter (`letter_waves(n, d, float = wave.secs 0.9)`, karaoke.rs:2549-2568):
   ```
   sd = 1.6d; lead = 0.1d; rise = float·0.4
   begin_i  = clamp(sd·(i/n + 0.1)/1.6, 0, sd)          // when the end stop reaches letter i
   finish_i = clamp(sd·((i+1)/n + 0.2)/1.6, 0, sd)      // when the start stop passes letter i+1
   dur_i = max(finish_i - begin_i, 0.001); touched = begin_i - lead; lit = touched + dur_i
   (delay, length) = (dur_i > rise) ? (touched, dur_i/0.4) : (lit - rise, float)
   if d == 0: (0, float)
   ```
   Float at time e (`letter_float`, karaoke.rs:2571-2585):
   ```
   p = (e - delay)/length;  p < 0 → (lift 0, scale wave.rest_scale)
   p = min(p,1); peak = long ? wave.emphasis (1.11) : 1.0      // long = dur > wave.long_secs (1.5 s)
   p < 0.4: k = EASE_IN_OUT(p/0.4);       lift = crest(0.05)·k;           scale = lerp(rest_scale, peak, k)
   else:    k = EASE_OUT((p-0.4)/0.6);    lift = lerp(crest, settle(0.02), k); scale = lerp(peak, 1, k)
   ```
   Each letter is scaled about its own centre (x = glyph advance centre) and moved up by `lift·em`. When the line exits, waves stop being computed and letters snap back to baseline with no lift (karaoke.rs:2636).
6. **Wobble** (group pop, `wobble && group.wobbles && live && !exit`), using the group's first word timing (`wobble`, karaoke.rs:2588-2603, 2761-2770):
   ```
   e = t - first.start; outside [0, wobble_secs 1.0) → identity
   p = EASE(e/secs)
   p < 0.125: k = p/0.125;          tx = 0.05k;              sx = lerp(1, 1.025, k)
   p < 0.75:  k = EASE_IN_OUT((p-0.125)/0.625); tx = lerp(0.05, 0, k); sx = lerp(1.025, 1, k)
   else identity
   x' = cx + (x - cx)·sx + tx·em_first      (cx = group horizontal centre; y untouched)
   ```

Skia: per frame, compute a `RSXform` per glyph (scale + translate) and draw with `drawGlyphs`/`TextBlob.MakeFromRSXform`. Horizontal-only scales (wobble) need a matrix per group; it is easiest to wrap each group in a `Group` with `transform=[{translateX},{scaleX}]` about cx.

---

### 6.11 Glow (karaoke.rs:2866-2880, 3090-3129, 3273-3345)

- A per-word glow job is created when `look.glow > 0.05 && glow_alpha ≥ 0.5/255`.
- Radius = `max(round4(look.glow · lineScale), 0.25)`. Colour = `glow colour` (per-agent `agent_glow[n-1]` if set, karaoke.rs:2032-2034) with alpha `glow_alpha · look.opacity · opacity`.
- **Rasterization**: alpha = glyph coverage × **the same gradient mask** (so only the lit part glows) → Gaussian blur with **σ = radius/2** → tinted → drawn under the lit text. This is CSS `drop-shadow(0 0 0.8rem glow)`.
- **Decay**: `glow_radius` shrinks the *radius* from 0.8 rem to 0 along `glow_ease` (EASE) over `max(dur·1.2, 1.2 s)`. The alpha stays constant at 0.5 × opacity.
- Skia: `<Group layer={<Paint><Blur blur={σ}/></Paint>}>` containing the lit glyphs with their gradient mask, coloured with the glow colour (`ColorFilter.MakeBlend(glow, SrcIn)`). Draw that, then the lit text. Quantize σ to 0.25 pt steps for caching.
- **Gaussian implementation** (for parity): exact kernel for σ < 2, else 3 box passes per axis using the W3C "boxes for gauss" sizes (karaoke.rs:3368-3399). Skia's blur is equivalent.

---

### 6.12 Translations and romanization at paint time (karaoke.rs:2037-2069)

- **Entrance**: each decoration has a `born` time, keyed by a hash of its text. `enter = clamp((now - born)/0.35)` and `e = DECO_EASE(enter)`. The decoration is drawn offset by `-0.4·fontSize·(1-e)` (it drops in from 0.4 em above) at alpha `e`. If the line was blurred when the decoration first appeared, `born = now - 10`, so there is no entrance (karaoke.rs:1988-1990).
- **Alpha**: `a = e · opacity · (on ? 1 : min(dim/0.05, 1))`.
- **Pill**: white fill `0.05·a`, 1 px inside stroke white `0.1·a`, corner radius `deco_rem·scale`.
- **Timed romanization** goes through the full karaoke `paint_words` (same sweep, waves and glow) at alpha `a`.
- **Text** is drawn white at `0.6·a`.
- Both follow the line transform (scale and slides).

---

### 6.13 Instrumental breaks

#### Common to all styles

- `em = instrumental_rem ? instrumental_rem·rem : size`.
- The centre row is at y = `padding + line_h/2`.
- `e = t - start`, `p = clamp(e/dur)`.
- `lit = selected && e ≥ 0 ? EASE(e/0.15) : 0`; on exit, `lit = 1 - EASE((now - exit)/0.5)` (karaoke.rs:2893-2896, 3629-3632).
- Optional extras:
  - `instrumental_chip`: a glass disc of radius 0.95·em·scale (frost when `glass_chip`).
  - `instrumental_breathe [lo, hi, secs]`: scale about the icon by `lerp(lo, hi, 0.5 - 0.5·cos(2π·now/secs))` while on (karaoke.rs:1942-1971).
- The icon horizontal position follows the block alignment (karaoke.rs:1943-1951).

#### Note (default, `paint_instrumental`, karaoke.rs:3610-3689)

- **Shape**: Material Symbols `music_note`, 24-unit viewBox (karaoke.rs:3468-3471):
  `M10 21q-1.65 0-2.825-1.175T6 17t1.175-2.825T10 13q.575 0 1.063.138t.937.412V4q0-.425.288-.712T13 3h4q.425 0 .713.288T18 4v2q0 .425-.288.713T17 7h-3v10q0 1.65-1.175 2.825T10 21`
- **Box**: 1 em tall and 4/3 em wide; `box_x` = Left `-em/3`, Right `content_w - em`, Center `(content_w - 4em/3)/2`, where `content_w = line_w - 0.5·size`. The viewBox origin is `(box_x + em/6, padding + (line_h - em)/2)` with `unit = em/24`.
- **Base layer**: the note in white at alpha `dim·opacity` (karaoke.rs:3645).
- **Fill layer** (when `fill_a = lit > 0`):
  ```
  pq      = round(p·128)/128
  travel  = lerp(0.78, -0.04, pq)·24              // clip moves up from 78 % to -4 % of the box, LINEAR in time
  flatten = lerp(1.2, 0, EASE_IN(pq))              // wave amplitude shrinks
  phase   = (max(e,0) mod 1.25)/1.25
  m       = round8(EASE_IN_OUT(phase < .5 ? 2phase : 2(1-phase)))  // 0 = high wave, 1 = low wave
  fill region (viewBox coords q): q.y >= min(wave_y(q.x, m, flatten), 3.9) + travel
  wave_y: quad Béziers M -4 3 Q 1 2 5 3 Q 10 4 14 3 Q 18 2 22 3 Q 26 4 30 3 (high);
          low = control y mirrored about 3 (cy = lerp(c, 6-c, m)); y = 4 - (4 - y)·flatten
  ```
  The fill is the note intersected with that region, in `active` colour at alpha `fill_a`. Under it goes a glow: the fill blurred with σ = 5 viewBox units at 0.6 alpha, same colour (karaoke.rs:3633-3687, 3586-3607).
- Skia: `Path.MakeFromSVGString(note)` scaled by `unit`. Build the wave clip path from the 4 quads (with control y = `lerp(c, 6-c, m)`, then flatten toward y = 4), close it down to y = 24+, and translate by `travel`. Draw `clipPath(note ∩ wave)` filled with the active colour, plus the same path with `BlurMask(5·unit)` at 0.6.

#### Dots (karaoke.rs:2898-2926)

- `r = 0.14·em`, `spacing = 2.5`; with `dot_em [size, gap]`, `r = em·size/2` and `spacing = (size+gap)/(size/2)`.
- `total = r·(2 + 2·spacing)`; x0 = Left `r`, Right `content_w - total`, Center `(content_w - total)/2`.
- Dot i (0..2) has centre `(x0 + r(1 + spacing·i), cy)`, radius `r·scale`, colour `active` at alpha `dim + (1-dim)·clamp(3p - i, 0, 1)·lit`. The dots fill one after another across the break.

#### Ring (karaoke.rs:2928-2948)

- Centre `x0 + 0.4em`, radius `0.36em·scale`, stroke `0.08em`.
- The full ring is drawn at alpha `dim`.
- An arc from −90° clockwise through `p·360°` is drawn at alpha `lit`.
- `ring_wave`: radius × `(1 + 0.07·sin(8a + 3·now))`.

#### Glyph and Hidden (karaoke.rs:2908-2920)

- **Glyph**: the icon font's MUSIC glyph at 0.8 em, centred at `x0 + 0.3em`, alpha `dim + (1-dim)·lit`. With `instrumental_glow`, a box shadow of blur 0.8 em goes behind it.
- **Hidden**: nothing is drawn.

---

### 6.14 Credits paint (karaoke.rs:1694-1741)

- **Focus**: `credits_focused = scroll_time ≥ lastSungLine.end` (karaoke.rs:1496). Focusing triggers a re-scroll.
- **Alpha**: `credits_alpha[focused]` (0.2 → 0.85). It is animated linearly over `0.35·0.65` s (`anim_song`, theme.rs:908-910). If a theme gives `< 0` the songwriters are hidden, while Unison uses [0.2, 0.85].
- **Colour**: white, or `ink` in compact views. The Unison parts use `a·0.6`, are full `a` and underlined (1 px) when hovered, and are clickable links.

---

### 6.15 Scrolling (karaoke.rs:1459-1645)

#### Active set and trigger

```
scroll_time = t_view + scroll_offset (0.5)
active = [i : scroll_time >= start_i - early_scroll(0.54) && (scroll_time < start_{i+1} || scroll_time < start_i + dur_i)]
new_lyric = jumped || (wasUser && !user) || (menu just closed) || credits focus changed || page changed
           || ∃ i in active not in last_scroll with scroll_time >= start_i
```
In media time, a scroll starts at `start - 0.5 - 0.15` s (word-synced) or `start - 0.5 - 0.115` s (line-synced).

#### Target (`computeActiveLinesScrollTop`, karaoke.rs:1547-1597)

This runs only when `!user && !menuOpen && (new_lyric || first time)`.

```
if active empty: active = [0]
offset = view_h·target_ratio
sung   = active filtered to lines with scroll_time < end - 0.5, plus always the last active
anchor = last of sung with start <= scroll_time < end, else last with start <= scroll_time, else sung[0]
pos(i) = pad_top + top_i
centre = mean over sung of (pos(i) + h_i/2)
top = centre - offset
top = max(top, pos(last)+h(last) - view_h)
top = min(top, pos(last), pos(first))
top = max(top, pos(anchor)+h(anchor) - view_h)
top = min(top, pos(anchor))
if anchor taller than view: top = max(top, pos(anchor) + sungRowY + 2·line_h - view_h)   // page down with the singing
if credits_focused: top = min(pos(credits) + h_c/2 - offset, pos(lastSung))
final = follow(pill) ? pos(i)+rowY+line_h/2 - offset
      : soft && credits_focused ? pos(credits)+h_c/2 - offset
      : soft || own.anchor ? centre - offset          (no clamping: first and last lines can still centre)
      : clamp(top, 0, max_scroll)
if first time: scroll_top = final
elif |final - scroll_top| > 2: push ScrollAnim{start: now, delta: final - scroll_top, active: last(active)}; scroll_top = final
```

`sungRowY` (karaoke.rs:1504-1515) is the y of the latest started word's row, or for a line-synced line `h·clamp((t-start)/dur)`.

#### Animation (karaoke.rs:1669-1687, 2203-2222)

`scroll_top` **jumps**. Each block is drawn offset by `dy = Σ_anims delta·(1 - ease(p))`, plus the relayout shifts, so every line eases from its old screen position to its new one with its **own duration**:

```
rel = i - anim.active;  up = delta < 0;  above = (rel<0 && !up) || (rel>0 && up)    // lines on the side the scroll comes from
quick_scroll ("Quick line changes") or default theme:
   above: (750 + min(|rel|, 6)·20) ms
   below: (750 + ln(|rel|+2)·80 + (|rel|+1)·20) ms
theme without scroll_curve: the above + (scroll_secs - 0.75) s
theme scroll_curve [a, aLog, b, bLog, bStep] (ms): above: a + ln(|rel|+1)·aLog ; below: b + ln(|rel|+1)·bLog + |rel|·bStep
p = clamp((now - anim.start)/dur);  ease = quick_scroll ? cubic-bezier(0.86,0,0.2,1) : style.scroll_ease (default the same)
```

Example: when scrolling down, the active line (rel 0) takes 750 + ln2·80 + 20 = **825.5 ms**; the line 3 below takes 750 + ln5·80 + 80 = **958.8 ms**; lines above take 770-870 ms. This is the "staggered" Apple/BL scroll. Anims are dropped after 2 s. Skia/Reanimated: keep a list of `{start, delta, activeIndex}` on the UI thread and compute each line's `translateY` in a `useDerivedValue`/frame callback.

#### Mini card and pill

- **Soft mode (mini card)**: the active line stays centred; a view height change shifts `scroll_top` by half the change (karaoke.rs:1461-1473). When only one line is passed, it is centred exactly (karaoke.rs:1537-1546).
- **Follow (pill)**: the row being sung stays at the anchor (karaoke.rs:1523-1528, 1577-1579).

---

### 6.16 User scroll override, touch and click

#### Wheel and drag (karaoke.rs:1600-1637)

- Wheel delta or touch drag delta: `scroll_top = clamp(scroll_top - delta, 0, max_scroll)`, `user_until = now + 25 s`, and all ScrollAnims are cleared.
- **Flick**: on drag release `coast = clamp(velocityY, -6000, 6000)` pt/s. Each frame `delta += coast·dt` (dt ≤ 0.1) and `coast *= max(1 - 3dt, 0)`, which takes about 1 s to stop. Coasting stops when `|coast| < 20` or a bound is hit.
- The autoscroll probe nudge is ignored (`autoscroll::probing`, karaoke.rs:1632).

#### While `user` (now < user_until)

- No autoscroll.
- Lines take `scroll_opacity` (default 1) with blur 0, so every line is shown sharp.
- `reveal_dim_alpha` applies if the theme sets it, `scroll_scale` applies if set, and `scroll_transition` timings are used.
- `Out.user_scrolling = true`.

#### Snap back

- It happens when `user_until` passes (25 s) or the **Resume** button calls `view.resume()`, which sets `user_until = 0` (karaoke.rs:1355-1357).
- On the next frame `wasUser && !user` sets `new_lyric`, so the view animates back to the current line with the staggered ScrollAnim (karaoke.rs:1478-1479).

#### Resume button (nowplaying.rs:2266-2318)

- Visibility `shown = anim_bool(user_scrolling, 0.2 s)` with ease-out.
- Pill text "Resume autoscroll": lyric font, Semibold, `resume_text_px ?? 17.5` pt. Size = text + (20, 10) + 2.
- Centred horizontally; y slides from `top + 8 - 52.5` to `top + 8 + 8.75` along ease-out.
- Fill white `resume_look[1]·shown` (0.10), 1 px inside stroke white `0.2·shown`, radius 10.
- Optional frosted backdrop (`glass.resume`) and shadow.
- On hover a text glow (blur 15) in the glow colour.
- A click calls `resume()`.

#### Click a line to seek (karaoke.rs:2074-2088)

- Tapping a visible block seeks to `line.start/1000` (if sync ≠ None). It shows a pointing-hand cursor.
- Touch: a tap still seeks while drags scroll (test at karaoke.rs:3912-3964).
- **Right-click / long-press**: a copy menu with "Copy line" (`line_words`) and "Copy lyrics" (`copy_text`). While the menu is open the view holds; when it closes the view re-scrolls (karaoke.rs:1322-1339, 1480-1482, 2081-2084).

#### Hover (pointer-only)

`hover_reveal`, `hover_opacity`, `hover_scale`, `hover_box`, `hover_glow`, `hover_dim_alpha`, `hover_unsung_alpha`, `marker_hover`, `panel_reveal`. On Android there is no hover; implement them as no-ops, or map them to press-and-hold.

---

### 6.17 Theme and preference knobs read by the renderer (summary)

All of these are `LyricStyle` fields (preset.rs:335-577). Each is read once into `Cfg` (karaoke.rs:298-487) and cached by `CfgKey` (karaoke.rs:1381-1407).

- **Size and spacing**: `rem`, `font_rem`, `font_vw`, `font_vw_steps`, `font_vw_full`, `fullscreen_scale`, `line_height`, `letter_spacing_em`, `line_padding_rem`/`_vh`, `fullscreen_padding_rem`, `padding_inline`/`_vw`, `fullscreen_inline`, `padding_top`, `word_gap_em`, `background_em`, `background_gap_em`, `balance`.
- **Placement**: `anchor`, `agent_align`; the `centered` flag comes from the view (narrow layout).
- **Colour**: `sung_color`, `active_alpha`, `dim_alpha`, `agent_colors`, `dim_from_agent`, `past_color`, `past_dim_alpha`, `rest_saturate(_far)`, `background_alpha`, `background_sung_alpha`, `background_lit_alpha`, `glow_color`, `glow_alpha`, `long_glow_alpha`, `agent_glow`, `stroke_em`/`stroke_color`, `sweep_band(_width)`.
- **Timing**: `fill`, `sweep_lead`, `sweep_ratio`, `sweep_soft`, `sweep_end`, `glow_ratio`, `glow_min_secs`, `glow_rem`, `glow_ease`, `glow_fade_secs`, `line_fade_secs`, `line_stagger`, `sung_fade`, `exit_fade`.
- **Motion**: `letter_wave{…}`, `wobble(_secs)`, `word_bounce{…}`, `word_rise_px/secs/ratio`, `word_rest_em`, `word_rest_scale`, `word_shadow(_blur,_unsung)`, `rest_scale`, `active_scale`, `scale_secs`, `scale_ease`, `scale_exit_ease`, `line_enter`, `line_exit(_by_side)`.
- **Line focus**: `past`, `upcoming`, `past_line_synced`, `upcoming_line_synced`, `opacity_transition`, `blur_transition`, `past_*_transition`, `active_*_transition`, `line_ease`, `pre_sharp_secs`, `active_opacity_line_synced`, `active_blur_from`, `edge_fade`.
- **Scroll**: `scroll_secs`, `scroll_ease`, `scroll_offset`, `early_scroll`, `scroll_curve`, `scroll_opacity`, `scroll_scale`, `scroll_transition`, `scroll_opacity_transition`.
- **Decor**: `aura(_colors)`, `marker_px`, `marker_colors(_alt)`, `marker_hover`, `active_glow(_colors)`, `hover_*`, `column_overlays`.
- **Breaks**: `instrumental`, `instrumental_rem`, `instrumental_breathe`, `instrumental_chip`, `instrumental_glow`, `dot_em`, `ring_wave`, `hide_instrumental_only` (a song with only breaks shows "no lyrics", nowplaying.rs:2157-2158).
- **Credits**: `credits_alpha`, `credits_center`, `credits_weight`, `credits_margin_rem`.
- **Resume button**: `resume_look`, `resume_height`, `resume_text_px`, `resume_black`, `resume_shadow`, `resume_fullscreen`.

**User prefs** (`Own`, karaoke.rs:1273-1300; built at nowplaying.rs:2242):
- `text_scale` (0.6-1.8), `weight` override, `deco_scale` (0.6-2.0).
- "Quick line changes" (`quick_scroll`) forces the extension's scroll ease and durations.
- "Lyrics at the screen's refresh rate" (`lyrics_full_rate`).
- The lyrics "look" can come from a different theme than the app theme (`Prefs::style`, lyric_prefs.rs:107-109).

**Compact views:**
- **Mini card**: `soft: true`, the softened ladder, black `ink` in light mode, centred (mini.rs:1848-1875).
- **Pill**: the **lucid** theme's lyric style, `size 13`, `anchor 0.5`, `padding 0`, `follow`, `active_row` (mini.rs:1750-1780).

---

### 6.18 Unsynced (`Sync::None`) lyrics (nowplaying.rs:2318-2353)

- A plain vertical `ScrollArea`.
- Header: "Lyrics aren't synced" (`player-lyrics-unsynced`) in Regular 13 pt, faint colour, followed by 14 pt of space.
- Each line: lyric font, `weight ?? theme weight`, size `clamp(font_rem[0]·rem·0.66, 18, panel_w/14)` (preset.rs:728-731). Text is white at 0.85 alpha with `size·0.25` space after it. RTL lines are right-aligned.
- There is no clock, highlight or seeking. Long-press copies.
- Then the Unison credit (Regular 11.5 pt, links) and 80 pt of bottom space.

---

### 6.19 Repaint scheduling and performance

- The view returns `Out.animating`, which is the OR of: exits running, ScrollAnims or shifts alive, coast, any opacity/blur `Trans` moving, line scale or enter in progress, decoration entrances, instrumental animating, breathe, and `lit.animating` (a word within `[start - 0.5, start + 1.6d + max(1.2, 1.2d) + 1]`) (karaoke.rs:1456, 1628, 1641-1645, 1803, 1847-1849, 2042, 2070, 2405-2411).
- While animating, frames come every **16 ms** (60 fps), or at the display rate when "Lyrics at full rate" is on (nowplaying.rs:2258-2265).
- The now-playing view otherwise runs at **33 ms** (30 fps) while playing (mod.rs:2124-2146).
- **Paused**: the view settles and requests no more frames (test karaoke.rs:3870-3908).

**Caches:**
- `Cfg` is rebuilt only when `CfgKey` changes: style pointer, accent, panel/window size, prefs, fonts generation (karaoke.rs:1381-1407).
- The **layout** is rebuilt only when `layout_key` changes: song key, panel width, size, padding, fonts, view height (not in soft mode), anchor (karaoke.rs:1410-1417).
- Glyph galleys are laid out once at the font's own size and scaled through the line transform. Never re-shape text for animation, because each new size would add glyphs to the font atlas (karaoke.rs:2628-2633, 2914-2917).
- **Blurred line images** are cached per line at a quantized radius (0.25 px) and scale (1/20 for blur ≥ 8, 1/100 for blur ≥ 1, else 1/1000) (`line_step`, karaoke.rs:3004-3007). They are evicted after 4 s unused.
- **Glow images** are cached per word by a hash of glyph boxes relative to the word, the gradient quantized to 1/64, the radius and the ppp (`glow_source`, karaoke.rs:3349-3363). They are evicted after 1 s unused.
- Textures are rewritten in place in 64-px buckets, with 8 spares (karaoke.rs:2973-3088).
- The instrumental note's fill is quantized to 1/128 progress and 1/8 wave phase (karaoke.rs:3634, 3640, 3652).
- Blocks outside the view ±40 pt are skipped (karaoke.rs:1688-1690).
- Hidden views free their textures (`release_hidden`, karaoke.rs:1348-1353).

**Skia recommendations:**
- Shape every word once into an `SkTextBlob`/glyph array with per-glyph advances when the layout key changes.
- Run all per-frame math (t, sweep stops, letter RSXforms, scroll dy) in a Reanimated `useFrameCallback`/`useDerivedValue` on the UI thread.
- Draw with `drawGlyphs`/`TextBlob.MakeFromRSXform`.
- Use `saveLayer`+`ImageFilter.Blur` for glow and line blur, bounded to the word/line rect, with σ quantized to 0.25.
- Cull to the visible window.
- Record static, blurred non-active lines into an `SkPicture` per (line, σ step, scale step).

---

### 6.20 Animated background: Kawarp shader (shader.rs)

#### What it is

It is a port of **Kawarp** (Better Lyrics' "better-lyrics-shaders") (shader.rs:1-5). A 64×64 **pre-blurred, tinted** cover texture is:
1. zoomed,
2. optionally rotated,
3. **domain-warped** by 4 simplex-noise samples (2 octaves × 2 axes), with the warp weighted to the centre,
4. vignetted,
5. adjusted for saturation, contrast and dim,
6. dithered.

Two textures crossfade between songs. It is one fragment pass over a full-screen triangle (shader.rs:104-113). There is no blob/mesh gradient; all the softness comes from the 64×64 blurred art plus bilinear upsampling.

#### Fragment source (GLSL, verbatim logic, shader.rs:14-101; the WGSL twin at 116-211 is identical)

```glsl
uniform sampler2D u_a;            // CURRENT art (64x64, LINEAR, CLAMP_TO_EDGE)
uniform sampler2D u_b;            // PREVIOUS art
uniform float u_blend, u_time, u_intensity, u_scale, u_saturation, u_dim, u_contrast, u_dither, u_rotate, u_alpha;
uniform vec2 u_resolution;        // draw rect size in physical pixels
in vec2 v_uv;                     // 0..1, (0,0) = TOP-left of the rect (texture row 0 = image top)

vec3 mod289(vec3 x){return x - floor(x*(1.0/289.0))*289.0;}
vec2 mod289(vec2 x){return x - floor(x*(1.0/289.0))*289.0;}
vec3 permute(vec3 x){return mod289(((x*34.0)+1.0)*x);}
float snoise(vec2 v){ /* Ashima/McEwan 2D simplex, see source lines 42-62 */ }
float hash(vec3 p){ p = fract(p*0.1031); p += dot(p, p.zyx + 31.32); return fract((p.x+p.y)*p.z); }

void main(){
  vec2 uv = (v_uv - 0.5)/u_scale + 0.5;                       // zoom so warped edges never show the clamp
  if (u_rotate != 0.0){ float s=sin(u_rotate), k=cos(u_rotate); uv = mat2(k,s,-s,k)*(uv-0.5)+0.5; }
  vec2 w = clamp(uv, 0.0, 1.0);
  if (u_intensity != 0.0){                                     // intensity 0 skips the noise (static mode)
    float t = u_time*0.05;
    float centerWeight = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    float n1 = snoise(uv*0.35 + vec2( t,      t*0.7));
    float n2 = snoise(uv*0.35 + vec2(-t*0.8,  t*0.5) + vec2(50.0, 50.0));
    float n3 = snoise(uv*0.9  + vec2( t*1.2, -t)     + vec2(100.0, 0.0));
    float n4 = snoise(uv*0.9  + vec2(-t,      t*1.1) + vec2(0.0, 100.0));
    vec2 warp = vec2(n1*0.65 + n3*0.35, n2*0.65 + n4*0.35)*centerWeight;
    w = clamp(uv + warp*u_intensity, 0.0, 1.0);
  }
  vec3 color = mix(texture(u_b, w).rgb, texture(u_a, w).rgb, u_blend);
  vec2 c = v_uv - 0.5;  color *= 1.0 - dot(c, c)*0.3;          // vignette (unzoomed coords): corners ×0.85
  float gray = dot(color, vec3(0.299, 0.587, 0.114));
  color = mix(vec3(gray), color, u_saturation);
  color = (color - 0.5)*u_contrast + 0.5;
  color *= u_dim;
  color += (hash(vec3(floor(v_uv*u_resolution), floor(u_time*30.0))) - 0.5)*u_dither;  // ±dither/2, changes 30×/s of bg clock
  frag = vec4(color*u_alpha, u_alpha);                         // premultiplied
}
```
`mat2(k,s,-s,k)` is column-major: `(x,y) → (k·x - s·y, s·x + k·y)`. The snoise body is the standard Ashima 2D simplex noise with constants `C = (0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439)` and the final `130.0*dot(m,g)` (shader.rs:42-62).

#### Uniforms (`Params`, shader.rs:213-230)

| Uniform | Meaning |
|---|---|
| `time` | Background clock, s (see below) |
| `blend` | Crossfade 0→1 from the previous to the current art |
| `intensity` | Warp strength; 0 means static |
| `saturation` | Saturation multiplier |
| `dim` | Brightness multiplier |
| `scale` | Zoom (>1 zooms in); the audio pulse rides on it |
| `contrast` | Contrast |
| `dither` | Noise amplitude in fractions of full brightness |
| `rotate` | Rotation, radians |
| `alpha` | Under 1, what was painted before shows through |
| `resolution` | Rect size in physical pixels (shader.rs:484-485, 533) |

The WGSL buffer order is `blend, time, intensity, scale, saturation, dim, res.x, res.y, contrast, dither, rotate, alpha` (shader.rs:534).

#### Who sets them

**Pages background** (shell.rs:213-270):

```
dim      = clamp(page_dim(0.5)·bg_brightness, 0.02, 1)  [× readable_dim(art_brightness·dim·0.665) if "Dim bright covers"]  (light theme: 1)
blend    = ease_in_out_cubic((now - art_changed - crossfade_delay)/max(crossfade_secs, 0.05))
level    = reactive_bg && playing ? max(audio.level - beat_threshold, 0)·reactive : 0
Params { time: bg_time, blend,
         intensity: CoverStatic ? 0 : intensity·0.9,
         saturation: page_saturation ?? saturation·0.9,
         dim,
         scale: (page_scale ?? max(scale - 0.08, 1)) + (CoverStatic ? 0 : min(level, 0.5)·0.08),
         contrast: page_contrast (1), dither, rotate: 0, alpha: 1 }
```
After it, dark themes draw a vertical shade from black 0.12 at the top to black 0.55 at the bottom, then the optional `page_wash` (shell.rs:262-276). The base fill is `base_color` (the theme's solid) under everything (shell.rs:235). Modes other than Kawarp, CoverStatic and CoverFullbleed: `AccentGradient` draws `vgradient(accent at 0.18·dim/0.5 → solid)`; `Solid` draws nothing.

**Now playing background** (nowplaying.rs:126-243):

```
over      = max((art_brightness - auto_dim_from)/max(1 - auto_dim_from, 0.01), 0)
auto_dim  = (1 - auto_dim·over)·bg_brightness
readable  = dim_bright && !fullscreen_fullbleed ? readable_dim(art_brightness·shown_level) : 1
level     = reactive_bg && playing && !CoverStatic ? max(level - beat_threshold, 0)·reactive : 0
(dim, alpha) = layer ? (min(auto_dim,1)·readable, np_dim) : (min(np_dim·auto_dim, 1)·readable, 1)
Params { time: bg_time, blend, intensity: CoverStatic ? 0 : intensity,
         saturation: (video ? video.saturation : None) ?? saturation,
         dim, scale: scale + min(level, 0.5)·0.12, contrast: np_contrast,
         dither: (video ? video.dither : None) ?? dither, rotate: 0, alpha }
```
- **Onii-Sound**: intensity 1.0, saturation 1.5, scale 1.2 (+ up to 0.06 pulse), dim 0.85, dither 0.006.
- **Scrim** after it: `k = scrim/0.3`. Onii-Sound (scrim 0.3) gets a vertical black gradient from `min(0.18k, 0.95)` = 0.18 at the top to `min(0.42k, 0.95)` = 0.42 at the bottom. `scrim_gradient [from, to]` (with `scrim_across` horizontal) replaces it (nowplaying.rs:221-230).
- Then `overlays` (soft ellipses) and, when enabled, the visualizer: bars at accent 0.35 alpha, max 22 % height, 30 fps (nowplaying.rs:231-261).
- **Optional `layer`** (CoverLayer) is drawn first: an unwarped cover pass with `time 0, intensity 0`, `scale = scale·(rotate ? 1.45 : 1) + pulse`, where `pulse = sin(2π·layer_time/pulse_secs)·pulse` and `rotate = 2π·frac(layer_time/rotate_secs)`. Its `dim = min(opacity·brightness·auto_dim, 1)·readable` (nowplaying.rs:145-158).

**Other draws**: sidebar band and player-bar cover use `time 0, blend 1, intensity 0` (mod.rs:2368; shell.rs:1932).

#### Background clock (shell.rs:170-183)

```
dt = min(now - last_frame, 0.1)
if anim_bg (setting, default on) && mode ∈ {Kawarp, CoverFullbleed} && speed > 0 && playing:
    boost  = reactive_bg ? 1 + min(level, 1)·audio_speed : 1        // audio_speed default 0
    bg_time += dt · speed · bg_speed(setting 0.25–3, default 1) · boost
layer_time += elapsed · bg_speed   (always, paused too)
```
The warp **freezes while paused**, and the dither, keyed by `floor(time·30)`, freezes with it.

**Audio level** (audio.rs:514-526): RMS of every 2048 output samples, smoothed with attack factor 0.6 and release factor 0.08, clamped to ≤1. The default theme has `reactive 1.0` and `beat_threshold 0`, so the zoom pulse on now playing is `min(level, 0.5)·0.12`.

#### Art pipeline (art.rs)

1. **Crop and resize.** Take the square centre crop (`square_crop_px`), then resize to 64×64 with a Triangle filter (art.rs:89-98).
2. **`analyse`** finds the accent and the colourfulness (art.rs:243-322):
   - Per pixel, `chroma += max - min`.
   - Pixels with `max > 0.45` get `sat = (max-min)/max` and `score = sat²·(1 - |max - 0.75|)·smoothstep(0.45, 0.6, max)`. When `score > 0.05` the pixel goes into hue bin `hue_bin` (12 × 30°) with score-weighted RGB.
   - `raw = clamp(meanChroma + bucketShare·0.35)` and `colour = smoothstep(0.05, 0.26, raw)`.
   - Hue groups are a bin plus its 2 neighbours. A group counts only if the centre bin holds ≥ 1/4 of the group weight and the group holds ≥ 1.5 % of the pixels. The strongest by weight wins.
   - **Accent** with a vivid group: `lift(weightedMean·255, 3.5)`. Fully greyscale: grey 140 if mean luma > 0.6, else 210. Otherwise: `lift(mean, 3.0)` faded toward that grey by `keep = min(2·colour, 1)`.
   - `lift(c, cap)` scales brightness by `clamp(220/max, 1, cap)` (art.rs:340-345).
3. **Backdrop** (art.rs:124-152):
   - `brightness` = mean luma (0-1).
   - Tint: the accent is scaled so its luma ≤ 110. Each pixel gets `p += (tint - p)·(1 - smoothstep(0, 0.5, luma))·0.45·colour`, so dark regions are washed toward the accent in proportion to how colourful the cover is.
   - Then **3 passes** of a separable box blur with radius 6, edge-clamped.
4. **Extra softening**: `soften(art, blur_passes - 6)` runs more box passes with radius 3, at most 6 (art.rs:156-166; called at responses.rs:472, nowplaying.rs:2038, 2102). Onii-Sound uses the default `blur_passes 6`, so there are no extra passes.
5. **UI accent** = `readable(accent)`: washed toward white until luma ≥ 90 (art.rs:349-355). The backdrop tint uses the raw accent.
6. **No cover**: the `idle()` gradient. Per texel (fx, fy ∈ [0,1)): `r = 40 + 70(1-fy)fx`, `g = 18 + 10fy`, `b = 46 + 60fy(1-fx)`. The accent is the theme red and the brightness 0 (art.rs:359-371).
7. **Video frames** (`video_backdrop` themes): nearest-sampled to 64×64, 2 box passes radius 4, no tint, at most 4 per second, uploaded with **no crossfade** (`set_live`) (art.rs:169-187; nowplaying.rs:2096-2107).
8. **`readable_dim(shown)`**: returns 1 if shown ≤ 0.2, else `(0.2 + 0.1·(1 - e^{-(shown-0.2)/0.1}))/shown` (art.rs:384-391).

#### Song transitions

- `set_art(art)` queues the texture. At the next paint the **current slot index flips** and the new art is uploaded into it, so the other slot holds the previous art (shader.rs:436-438, 456-460).
- The app sets `art_changed = now` (mod.rs:1884-1892).
- `blend = ease_in_out_cubic(clamp((now - art_changed - crossfade_delay)/crossfade_secs))`, with defaults delay 0 and **1.4 s**. `ease_in_out` = `4t³` for t < 0.5, else `1 - (-2t+2)³/2` (theme.rs:820-823).
- While `blend < 1` a repaint is requested every 33 ms, **even when paused** (shell.rs:241-245).
- **Edge case**: new art arriving mid-fade restarts the blend at 0 against the last *target*. The partially blended image snaps to the previous target before fading in again (faithful behaviour).
- `set_live` uploads into the current slot (no fade).

#### Frame rate, fallbacks

- No dedicated loop. It draws at the app's frame rate: 30 fps while playing on now playing (mod.rs:2137-2146), and 33 ms repaints while crossfading or pulsing.
- It is disabled with env `YTM_NO_SHADER`. If shader creation fails, there is no `bg` (main.rs:311-317) and the code falls back to the AccentGradient path (shell.rs:262-263) or the flat colour (`lerp(bg, accent, 0.25)`, nowplaying.rs:186-187).
- The user can choose a flat colour (`flat_bg`).
- Light themes use the art at full dim with a white wash `1 - (1 - 212/255)/bg_brightness` (shell.rs:264-270).

#### SkSL port sketch (react-native-skia `Skia.RuntimeEffect.Make`)

```glsl
uniform shader u_a;      // ImageShader(art64, TileMode.Clamp, Clamp, FilterMode.Linear, MipmapMode.None), identity matrix (1 unit = 1 texel)
uniform shader u_b;      // previous art, same setup
uniform float  u_blend, u_time, u_intensity, u_scale, u_saturation, u_dim, u_contrast, u_dither, u_rotate, u_alpha;
uniform float2 u_resolution;   // rect size in the coords fragCoord uses (local px)
uniform float2 u_origin;       // rect top-left in local coords (0 if drawn at origin)
const float ART = 64.0;

float3 mod289(float3 x){ return x - floor(x*(1.0/289.0))*289.0; }
float2 mod289(float2 x){ return x - floor(x*(1.0/289.0))*289.0; }
float3 permute(float3 x){ return mod289(((x*34.0)+1.0)*x); }
float snoise(float2 v){
  const float4 C = float4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  float2 i  = floor(v + dot(v, C.yy));
  float2 x0 = v - i + dot(i, C.xx);
  float2 i1 = (x0.x > x0.y) ? float2(1.0, 0.0) : float2(0.0, 1.0);
  float4 x12 = x0.xyxy + C.xxzz;
  x12.xy -= i1;
  i = mod289(i);
  float3 p = permute(permute(i.y + float3(0.0, i1.y, 1.0)) + i.x + float3(0.0, i1.x, 1.0));
  float3 m = max(0.5 - float3(dot(x0,x0), dot(x12.xy,x12.xy), dot(x12.zw,x12.zw)), 0.0);
  m = m*m; m = m*m;
  float3 x = 2.0*fract(p*C.www) - 1.0;
  float3 h = abs(x) - 0.5;
  float3 ox = floor(x + 0.5);
  float3 a0 = x - ox;
  m *= 1.79284291400159 - 0.85373472095314*(a0*a0 + h*h);
  float3 g;
  g.x  = a0.x*x0.x + h.x*x0.y;
  g.yz = a0.yz*x12.xz + h.yz*x12.yw;
  return 130.0*dot(m, g);
}
float hash(float3 p){ p = fract(p*0.1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y)*p.z); }

half4 main(float2 fc){
  float2 v_uv = (fc - u_origin)/u_resolution;            // top-left origin, like the GL version
  float2 uv = (v_uv - 0.5)/u_scale + 0.5;
  if (u_rotate != 0.0){ float s = sin(u_rotate), k = cos(u_rotate); uv = float2x2(k, s, -s, k)*(uv - 0.5) + 0.5; }
  float2 w = clamp(uv, 0.0, 1.0);
  if (u_intensity != 0.0){
    float t = u_time*0.05;
    float cw = 1.0 - smoothstep(0.0, 0.7, length(uv - 0.5));
    float n1 = snoise(uv*0.35 + float2( t,     t*0.7));
    float n2 = snoise(uv*0.35 + float2(-t*0.8, t*0.5) + float2(50.0, 50.0));
    float n3 = snoise(uv*0.9  + float2( t*1.2, -t)    + float2(100.0, 0.0));
    float n4 = snoise(uv*0.9  + float2(-t,     t*1.1) + float2(0.0, 100.0));
    float2 warp = float2(n1*0.65 + n3*0.35, n2*0.65 + n4*0.35)*cw;
    w = clamp(uv + warp*u_intensity, 0.0, 1.0);
  }
  float3 color = mix(u_b.eval(w*ART).rgb, u_a.eval(w*ART).rgb, u_blend);
  float2 c = v_uv - 0.5;
  color *= 1.0 - dot(c, c)*0.3;
  float gray = dot(color, float3(0.299, 0.587, 0.114));
  color = mix(float3(gray), color, u_saturation);
  color = (color - 0.5)*u_contrast + 0.5;
  color *= u_dim;
  color += (hash(float3(floor(fc - u_origin), floor(u_time*30.0))) - 0.5)*u_dither;  // per device pixel if fc is in px
  return half4(half3(color*u_alpha), half(u_alpha));
}
```

Porting notes:
1. GL `texture(u, w)` with w ∈ [0,1] and linear filtering equals `eval(w*64)` on a linear-filtered, clamp-tiled image shader with no matrix.
2. Pass `u_resolution` in **physical pixels** and draw in a pixel-space Canvas, or scale fragCoord by `PixelRatio`, so the dither stays per pixel as in the original.
3. Upload the 64×64 RGBA from the Rust core via FFI as `Skia.Image.MakeImage({width:64,height:64,colorType:RGBA_8888,alphaType:Opaque}, data, 256)`, and keep two image refs (`cur`, `prev`), swapping on new art.
4. Drive `u_time` from a shared value advanced in `useFrameCallback` by the clock rule above. Drive `u_blend` from wall time.
5. `bg_time` grows unbounded, and so does `time·0.05`. The original has the same float-precision drift after hours; keep it faithful (optionally wrap at a large period).
6. The cost is 4 simplex evaluations per pixel at full resolution. If a low-end device struggles, render to an offscreen surface at half resolution and upscale. The output is smooth apart from the ±0.003 dither.
7. Paint order for now playing: base solid → (layer pass) → Kawarp → scrim gradient → overlays → visualizer → UI.

#### Frosted glass (shader.rs:570-931), used by panels, the resume button and the instrumental chip

**Algorithm** (OpenGL only; wgpu panels keep a plain tint):
- Copy the region behind the panel to half resolution.
- **Dual Kawase**: `σ = max(blur·ppp, 1)`, `n = clamp(ceil(log2(σ/1.5)), 1, 5)` levels, `offset = clamp(σ/(1.5·2^(n-1)), 0.6, 2.0)` texels.
  - Down pass: `(4·c + 4 diagonals at ±offset)/8`.
  - Up pass: `(4 axial at 2·half-offset + 4 diagonals ×2)/12` with half offset.
- Show pass:
  - `c = mix(gray, c, saturate)`; `c = clamp((c - 0.5)·contrast + 0.5)`; `c = min(c·bright, 1)`.
  - Rounded-rect SDF alpha `clamp(0.5 - d)·opacity`.
  - Optional bottom fade `smoothstep` over `fade` px and side `feather`.
  - Premultiplied output (shader.rs:598-656, 816-930).

Skia equivalent: `<BackdropFilter filter={<Blur blur={σ}/>} clip={rrect}>` followed by a `ColorMatrix` for saturate/contrast/brightness. `Frost.look = [blur px, saturation, contrast]` (shader.rs:659-667).

---

### 6.21 autoscroll.rs (desktop only)

**Behaviour:**
- A middle-click over a scrollable area places a marker. The page then scrolls at `speed(dy) = sign(dy)·min(5·p + 0.04·p², 6000)` pt/s, where `p = max(|dy| - 14, 0)` (autoscroll.rs:80-83).
- With smooth scrolling on, the speed eases as `speed += (target - speed)·(1 - e^{-dt/0.08})`. It is injected as wheel events in steps of 7.5 pt or less (autoscroll.rs:237-254).
- It decides whether something scrolls by sending a 0.05 pt probe nudge down, then up, and checking whether `smooth_scroll_delta` was consumed (autoscroll.rs:307-340).
- Any click or Esc ends it. Releasing after a drag ends it. Leaving the window ends it unless the button is held.
- The marker is a 15 pt disc, panel 0.92 fill, outline at text 0.35; a 2 pt centre dot; 4.5 × 5 pt arrows up and down at 10 pt, the active one at alpha 1 and the other at 0.55 (autoscroll.rs:381-393).

**Interaction with lyrics**: the lyrics view ignores wheel input while `probing()` so the probe doesn't count as a user scroll (karaoke.rs:1632; autoscroll.rs:369-371).

**Android: not applicable.** There is no middle mouse button. Reproduce only the touch drag, flick and 25 s resume described above.

---

## 7. Visual system

### 7.0 Scope and conventions

- Source of truth: `src/theme.rs` (tokens, colours, motion, fonts, egui style), `src/preset.rs` (theme JSON schema + defaults), `src/ui/widgets.rs` (shared painted widgets), `src/ui/colorpick.rs`, `src/art.rs` (cover colour extraction), `src/images.rs` + `src/model.rs` (artwork fetch/crop/cache), `src/shader.rs` (frosted glass), `src/backdrop.rs` (Windows window material), `assets/themes/presets/*.json`, `assets/fonts/`.
- All sizes are egui **points** (logical px). They map 1:1 to React Native **dp** (see 7.6.2 for zoom).
- "Written secs" = durations as they appear in code; the real duration is derived by the motion formula in 7.5.1. Never port a written number as a raw ms value.
- Colour notation: `rgb(r,g,b)` / `#rrggbb`; `glass(a)` etc. are functions defined in 7.1.3. egui `Color32` is **premultiplied**; `with_alpha(c,a)` = `c.gamma_multiply(a)` (theme.rs:756-758), i.e. multiplies all four channels; in RN that is just "same colour, opacity x a".
- No code may branch on a theme id; every theme capability is a preset field (preset.rs:1-6, enforced by test preset.rs `nothing_branches_on_a_theme`). The RN port must keep this rule: one renderer, data-driven by the preset object.

---

### 7.1 Colour tokens

#### 7.1.1 Fixed constants (theme.rs:9-20)

| Name | Type | Value | Hex | Used for |
|---|---|---|---|---|
| `BG` | const | rgb(12,10,14) | `#0c0a0e` | dark window base under the animated background (theme.rs:10); `bg()` dark fallback |
| `TEXT` (pub) | const | rgb(242,240,245) | `#f2f0f5` | dark main text (theme.rs:11) |
| `TEXT_DIM` | const | rgb(178,172,186) | `#b2acba` | dark secondary text default; initial value of `DIM` atomic (theme.rs:12, 411) |
| `TEXT_FAINT` | const | rgb(130,124,140) | `#827c8c` | dark faint text (counts, hints, placeholders) (theme.rs:13) |
| `BG_LIGHT` | const | rgb(246,244,248) | `#f6f4f8` | light window base (theme.rs:15) |
| `TEXT_LIGHT` | const | rgb(22,20,26) | `#16141a` | light main text (theme.rs:16) |
| `TEXT_DIM_LIGHT` | const | rgb(86,82,94) | `#56525e` | light secondary text (theme.rs:17) |
| `TEXT_FAINT_LIGHT` | const | rgb(124,118,132) | `#7c7684` | light faint text (theme.rs:18) |
| `RED` (pub) | const | rgb(255,48,72) | `#ff3048` | default accent until a cover provides one; accent fallback in every widget that reads the accent from ctx (`unwrap_or(theme::RED)`, e.g. widgets.rs:458, 587, 656); idle art accent (art.rs:371); text selection fill (theme.rs:1754) |
| surface dark | literal | rgb(28,24,32) | `#1c1820` | `surface_fill()` dark (theme.rs:133, 248) |
| surface light | literal | rgb(252,251,253) | `#fcfbfd` | `surface_fill()` light (theme.rs:133) |
| menu dark default | literal | rgb(38,34,42) | `#26222a` | `menu_fill()`/`menu_fill_solid()` fallback (theme.rs:108, 122, 249) |
| on-fill dark ink | literal | gray 15 | `#0f0f0f` | `on_text()`, `on_fill()` dark choice (theme.rs:76, 82, 792) |
| contrast() dark ink | literal | gray 20 | `#141414` | `widgets::contrast()` (widgets.rs:557-560) |

#### 7.1.2 Resolved colour functions (call every frame; mode-dependent)

`light()` reads a global atomic set by `set_mode(ctx, light)` (theme.rs:24-38). Changing mode rebuilds egui visuals. `filed(slot)` returns the `theme.conf` colour for that slot only if the file's mode matches the current mode (theme.rs:290-302).

| Function | Dark | Light | Override order | file:line |
|---|---|---|---|---|
| `text()` | `TEXT_OVER` (preset `app.text_color`) else `TEXT` | `TEXT_LIGHT` | theme.conf `text` > light > preset `text_color` > TEXT | theme.rs:41-55 |
| `text_dim()` | `DIM` atomic = preset `app.text_dim` (default `#aaaaaa`; ytm-rs/classic `#b2acba`) | `TEXT_DIM_LIGHT` | theme.conf `text-dim` > light const > preset | theme.rs:414-423, 1685-1686 |
| `text_faint()` | `TEXT_FAINT` | `TEXT_FAINT_LIGHT` | theme.conf `text-faint` first | theme.rs:87-89 |
| `on_text()` (ink on a fill of `text()`) | gray 15 | white | with theme.conf text: luma(text) > 140 ? gray 15 : white | theme.rs:72-84 |
| `bg()` | `BG` | `BG_LIGHT` | theme.conf `background` first | theme.rs:92-94 |
| `surface_fill()` (dialogs, floating cards) | rgb(28,24,32) | rgb(252,251,253) | theme.conf `surface` first | theme.rs:132-134 |
| `menu_fill()` (menus/popups) | see algorithm below | white | theme.conf `menu` first (solid) | theme.rs:97-110 |
| `menu_fill_solid()` (toasts, selection bar, volume popup) | `hex(app.menu_color)` or rgb(38,34,42), alpha `max(menu_look.alpha, 0.85)` | white | theme.conf `menu` first | theme.rs:114-124 |
| `glass(a)` (controls: hover, selection, tracks, fields, toggles) | white @ `min(a * max(chrome.glass,1),1)` | black @ same | — | theme.rs:385-387, 399-402 |
| `glass_panel(a)` (decor: panels, dividers, placeholders) | white @ `min(a * chrome.glass,1)` | black @ same | — | theme.rs:391-393 |
| `panel(a)` (sidebar, player bar, queue over background) | black @ a (`shade`) | white @ clamp(a) | — | theme.rs:406-408 |
| `shade(a)` | black @ a | black @ a | — | theme.rs:751-753 |
| `on_fill(fill)` | gray 15 or white, whichever has higher WCAG contrast | same | — | theme.rs:791-794 |
| accent | see 7.1.5 | deepened to 3:1 vs `bg()` | — | ui/mod.rs:1832-1836 |

`GLASS` multiplier = `preset.chrome.glass` clamped 0..2.5 (theme.rs:381, 1684). `glass()` can only be made stronger by a theme (never < 1x), `glass_panel()` follows it down to 0.

`menu_fill()` dark algorithm (theme.rs:105-109):
```
look = active preset .app
alpha = (look.glass.menu is set AND shader::glass_ready()) ? look.menu_look.alpha : max(look.menu_look.alpha, 0.85)
color = hex(look.menu_color), accepted only if alpha >= max(look.menu_look.alpha, 0.6) OR (r+g+b) <= 380; else rgb(38,34,42)
return with_alpha(color, alpha)
```
Meaning: a see-through menu is allowed only when it is actually frosted; otherwise it is at least 85% opaque.

Colour maths helpers (port verbatim):
- `luma(c) = 0.299 r + 0.587 g + 0.114 b` (0..255) (theme.rs:136-138). "Light" threshold everywhere is luma > 140.
- `lerp_color(a,b,t)` linear per channel **in premultiplied space**, rounded (theme.rs:762-766).
- `over(fg,bg)` = premultiplied source-over onto opaque bg (theme.rs:769-773).
- WCAG `luminance` / `contrast` (theme.rs:776-788).
- `deepen(c,bg,ratio)`: if contrast(c,bg) < ratio, binary-search 8 steps for minimal black mix `lerp_color(c, BLACK, t)` reaching ratio (theme.rs:797-811).
- `widgets::contrast(bg)`: luma > 150 ? gray 20 : white (widgets.rs:557-560).

#### 7.1.3 egui global visuals (theme.rs:1747-1793) — what egui-drawn things look like

| Visual | Value |
|---|---|
| base | `Visuals::light()` / `Visuals::dark()` per `light()` (1749) |
| `panel_fill` | `bg()` (1750) |
| `window_fill` (windows, tooltips) | `surface_fill()` (1751) |
| `extreme_bg_color` (text edit bg) | `glass(0.08)`, or `glass(input.fill)` when `app.input` set (1752, 1785-1786) |
| `override_text_color` | `text()` (1753) |
| `selection.bg_fill` | `RED` @ 0.5 dark / 0.3 light (1754) — note: the fixed red, not the live accent |
| `selection.stroke` (focus ring of text fields) | only if `app.input.focus_px > 0`: width focus_px, colour `white@focus_white` (dark) or `preset.accent(RED)` (1788-1790) |
| `hyperlink_color` | `text()` (1755) |
| `interact_cursor` | PointingHand (1756) |
| `window_corner_radius` | `app.panel_radius` clamp 0..32 (1757-1758) |
| `menu_corner_radius` | `menu_radius()` (1759) |
| `window_stroke` | 1 px, `app.menu_border > 0` ? white/black @ menu_border : `glass(0.08)` (1760) |
| `popup_shadow` | offset [0,8], blur 28, spread 0, `shade(0.5)` dark / `shade(0.16)` light; overridden by `menu_look.shadow [y, blur, a]` (1761-1764) |
| widget corner radius | `chrome.radius` clamp 2..28 (default 18) (1765, 1775) |
| widget fills (`bg_fill`, `weak_bg_fill`) | inactive `glass(0.08)`, hovered `glass(0.14)`, active (pressed) `glass(0.2)`, open `glass(0.14)`; no stroke; `fg_stroke` = `text()` (1766-1777) |
| inactive corner override | `input.radius` clamp 0..28 when `app.input` set (1787) |
| noninteractive `bg_stroke` (separators) | 1 px `glass(0.08)` (1778) |
| scrollbar handle colour | `app.scrollbar_color` (dark only) → inactive/hovered/active `fg_stroke` (1779-1784) |

#### 7.1.4 Light vs dark handling

- Mode source: Settings › Appearance › Mode `Appearance::{System(default), Light, Dark}` (theme.rs:426-465). System = OS (Windows registry `AppsUseLightTheme`, Linux portal `color-scheme`, else eframe's) polled every 2 s (theme.rs:467-610).
- A `theme.conf` with a `background` forces its own mode: luma(bg) > 140 → light (theme.rs:211-219, 330-337; ui/mod.rs:1838-1845).
- Pages are light only when mode is light **and not fullscreen**; **Now playing always draws dark** (over the album art); the player bar follows pages until Now playing is > 50% open (ui/mod.rs:2180-2186). The port must support drawing a subtree in forced-dark while the rest is light (a nested theme provider).
- Light substitutions: `glass*` → black alpha; `panel` → white alpha; menus → solid white; surface rgb(252,251,253); `selection` red 0.3; accent `deepen(accent, bg(), 3.0)` (ui/mod.rs:1832-1836); song-row playing title `deepen(accent,row_bg,4.5)` (widgets.rs:1759-1765); popup shadow alpha 0.16.
- Preset page colour in light mode: `background.solid_light` if given, else `derived_light(solid)` = per channel `243 + c*9/255` (preset.rs:2033-2047).
- Theme-specific selected/text colours (`chip_look.selected_fill`, `selected_text`, `text_color`, `scrollbar_color`, `input.focus_white`) are dark-only and ignored in light (widgets.rs:663-665, 692; theme.rs:1779, 1790).

#### 7.1.5 Accent sources

User setting `AccentSource` (ui/mod.rs:187-232), persisted under key `custom_accent` as `""` (Theme), `"system"`, `"file"`, or `"#rrggbb"` (Custom).

| Source | Resolution (ui/mod.rs:1823-1830) |
|---|---|
| `Theme` (default) | `preset.accent(cover_accent)` |
| `System` | OS accent (`theme::system_accent()`), else `preset.accent(cover_accent)` |
| `File` | `theme.conf` `accent`, else `accent.txt` (one `#rrggbb`, polled 2 s, UTF-8 or UTF-16LE; theme.rs:635-660), else `preset.accent(cover_accent)` |
| `Custom(c)` | `c` (picked with colorpick, 7.4.15) |

`Preset::accent(from_cover)` (preset.rs:2026-2031): `preset.accent == "system"` → OS accent else cover; `"#rrggbb"` → that; anything else (`"cover"`) → cover. A preset that omits `accent` gets the **struct default `"#ff0033"`** (preset.rs:2014), i.e. a fixed red — distinct from `RED #ff3048`.

Final accent: `accent_color()` = base, deepened to 3:1 vs `bg()` in light (ui/mod.rs:1832-1836); published each frame into egui temp data `Id::unique("accent")` (ui/mod.rs:2207-2208), and every widget reads it from there. Cover accent is swapped instantly on track change (`self.accent = art.accent`, ui/mod.rs:1884-1891); only the background crossfades.

OS accent (Windows): `HKCU\...\Explorer\Accent\AccentPalette` 8 RGBA swatches lightest first; **swatch index 1 for dark, index 4 for light**; fallback DWM `AccentColor` (0xAABBGGRR) for both (theme.rs:612-631, 674-695). **Android mapping:** Material You dynamic colour — use `system_accent1_200` (dark) / `system_accent1_600` (light) via `PlatformColor('@android:color/system_accent1_200')` or a native module (Android 12+); fall back to cover accent below API 31.

`theme.conf` (Settings › From file; data dir; polled every 2 s; theme.rs:140-353): lines `name = #rrggbb` (`=` or `:`; quotes and trailing `,;` stripped; lines starting `#`, `//`, `;` are comments). Names: `accent`; `background|bg`; `surface`; `menu`; `text|foreground|fg`; `text-dim|aux-foreground|secondary`; `text-faint|faint` (`_`→`-`, case-insensitive). Fill-in (`filled`, theme.rs:194-208): with background: `text` defaults to `TEXT_LIGHT` if luma(bg) > 140 else `TEXT`; `surface = lerp(bg, ink, 0.06)`; `menu = lerp(bg, ink, 0.11)`; `text_dim = lerp(ink, bg, 0.28)`; `text_faint = lerp(ink, bg, 0.5)`. Text only: dim/faint lerped toward `BG` (light ink) or `BG_LIGHT`. With a background, pages become that flat colour instead of album art.

#### 7.1.6 Cover colour extraction (art.rs) — port exactly

Constants (art.rs:17-36): `SIZE=64`, `TINT=0.45`, `TINT_LUMA=110`, `VIVID_SCORE=0.05`, `VIVID_SHARE=0.015`, `HUE_BINS=12` (30° each), `ACCENT_LUMA=90`, `GREYSCALE=0.05`.

Pipeline `process(bytes)` (art.rs:82-105):
1. Decode to RGB; crop to the same square the sleeve shows (`model::square_crop_px`, mirrors `Thumb::square_uv`: aspect > 1.6 → centre square; 1.2 < aspect ≤ 1.6 → 16:9 inside 4:3: middle 75% vertically; model.rs:13-26).
2. Resize to 64×64, `FilterType::Triangle`.
3. `analyse` (art.rs:243-323), per pixel with rgb in 0..1:
   - `sum += rgb`; `chroma += max-min`.
   - skip if `max <= 0.45`; `sat = (max-min)/max`; `score = sat² · (1 - |max-0.75|) · smoothstep(0.45, 0.6, max)`.
   - if `score > 0.05`: bin = hue sector (`hue_bin`, standard HSV hue/6·12, art.rs:326-336); bin += `rgb·score`, weight += score, count += 1; `bucket_n += 1`.
   - `mean = sum/n`; `raw = clamp(chroma/n + bucket_n/n·0.35, 0, 1)`; `colour = smoothstep(0.05, 0.26, raw)`.
   - `neutral = luma(mean) > 0.6 ? 140 : 210` (pale covers → mid grey, dark covers → near-white).
   - group(i) = bins i-1, i, i+1 summed; candidate bins: `bins[i].weight·4 >= group(i).weight` (centred); keep groups with `count/n >= 0.015`; pick max total weight.
   - accent = vivid ? `lift(weighted_rgb·255, cap 3.5)` : colour <= 0 ? `gray(neutral)` : `lift(mean·255, cap 3.0)` faded toward `neutral` by `keep = min(colour·2, 1)`.
   - `lift(c, cap)`: `k = clamp(220/max(c), 1, cap)`; `c·k` clamped 255 (art.rs:340-344).
4. `backdrop` (art.rs:124-153): brightness = mean luma/255. Tint target = accent scaled so luma ≤ 110. Each pixel: `dark = 1 - smoothstep(0, 0.5, luma/255)`; `pull = dark · 0.45 · colour`; `p += (tint - p)·pull`. Then 3× separable box blur radius 6 (art.rs:147-150, 196-221). Theme `blur_passes` adds up to 6 extra box blurs radius 3 (`soften`, art.rs:156-166).
5. UI accent = `readable(accent)`: if luma < 90, wash toward white by `t = (90-l)/(255-l)` (art.rs:349-355).

Other entry points: animated cover frame → nearest-neighbour 64×64 then same (art.rs:111-121); video frame backdrop → 64×64, 2× box blur r4, accent white (art.rs:169-187); idle art (nothing playing): procedural gradient `r=40+70(1-y)x, g=18+10y, b=46+60y(1-x)`, accent `RED`, brightness 0 (art.rs:359-372). `readable_dim(shown)`: knee 0.2, cap 0.3, `eased = 0.2 + 0.1·(1-exp(-(shown-0.2)/0.1))`, factor `eased/shown` (art.rs:374-391) — "Dim bright covers".

RN: run this in the Rust core (FFI) on the 64×64 image and return `{accent, brightness, rgba64}`; do not reimplement in JS.

---

### 7.2 Theme presets (JSON schema)

#### 7.2.1 Loading, merging, selection

- Embedded at compile time: `build.rs:60-76` writes `OUT_DIR/theme_presets.rs` = `&[(id, include_str!(path))]` sorted by path; covers likewise (`build.rs:78+`, `assets/themes/covers/<id>.jpg`, JPEG).
- Parse: `serde_json::from_str::<Preset>` (preset.rs:2071-2092). **Every struct is `#[serde(default, deny_unknown_fields)]`**: a missing field at any depth takes that struct's `Default` (so a partially given nested object merges field-by-field with defaults); an unknown field rejects the whole file (logged, skipped). `Vec`/`HashMap` fields replace wholesale; `Option` defaults to `None`. Defaults = "stock YouTube Music + Better Lyrics", **not** Onii-Sound (preset.rs:1-3).
- Order: `ytm-rs` first, `classic` second, rest by lowercase name (preset.rs:2084-2089). `get(id)` falls back to `all()[0]` = Onii-Sound; `DEFAULT_ID = "Onii-Sound"` (preset.rs:14, 2094-2096).
- Active preset = global index (`set_active`, `active()`, preset.rs:2098-2108), synced once per frame from the saved `theme_id` (ui/mod.rs:1852-1856). `apply_chrome` (theme.rs:1683-1691) pushes: `GLASS ← chrome.glass`, `DIM ← app.text_dim`, `TEXT_OVER ← app.text_color`, `FADE ← ui_fade_secs/0.18` clamp 0.3..3, egui style, fonts (`app.font`, plus `lyrics.font` of the theme and of the picked lyric look). Re-applied when the key `"{theme_id}|{lyric_look}"` changes (ui/mod.rs:2199-2206).
- Validation (test, preset.rs `themes_are_complete`): id == file stem, non-empty name/creators/blurb/source, accent ∈ {cover, system, #hex}, `background.solid` and `app.text_dim` valid hex, `lyrics.font_rem` ascending and non-empty (or `font_vw`), `spin_secs > 0`, `rem > 0`. Every non-`ytm-rs` source has a cover.
- Colour strings: `hex("#rrggbb")` only 6-digit (preset.rs:2059-2066). `paint(name, accent)`: `"accent"|"cover"` → accent, `"white"|""` → white, else hex else white (preset.rs:2050-2056).
- User overrides layered on top (not in the JSON): Accent source (7.1.5), Font (7.3.3 — wins over `app.font` **and** lyric fonts), Lyrics look borrowed from another theme (`lyric_prefs.look`, lyric_prefs.rs:108-110), Mode, Animation speed, Glass on/off (`glass_on`, ui/mod.rs:1341, 2164), Zoom, theme.conf.

RN proposal: ship the 29 JSON files as assets; implement `mergeDefaults(DEFAULT_PRESET, json)` recursively for plain objects (arrays/maps replace), and reject unknown keys in a dev-only validator. Better: parse in Rust via FFI and return the fully defaulted `Preset` as JSON, guaranteeing identical defaults.

#### 7.2.2 `Preset` root (preset.rs:1985-2022)

| Field | Type | Default | Meaning |
|---|---|---|---|
| `id` | string | `""` | must equal file stem |
| `name` | string | `""` | gallery title |
| `creators` | string[] | `[]` | |
| `blurb` | string | `""` | |
| `source` | string | `""` | `"Onii-Sound"` for built-ins |
| `accent` | string | `"#ff0033"` | `"cover"`, `"system"` or `#rrggbb` (7.1.5) |
| `background` | Background | 7.2.3 | |
| `lyrics` | LyricStyle | 7.2.4 | |
| `cover` | CoverStyle | 7.2.5 | |
| `now_playing` | NowPlayingStyle | 7.2.6 | |
| `chrome` | Chrome | 7.2.7 | |
| `app` | AppStyle | 7.2.8 | |

#### 7.2.3 `background` — Background (preset.rs:67-178); renderer detailed elsewhere

`mode` enum BgMode (preset.rs:18-32): `kawarp` (animated warped blurred cover) | `cover_static` (default; blurred still, ¼ brightness) | `accent_gradient` (flat dark + gradient in cover colour) | `solid` | `cover_fullbleed` (cover fills NP behind scrim).

| Field | Type | Default | | Field | Type | Default |
|---|---|---|---|---|---|---|
| mode | BgMode | cover_static | | crossfade_secs | f32 | 1.4 |
| solid | hex | `#030303` | | crossfade_delay | f32 | 0.0 |
| solid_light | hex | `""` (derived) | | beat_threshold | f32 | 0.0 |
| intensity | f32 | 1.0 | | auto_dim | f32 | 0.0 |
| saturation | f32 | 1.5 | | auto_dim_from | f32 | 0.0 |
| speed | f32 | 1.0 | | dither | f32 | 0.006 |
| scale | f32 | 1.2 | | blur_passes | u32 | 6 |
| np_dim | f32 | 0.25 | | video_backdrop | bool | false |
| page_dim | f32 | 0.5 | | fade | [f32;2] | [0.4, 1.0] |
| reactive | f32 | 1.0 | | np_contrast | f32 | 1.0 |
| audio_speed | f32 | 0.0 | | fullbleed_fade | bool | false |
| scrim | f32 | 0.0 | | video | VideoBackdrop | all None |
| layer | CoverLayer? | None | | fullscreen_fullbleed | f32? | None |
| scrim_gradient | [f32;2]? | None | | overlays | Overlay[] | [] |
| scrim_across | bool | false | | | | |

`CoverLayer` (35-47): `opacity` 0, `pulse_secs` 0, `pulse` 0, `rotate_secs` 0, `brightness?`, `saturate?`. `Overlay` (50-65): `color "white"`, `alpha 0.1`, `x 0.5`, `y 0.5`, `rx 0.5`, `ry 0.5`. `VideoBackdrop` (131-142): `saturation?`, `dither?`, `auto_dim?`, `blur_passes?`.

#### 7.2.4 `lyrics` — LyricStyle (preset.rs:333-725); karaoke renderer detailed elsewhere

Enums: `Align` left|center|right (182-189); `AgentAlign` stock|same|only_v1_left (191-202); `Weight` regular|semibold|bold(default)|medium|light|extra_bold (204-239); `Fill` sweep(default)|word|line (241-251); `Instrumental` note(default)|dots|ring|glyph|hidden (253-267). `Timing {frac 0, secs 0.2, delay 0}` (270-282). `WordBounce {lift, scale, secs, settle, spring, dur_ratio, side_em, from_alpha}` all 0/false (285-303). `LetterWave {on true, crest 0.05, settle 0.02, secs 0.9, emphasis 1.11, long_secs 1.5, min_secs 0, max_letters 0, rest_scale 1.0, glow_rem 0}` (306-331).

| Field | Default | Field | Default | Field | Default |
|---|---|---|---|---|---|
| agent_align | stock | weight | bold | font | `"inter"` |
| rem (pt per rem) | 10.0 | font_rem `[[minW,rem]]` | [[0,3.0]] | font_vw | None |
| fullscreen_scale | 1.0 | line_height | 1.333 | letter_spacing_em | 0.0 |
| line_padding_rem | 2.0 | padding_inline | [0,0] | anchor | 0.37 |
| fill | sweep | dim_alpha | 0.3 | sung_color | `"white"` |
| agent_colors | [] | dim_from_agent | false | past / upcoming | [] (=[1,0]) |
| past_line_synced / upcoming_line_synced | [] | past_dim_alpha | None | past_color | `""` |
| opacity_transition | Timing default | blur_transition | Timing default | line_ease | None |
| past_/active_ opacity/blur _transition | None | pre_sharp_secs | 0 | active_opacity_line_synced | None |
| scroll_opacity | 1.0 | scroll_scale | None | hover_opacity | None |
| hover_box | None | reveal_dim_alpha | None | line_fade_secs | 0.33 |
| hover_reveal | false | hover_scale | None | rest_scale | 0.95 |
| active_scale | 1.0 | scale_secs | 0.166 | scale_ease / scale_exit_ease | None |
| line_enter | None | letter_wave | LetterWave default | wobble | true |
| wobble_secs | 1.0 | word_bounce | None | word_rise_px | 0 |
| word_rise_secs | 0.4 | word_rest_scale | 1.0 | word_gap_em | 0 |
| word_shadow | None | active_alpha | 1.0 | sweep_lead | 0.1 |
| sweep_ratio | 1.6 | glow_ratio | 1.2 | glow_min_secs | 1.2 |
| sung_fade | None | glow_color | `"white"` | glow_alpha | 0.5 |
| long_glow_alpha | 0.5 | glow_rem | 0.8 | sweep_band | [] |
| sweep_band_width | 0.6 | stroke_em | 0 | stroke_color | `""` |
| background_em | 0.75 | background_alpha | 0.78 | background_weight | semibold |
| instrumental | note | instrumental_rem | None | instrumental_breathe | None |
| instrumental_chip | None | credits_alpha | [0.2, 0.85] | edge_fade | [0,0] |
| balance | false | font_vw_steps | [] | fullscreen_padding_rem | None |
| aura | None | marker_px | None | line_exit | None |
| exit_fade | None | agent_glow | [] | aura_colors | [] |
| marker_colors | [] | active_glow | None | active_glow_colors | [] |
| hover_glow | None | column_overlays | [] | rest_saturate | 1.0 |
| scroll_curve | None | line_stagger | 0.05 | hide_instrumental_only | false |
| sweep_soft | None | sweep_end | None | hover_dim_alpha | None |
| hover_box_line | 0 | hover_box_pop | None | marker_hover | 0 |
| glow_ease | None | glow_fade_secs | 0 | background_gap_em | 0.1 |
| background_sung_alpha | None | word_shadow_blur | 1.0 | word_shadow_unsung | false |
| padding_vw | None | line_padding_vh | None | padding_top | 0 |
| fullscreen_inline | None | font_vw_full | None | credits_center | false |
| credits_weight | regular | credits_margin_rem | 0 | instrumental_glow | 0 |
| dot_em | None | ring_wave | false | resume_look `[radius,white fill,white outline]` | [10, 0.10, 0.2] |
| scroll_transition | None | scroll_opacity_transition | None | word_rise_ratio | 0 |
| word_rest_em | 0 | hover_unsung_alpha | None | hover_glow_sung_only | false |
| panel_reveal | false | background_lit_alpha | None | line_exit_by_side | false |
| active_blur_from | None | marker_colors_alt | [] | rest_saturate_far | None |
| resume_height / resume_text_px | None | resume_black | false | resume_shadow / resume_fullscreen | None |
| scroll_secs | 0.75 | scroll_ease | [0.86,0,0.2,1] | scroll_offset | 0.5 |
| early_scroll | 0.54 | | | | |

Lyric size in points = `font_rem[*][1] × rem` (default 3.0 × 10 = 30 pt; ytm-rs/classic set `rem: 16` → 48 pt). Unsynced lyrics: `font_rem[0][1] × rem × 0.66` (`plain_size`, preset.rs:728-732).

#### 7.2.5 `cover` — CoverStyle (preset.rs:765-909)

Enums: `Layout` split(default)|lyrics_only|cover_hero|corner (736-745); `Side` left|right (747-753); `Shape` rounded|circle|record (755-763).

| Field | Default | Field | Default |
|---|---|---|---|
| layout | split | side | left |
| shape | rounded | radius | 3.0 |
| radius_pct | None | spin_secs | 60.0 |
| spin_when_paused | false | record_details | false |
| brightness | 1.0 | size | 1.0 |
| size_vh | None | max_px | None |
| offset_vh | [0,0] | shadow (alpha) | 0.0 |
| shadow_blur | 60.0 | shadow_offset | 0.0 |
| outline `[px, white a]` | [0,0] | opacity | 1.0 |
| max_frac | None | shadow2..shadow5 `[y,blur,a]` | None |
| open_slide | 0.0 | open_fade | false |
| overlay_gradient | None | fullscreen | CoverFullscreen? None |
| open_scale | 1.0 | open_secs | 0.6 |
| size_steps | [] | top_only | false |
| padding | [0,0] | disc_slide_secs | 0.0 |
| hover_dim | 0.28 | | |

`CoverFullscreen` (826-861): `radius?`, `size_vh?`, `max_px?`, `no_outline`, `width_frac?`, `plain_shape`, `padding?`, `enter?`, `leave?`, `enter_shift_vh`, `leave_shift_vh`, `settle_fade`, `shadow?`, `brightness?`, `corner_layout`, `side?`, `layout?`, `radius_pct?`, `top_only`.

#### 7.2.6 `now_playing` — NowPlayingStyle (preset.rs:912-1076)

Defaults (1074): `title_align center`, `title_px 24`, `artist_px 16`, `title_lyric_font false`, `show_title true`, `info_card false`, `info_card_text_only false`, `show_video_switch true`, `video_radius None`, `switch SwitchLook::default`, `title_alpha 1`, `artist_alpha 1`, `title_weight bold`, `artist_weight regular`, `title_card None`, `info_card_look [0.45, 14]`, `panel_frac None`, `cover_controls false`, `video_lyrics false`, `video_max_frac None`, `no_lyrics_text ""`, `no_lyrics {rem 1.4, icon false, center_after -1, stays false}` (1028-1032), `video_panel_frac None`, `video_pill false`, `title_max_px None`, `title_shadow None`, `cover_buttons [44, 0.5, 1.0]`, `fullscreen_cover_buttons None`, `fullscreen_panel_frac None`, `fullscreen_padding None`, `header_autohide false`, `cover_play_px 76`, `cover_play_bare false`, `cover_progress false`, `fullscreen_progress_px 0`, `title_edge_fade 0`, `info_card_top false`, `info_card_margin 0`, `info_card_weights None`, `fullscreen_title_weight None`, `fullscreen_panel_inset None`, `fullscreen_progress_radius 0`, `cover_play_hover 1.0`, `info_card_fullscreen_only false`, `fullscreen_show_title None`, `fullscreen_text_px None`, `fullscreen_title_card None`.
`SwitchLook` (1034-1055): `back?`, `selected?`, `radius?`, `stroke 0`, `back_black`, `shadow?`, `at_corner`, `at_right`, `plain`, `y_offset_full?`. `TitleCard` (1057-1070): `fill`, `stroke`, `radius`, `dashed`, `shadow?`, `attached`, `pad` (all 0/false).

#### 7.2.7 `chrome` — Chrome (preset.rs:1114-1324): global control radius + player bar

Enums: `PlayerBar` docked|floating (1080-1086); `ProgressAt` top|bottom|above_transport (1088-1098); `PlayButton` disc (white disc, dark glyph)|bare|ghost (white 10% + thin outline)|accent (1100-1112); `TimeAt` right|under_transport|above_progress (1228-1238); `BarLayout` song_left|song_middle (1240-1248).

| Field | Default | Maps to |
|---|---|---|
| glass | 1.0 | `GLASS` multiplier (theme.rs:1684) for `glass()`/`glass_panel()` |
| radius | 18.0 | egui widget radius (clamp 2..28); chip radius base `radius×0.55` |
| player_bar | docked | |
| bar_height | 72.0 | |
| bar_radius | 18.0 | floating bar radius |
| bar_color | `""` (black; white in light) | |
| bar_margin | [14,14] | floating bar [sides, bottom] |
| bar_max_px | None | |
| progress_at | top | |
| progress_px | 3.0 | |
| progress_color | `"accent"` | via `paint()` |
| progress_radius | 0.0 | |
| progress_thumb | true | |
| play_button | disc | |
| hide_volume | false | |
| disc_secs / thumb_disc_secs | None | |
| thumb_px / thumb_radius | None | |
| bar_title_px / bar_title_weight | 15.0 / semibold | |
| bar_byline_px / bar_byline_alpha | 13.5 / 1.0 | |
| bar_shadow / bar_border_alpha | None / None | |
| icon_scale / icon_alpha | 1.0 / 1.0 (min 0.75 / 0.5) | |
| progress_alpha / progress_track | 1.0 / 0.12 | |
| progress_gradient | [] | |
| time_weight / time_alpha | regular / 1.0 | |
| bar_layout | song_left | |
| bar_np_alpha | None | |
| bar_cover_alpha | 0.0 | |
| volume_on_hover / byline_marquee | false / false | |
| marquee_fade | 0.0 | |
| bar_pad | None | |
| transport_gap / transport_scale / play_scale | 1.0 / 1.0 / 1.0 | |
| side_alpha | 1.0 | |
| transport_shift / transport_shift_frac | 0.0 / 0.0 | |
| track_block | None | |
| time_at | right | |
| like_on_hover / like_hover_scale | false / 1.0 | |
| progress_inset / progress_thumb_px / progress_thumb_dot | 0 / 7.0 / false | |
| bar_np_border / bar_np_no_edge | true / false | |
| bar_tint / bar_tint_alpha | [] / 0.0 | |
| bar_edge_color / bar_edge_top | `""` / false | |
| bar_docked_shadow / thumb_glow / thumb_glow_color | None / None / `""` | |
| tip_fill / tip_text | `""` / `""` | |
| progress_width_frac | None | |
| progress_thumb_color / _dot_color / _dot_frac / _pill | `""` / `""` / 0.4 / None | |
| marquee_secs | None | |

#### 7.2.8 `app` — AppStyle (preset.rs:1384-1981): interface tokens

Enums: `PageBg` same|static|accent|solid(default) (1328-1340); `SidebarStyle` glass|transparent(default)|solid|floating (1342-1351); `NavStyle` pill(default)|accent|bar|text|inverse (1353-1367); `ChipStyle` pill(default; selected = text colour)|outline|accent|tonal|ghost (1369-1382).

| Field | Type | Default | Theme token / consumer |
|---|---|---|---|
| font | string | `"inter"` | interface font family (7.3) |
| page_bg | PageBg | solid | |
| page_dim | f32? | None | |
| sidebar | SidebarStyle | transparent | |
| sidebar_alpha | f32 | 0.28 | |
| sidebar_border | f32 | 0.0 | |
| bar_alpha | f32 | 1.0 | |
| bar_border | bool | false | |
| nav | NavStyle | pill | |
| chip | ChipStyle | pill | `chip_at_least` (widgets.rs:653-670) |
| chip_radius | f32? | None → `clamp(chrome.radius×0.55, 4, 17)` | widgets.rs:655 |
| card_radius | f32 | 3.0 | `card_radius()` clamp 0..40 (theme.rs:703-705) |
| card_fill / card_stroke | f32 | 0 / 0 | card bg glass alpha / 1 px outline (widgets.rs:888-893) |
| thumb_radius | f32 | 2.0 | `thumb_radius()` clamp 0..20 (theme.rs:708-710) |
| panel_radius | f32 | 8.0 | `panel_radius()` clamp 0..32, egui window radius (theme.rs:713-715, 1757) |
| menu_radius | f32? | None | `menu_radius()` = menu_radius ?? max(panel_radius,12), clamp 0..32 (theme.rs:722-725) |
| menu_border | f32 | 0.0 | window_stroke alpha (theme.rs:1760) |
| menu_color | hex | `""` | menu fill (theme.rs:108) |
| hover | f32 | 1.0 | `hover_k()` clamp 0..2.5: multiplies card image zoom (theme.rs:747-749, widgets.rs:894) |
| text_dim | hex | `"#aaaaaa"` | `text_dim()` (theme.rs:1685) |
| search_radius / search_alpha / search_border | f32 | 8 / 0.09 / 0 | search box |
| hide_scrollbars | bool | false | all scrollbar opacities 0 (theme.rs:1725-1729) |
| accent_controls | bool | false | accent on play button, sliders, toggles |
| sheet | [f32;2]? | None | layered page sheet [white a, top-left radius] |
| all_bold | bool | false | `regular()`/`semibold()`/medium/light → bold (theme.rs:930-963) |
| controls | Controls | below | |
| nav_item | NavItem | below | |
| chip_look | ChipLook | below | |
| card_look | CardLook | below | |
| row_look | RowLook | below | |
| menu_look | MenuLook | below | |
| search_look | SearchLook | below | |
| top_bar | TopBarLook | below | |
| toast_look | ToastLook | below | |
| toggle_look | ToggleLook | below | |
| scrollbar | [w, a]? | None | bar_width = w; dormant/active/interact handle opacity a×0.6 / a / min(2a,1) (theme.rs:1730-1734) |
| heading_px / heading_weight | f32 / Weight | 24 / bold | shelf heading (widgets.rs:2044) |
| strap_alpha | f32 | 1.0 | strapline opacity (widgets.rs:2042) |
| page_wash / page_wash_color | [a, px]? / str | None / `""` | |
| page_rise_px | f32 | 0 | |
| immersive_header | f32? | None | |
| header_title_px | f32 | 40 | album/playlist header title |
| glass | GlassLook | all None | frosted surfaces (7.4.17) |
| morph_loader | bool | false | `loader()` (widgets.rs:444-467) |
| squircle | bool | false | superellipse corners (widgets.rs:485-510, 2307) |
| scrollbar_color / scrollbar_home_hidden | str / bool | `""` / false | |
| heading_tracking_em | f32 | 0 | heading letter spacing = em × heading_px (widgets.rs:2044) |
| header_title_weight | Weight | bold | |
| header_image_alpha / header_gradient | f32? / [f32;2]? | None | |
| input | InputLook? | None | text fields (theme.rs:1785-1791) |
| dialog_bottom_line | bool | false | widgets.rs:1145-1148 |
| queue_upper / queue_card | bool | false | |
| np_solid | hex | `""` | |
| tabular_digits | bool | false | `digits_at` (widgets.rs:1893-1898) |
| page_saturation / page_contrast / page_scale | f32? / f32 / f32? | None / 1.0 / None | |
| np_open_secs | f32 | 0.42 | |
| text_color | hex | `""` | `TEXT_OVER` (theme.rs:1687) |
| ui_fade_secs | f32? | None | `FADE = ui_fade_secs / 0.18`, clamp 0.3..3 (theme.rs:1688) |
| header_art_shadow / header_art_hover / header_play_shadow | [3]? / f32 / [3]? | None / 1.0 / None | |
| queue_look | QueueLook | below | |
| top_songs_cols | u32 | 1 | |
| icons | map name → VectorIcon | {} | theme's own SVG icons (7.3.6) |

Sub-structs:

| Struct (preset.rs) | Field: default |
|---|---|
| `InputLook` (1497-1512) | fill 0.08, radius 8.0, focus_px 0, focus_white None |
| `FocusRing` (1514-1528) | color `"white"`, px 2.0, inner_px 0 |
| `GlassLook` (1530-1552) `[blur px, saturation, contrast]` each Option | top_bar, bar, menu, search_drop, toast, dialog, card_play, title_card, tabs, switch, resume, instrumental, search |
| `Controls` (1554-1592) | idle_alpha 1.0 (min 0.5), ghost_outline 0.0, press_scale 0.9, hover_scale 1.0, arrow_hover None, button_fill 0.10, button_hover 0.08, accent_primary false, hover_border 0.0, press_fill 0.0, shadow None, press_cards 1.0, press_chips 1.0, press_rows 1.0, play_hover_scale 1.05, focus None, spring false |
| `NavItem` (1594-1638) | radius None, height 42, hover 0.05, selected 0.10, slide 0, rail false, rail_px 76, rail_labels false, width None, press 0, hide_divider false, scroll_fill false, side_margin 0, playlists_label `""`, playlists_plus false, cover_tint None, selected_fill `""`, bar_px 20, rail_height None, hover_zoom 1.0 |
| `ChipLook` (1640-1666) | height 34, fill None, hover None, selected_fill `""`, selected_alpha 1.0, selected_text `""`, weight semibold, border 0, selected_weight None, segmented None (`[outer r, inner r, gap]`), hover_lift 0, text_color `""` |
| `CardLook` (1668-1708) | hover_scale 1.0, shadow None, title_px 14.5, title_weight semibold, subtitle_alpha 1.0, image_zoom 0.06, image_dim 0.28, image_outline 0, play_px 44, play_alpha 0.62, play_hover_accent false, shadow_rest false, lift_px 0, play_ring 0, play_hover_scale 1.0, menu_hover_accent false, play_center false, play_bare false, play_color `""`, play_glyph_color `""`, play_hover_alpha None, play_glyph_px 10 |
| `RowLook` (1710-1780) | height 56, thumb_px 40, radius 8, hover 0.07, current 0.07, current_color `""`, current_bar 0, separator 0, hover_menu false, menu_dots_across false, hover_scale 1.0, hover_border 0, thumb_radius None, image_zoom 0.0, image_dim 0.5, pad 10, byline_alpha 1.0, hover_lift 0 |
| `QueueLook` (1760-1774) | thumb_radius?, radius?, pad?, hover_border?, image_zoom?, image_dim? (override RowLook in the queue, widgets.rs:1642-1649), side_pad 0, current_gap 0 |
| `MenuLook` (1782-1814) | row_px 36, hover 0.12, alpha 1.0, icon_right false, shadow None, row_radius None, pop None (`[scale, secs]`), item_slide 0, separator 0, min_px 260, row_slide 0, dialog_alpha None |
| `SearchLook` (1816-1847) | height 42, max_px 560, color `""`, focus_color `""`, focus_ring 0, drop_radius None, accent_icon false, open_color `""`, attached false, underline false, drop_ring 0, item_radius 8, drop_grow false, drop_alpha None |
| `TopBarLook` (1849-1867) | capsule_px None, capsule [0,0], band None, band_color `""`, band_on_scroll false, logo_color2 `""`, logo_in_bar false, logo_text `""`, logo_color `""` |
| `ToastLook` (1869-1885) | color `""`, alpha 1.0, border [0,0], radius 12, secs 4.1, text_color `""` |
| `ToggleLook` (1887-1900) | size None (→ [44,26]), knob None (→ 20), outline false, on_outline false, off_outline None |
| `VectorIcon` (1743-1758) | view [w,h] (required), origin [0,0], d (SVG path, required), flip false, stroke 0 (0 = filled; >0 = round-capped stroke width in path units) |

#### 7.2.9 Built-in looks, resolved

`ytm-rs` (default, assets/themes/presets/ytm-rs.json:1-27) and `classic` (classic.json:1-27) are identical except: Onii-Sound `accent "cover"`, `background.mode "kawarp"`, `np_dim 0.85`, `app.page_bg "same"`; classic `accent "#ff3048"`, `mode "accent_gradient"`, `page_bg "accent"`. Shared overrides: `background.solid #0c0a0e`, `scrim 0.3`; `lyrics.rem 16`, `opacity_transition.secs 0.195`, `blur_transition.secs 0.35`; `cover.radius 12`, `shadow 0.55`, `shadow_blur 60`; `now_playing.title_align left`, `title_px 28`, `artist_px 17`; `chrome.bar_height 86`, `bar_radius 18`, `bar_margin [14,14]`; `app.sidebar glass`, `bar_alpha 0.55`, `card_radius 8`, `thumb_radius 5`, `panel_radius 14`, `search_radius 21`, `text_dim #b2acba`.

Resolved Onii-Sound tokens (dark): accent = cover accent (fallback `#ff3048`); text `#f2f0f5`, dim `#b2acba`, faint `#827c8c`; bg `#0c0a0e`; surface `#1c1820`; menu `#26222a` @ 1.0; widget radius 18; chip radius 9.9; card 8; thumb 5; panel 14; menu 14 (max(14,12)); menu item/row radius 8 (14-6); `corner(px) = px` (14/14); search 21; row 56/40/8; nav item 42; chip 34; glass ×1.

Other presets (all fields not listed are defaults; `app.font`/`lyrics.font` resolution per 7.3.3):

| id (name) | accent | bg.mode | fonts (app / lyrics) | radii chrome/card/thumb/panel/menu/search | distinctive |
|---|---|---|---|---|---|
| ad-nextgen (AppleTify) | #fa243c | cover_static, #000 | SF Pro Display / same (→Inter) | 16/12/6/16/16/100 | floating bar h58, bare play, nav text, all_bold, glass top_bar/bar/menu/search_drop/title_card |
| apple-music (Apple Music) | #fa586a | kawarp sat 2.0, scale 1.25, layer 0.3 | SF Pro Display | 6/3/2/6/6/6 | all_bold, sidebar solid, segmented chips [6,3,4], icon_right menus 32 px, vector icons (9), song_middle bar h64, track_block, top_songs_cols 2, scrollbar [8,0.2] #45494e |
| apple-music-v3 (Apple Music Refine) | #ff0033 | kawarp | SF Pro Display | 16/3/10/16/16/100 | floating bar h60, bare play, all_bold, liquid-glass surfaces |
| burn | #ffffff | cover_fullbleed | Google Sans Flex | 18/3/2/8/13.92/20 | squircle, ghost chips + ghost play, glyph instrumental, fire sweep_band |
| clarity-theme (Clarity) | #1db954 | cover_static | inter / Figtree | 18/3/2/20/14/8 | floating glass bar h92, glass on 6 surfaces incl. search, vector icons |
| colorful-vocals | #ff0033 | kawarp | inter | stock | per-singer pastel agent_colors |
| darky | #fa586a | kawarp, #000 | SF Pro Display | 18/12/10/24/16/12 | true-black frosted glass (6 surfaces), all_bold, bare play, vector icons (7) |
| dynamic-background | #ffffff | kawarp | Inter | 18/20/8/24/24/12 | page_bg same, tonal chips, glass 5 surfaces |
| eblp (Even Better Lyrics Plus) | #ff0033 | kawarp | inter / Switzer (→Instrument Sans) | stock | turning cover layer |
| expressive | #ff0033 | cover_static | Google Sans Flex | 18/3/2/12/10/8 | Material You Expressive, outlined menus/dialogs |
| fluent | system | kawarp, #202020 | Segoe UI Variable, Segoe UI | 4/8/4/8/8/16 | nav bar, accent chips, text_dim #c5c5c5, glass menu/search_drop, sheet |
| glassy-blur | #ffffff | kawarp, layer 0.8 | inter / SF Pro Display | 18/20/1/24/16/12 | menu_color #0a0a0a alpha 0.25 + glass menu [8,2,1.1], tonal chips r12, page_bg static, hide_scrollbars, bar_alpha 0.2 |
| lucid | #ffffff | kawarp | SF Pro Display | 18/12/8/24/16/12 | all_bold, glass 6 surfaces, bare play |
| lyric-glow | #67d9ff | kawarp, #09090b | SF Pro Display | 18/14/14/10/20/13 | glass 7 surfaces incl. instrumental |
| material3 (Material 3) | #ffb4a9 | cover_static, #1a1110 | Google Sans Flex | 18/20/2/8/—/28 | text_color #f1dedc, text_dim #d8c2bf, morph_loader, ring instrumental |
| minimal | #ffffff | cover_fullbleed | Google Sans Flex | 18/3/2/8/13.92/20 | squircle, fill line, ghost chips/play |
| minimalism-music | #ff0033 | cover_static | SF Pro Display | stock | all_bold, dots instrumental |
| modern-player | #ff0033 | cover_static | Google Sans (→Google Sans Flex) / inter | 18/24/24/8/—/8 | 24 px cover/thumbs |
| opacity-based-karaoke | #ffffff | cover_fullbleed | Google Sans Flex | 18/3/2/8/13.92/20 | squircle, fill word, ghost |
| recover-theme (reCover) | #ff0033 | cover_static | inter | stock | cover.layout lyrics_only, glass title_card |
| spicy-for-ytm (Spicy for YouTube Music) | #ffffff | kawarp sat 3.0, speed 2.5, video_backdrop | SF Pro Display | 18/10/10/8/—/8 | controls.hover_scale 1.08 + spring, heading 26 extra_bold tracking -0.02, cards shadow_rest/play_center bare 24, menu pop [0.94,0.28] slide 4, glass top_bar/tabs/resume |
| spinning-record | #ff0033 | cover_static | inter | stock | cover.shape record, glass toast |
| spotifont | #ff0033 | cover_static | inter / Spotify Mix UI Title (→Figtree) | stock | |
| spotlight | #ff0033 | cover_static | inter | stock | |
| sustain | #ff0033 | kawarp | DM Sans | 18/20/10/8/—/8 | glass top_bar |
| thejosueps-equal-tweaks-id (EqualTweaks) | #ff0033 | cover_static | inter | 18/15/8/10/15/13 | glass on 8 surfaces incl. card_play, switch |
| wolfthee-theme-bytm (Better-YTM) | #ffffff | kawarp, #030303 | inter | 6/6/6/6/6/6 | floating bar h90 (glass bar), nav inverse, sidebar solid, dots instrumental |
| youtube-tv-theme (YouTube TV) | #ff0033 | cover_static | inter | stock | glass top_bar |

(Summary generated from the JSON files; "stock" = 18/3/2/8/—/8; "—" = menu_radius None.)

---

### 7.3 Typography

#### 7.3.1 Bundled files (assets/fonts/)

| File | weight class | units/em | asc / desc (typo, USE_TYPO_METRICS set) | egui line height |
|---|---|---|---|---|
| Inter-Light.ttf | 250 | 2048 | 1984 / -494 | 1.2099 em |
| Inter-Regular.ttf | 400 | 2048 | 1984 / -494 | 1.2099 em |
| Inter-Medium.ttf | 500 | 2048 | 1984 / -494 | 1.2099 em |
| Inter-SemiBold.ttf | 600 | 2048 | 1984 / -494 | 1.2099 em |
| Inter-ExtraBold.ttf | 800 | 2048 | 1984 / -494 | 1.2099 em |
| DMSans-{Regular,Medium,SemiBold,Bold} | 400..700 | 1000 | 992 / -310 | 1.302 em |
| Figtree-{Regular,Medium,SemiBold,ExtraBold} | 400..800 | 1000 | 950 / -250 | 1.200 em |
| GoogleSansFlex-{Regular,Medium,SemiBold,Bold} | 400..700 | 2000 | 1932 / -572 | 1.252 em |
| InstrumentSans-{Regular,Medium,SemiBold} | 400..600 | 1000 | 970 / -250 | 1.220 em |
| lucide.ttf | icons | 1000 | 1000 / 0 | 1.0 em |

(Metrics read from the files; egui row height = (ascent − descent + lineGap)/upem × size, theme.rs:1495-1503.) Inter is subset to Latin+Vietnamese, Greek, Cyrillic (theme.rs:1031-1033); the other four are Latin only (theme.rs:1043-1047). Licences: `LICENSE-*.txt` (OFL 1.1; Lucide ISC).

#### 7.3.2 Weight slots (theme.rs:1034-1077, 1174-1185, 1571-1625)

Each family is installed as six slots `"{key}-{w}"`:

| slot w | `Weight` | inter | dmsans | googlesansflex | figtree | instrumentsans |
|---|---|---|---|---|---|---|
| 0 | Regular | Inter-Regular 400 | Regular | Regular | Regular | Regular |
| 1 | Semibold | Inter-SemiBold 600 | SemiBold | SemiBold | SemiBold | SemiBold |
| 2 | Bold | **Inter-ExtraBold 800** | Bold 700 | Bold 700 | **ExtraBold 800** | **SemiBold 600** |
| 3 | Medium | Inter-Medium 500 | Medium | Medium | Medium | Medium |
| 4 | Light | Inter-Light 250 | Regular | Regular | Regular | Regular |
| 5 | ExtraBold | = slot 2 chain | = slot 2 | = slot 2 | = slot 2 | = slot 2 |

Critical: the app's "bold" is Inter **800**, not 700. Installed (desktop) fonts pick nearest faces to 400/600/750/500/250 and 800 (theme.rs:1342-1364).

Interface families (theme.rs:930-969, 1601-1622): `regular(size)` = Proportional = UI key slot 0; `semibold(size)`; `bold(size)`; `weighted(Weight, size)`; Medium/Light/ExtraBold named families. `all_bold` maps regular/semibold/medium/light to bold (theme.rs:931-933, 946-948, 959-960). `icon_font(size)` = family `icons` = lucide only (theme.rs:967-969, 1546-1547).

Fallback chain per slot: primary → Inter same slot (if primary isn't Inter) → system fallbacks (Segoe UI, Segoe UI Symbol, CJK by UI locale, Nirmala, Leelawadee, Ebrima, Segoe UI Emoji on Windows; Noto/DejaVu on Linux) with per-fallback baseline shift `asc_p - (asc_f + 0.5(h_p - h_f))` → egui's emoji font (theme.rs:1404-1493, 1577-1600). Lyric text lacking glyphs in a non-Inter face is set **entirely** in Inter (`lyric_font_for`, theme.rs:1195-1220).

#### 7.3.3 Font name resolution (presets, user setting)

`font_key(name)` (theme.rs:1084-1092, 1155-1172): effective = user Font setting if non-empty, else the theme's name. Then (case-insensitive, spaces removed): `dmsans` → DM Sans; `googlesansflex|googlesans` → Google Sans Flex; `figtree|spotifymixuititle|spotifymix|circular` → Figtree; `switzer|instrumentsans` → Instrument Sans; an installed system font matching the name → that; else **Inter**. Comma lists ("Segoe UI Variable, Segoe UI") are tried in order (theme.rs:1397). `BUNDLED_FONTS` shown in settings: Inter, DM Sans, Figtree, Google Sans Flex, Instrument Sans (theme.rs:1080).

On Android, `SF Pro Display`, `Segoe UI Variable` and installed-font picks do not exist → resolve to Inter exactly as the desktop does when not installed.

#### 7.3.4 Text style table

egui named styles (theme.rs:1736-1739): **Body** `regular(14)`, **Button** `semibold(14)`, **Heading** `bold(22)`, **Small** `regular(12)`. egui defaults for Monospace untouched (Inter fallbacks appended, theme.rs:1593-1597).

Most-used explicit sizes across `src/ui` (count of call sites): regular 14 (44), regular 13 (41), regular 12.5 (36), semibold 13 (20), regular 12 (20), semibold 14 (16), semibold 15 (13), regular 13.5 (13), semibold 14.5 (12), semibold 13.5 (12), semibold 12 (12), bold 22 (7), semibold 12.5 (6), regular 15 (6), bold 24 (6), bold 17 (6), bold 11.5 (5); rarer: bold 58/40/34/32/30/28/26/21/20/19, semibold 26/20/17/16/11.5/11, regular 16/14.5/11.5/11/10.5/10.

Semantic roles (widgets + presets):

| Role | Font | Size | Colour | Source |
|---|---|---|---|---|
| Section heading | weighted(heading_weight=bold) | heading_px 24 | text | widgets.rs:2044 |
| Section strapline | semibold, UPPERCASE | 12 | text_dim × strap_alpha | widgets.rs:2042 |
| Album/playlist header title | header_title_weight bold | header_title_px 40 | | preset.rs:1446, 1951 |
| Card title (≤2 lines, "…") | weighted(card_look.title_weight=semibold) | card_look.title_px 14.5 | text | widgets.rs:936 |
| Card subtitle | regular | 13 | text_dim × subtitle_alpha | widgets.rs:946 |
| Song row title | semibold | 14.5 | text / accent if playing / dim if disliked | widgets.rs:1786 |
| Song row byline | regular | 13 | text_dim × byline_alpha | widgets.rs:1790 |
| Song row album / plays | regular | 13.5 | text_dim | widgets.rs:1793-1798 |
| Song row index | regular | 14 | text_dim | widgets.rs:1717 |
| Song row duration | regular | 13 (tabular if theme) | text_dim | widgets.rs:1871 |
| Pill / button label | semibold | 14 | | widgets.rs:579 |
| Chip label | weighted(chip_look.weight=semibold) | 13.5 | | widgets.rs:647 |
| Menu row label | regular | 14 | text | widgets.rs:1235 |
| Menu row "↗" arrow | semibold | 17 | text_dim/text | widgets.rs:1233 |
| Settings row title / description | semibold 14.5 / regular 12.5 (≤3 lines) | | text / text_dim | pages.rs:4872-4874 |
| Dropdown value / option | regular 14 (semibold when selected) | | | pages.rs:4714, 4749 |
| Slider value / ends | semibold 13 / regular 12 | | text / text_dim | pages.rs:4967-4983 |
| Keycap | semibold | 12.5 | | pages.rs:5025-5034 |
| Now playing title / artist | NP title_weight bold / regular | 24 / 16 (Onii-Sound 28 / 17) | | preset.rs:1074 |
| Player bar title / byline | bar_title_weight semibold / regular | 15 / 13.5 | | preset.rs:1272-1275 |

Letter spacing: 0 everywhere except section headings (`heading_tracking_em × heading_px`, widgets.rs:2044) and lyrics (`letter_spacing_em`). Line height: font-intrinsic (7.3.1); `selectable_labels = false` (theme.rs:1741). Text truncation: single line with "…" (`galley`, widgets.rs:37-60; RTL handled via `bidi`); wrapped with `max_rows` and "…" (`galley_wrapped`, widgets.rs:122-159); elided text gets a hover tooltip with the full text if `color.a >= 16` (widgets.rs:247-258). `faded_text_at` fades the cut end over `fade` px instead of "…" (widgets.rs:81-119). Tabular digits emulated by centring each digit in the widest digit's cell (`time_galley`, widgets.rs:1903-1935) → RN `fontVariant: ['tabular-nums']` (Inter supports tnum).

Explicit badge (widgets.rs:280-354): rounded square after the title, side = `round(font.size × 0.8 × ppp)` physical px (min 9), gap `round(side × 0.4)`, corner `0.24 × side`, an "E" cut out (x 0.34..0.68, y 0.22..0.78, stroke 0.12, middle arm to 0.63), tinted with the title colour → RN: a small Skia path or SVG with a knock-out E.

#### 7.3.5 Zoom

Settings › Appearance › Zoom = egui `zoom_factor`, steps `[0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0]` (pages.rs:3302-3323), also Ctrl +/−; persisted as egui option (ui/mod.rs:2513, 2556). It scales **everything** uniformly (points × zoom × DPI), text included; there is no separate text scale. RN: treat 1 pt = 1 dp; optionally offer a global `uiScale` (same steps) multiplied into every token, and respect Android `fontScale` only for text if desired (desktop has no equivalent — default `allowFontScaling={false}` for pixel parity).

#### 7.3.6 Icons

Lucide icon font `assets/fonts/lucide.ttf`, subset; 60 glyphs in cmap; `y_offset_factor 0`; family `icons` (theme.rs:971, 1041, 1546-1547). Drawn by `icon_at(center, glyph, size, color)` (widgets.rs:414-432): centred on the **ink bounds** (mesh bounds), not the em box; `PLAY` is nudged right by `0.083 × size` to centre its centroid. `HEART` is never drawn from the font: a parametric heart path (`vector::heart`, outline + fill 0..1). Theme vector icons replace glyphs by name (`vector::name_of`, vector.rs:417-429): HOUSE→home, COMPASS→explore, LIBRARY→library, SKIP_BACK→previous, SKIP_FORWARD→next, LIST_MUSIC→up_next, MIC_VOCAL→lyrics (plus `song`, `video` used by the NP switch), painted at `size × 1.1`. Some extra icons are SVG path data in `vector.rs` (PENCIL, WIFI_OFF, SLIDERS_HORIZONTAL, dislike).

`theme::icon` constants (theme.rs:972-1029):

| Const | CP | Const | CP | Const | CP |
|---|---|---|---|---|---|
| HOUSE | U+E0F5 | VOLUME_X | U+E1AC | CHECK | U+E06C |
| COMPASS | U+E09B | HEART | U+E0F2 | CIRCLE_USER | U+E461 |
| LIBRARY | U+E100 | THUMBS_DOWN | U+E189 | EXPAND | U+E21A |
| SEARCH | U+E151 | LIST_MUSIC | U+E2E0 | SHRINK | U+E220 |
| CHEVRON_LEFT | U+E06E | MONITOR_SPEAKER | U+E210 | UPLOAD | U+E19E |
| CHEVRON_RIGHT | U+E06F | AIRPLAY | U+E039 | USERS | U+E1A4 |
| CHEVRON_UP | U+E070 | CAST | U+E06A | COPY | U+E09E |
| CHEVRON_DOWN | U+E06D | MIC_VOCAL | U+E349 | LINK | U+E102 |
| PLAY | U+E13C | X | U+E1B2 | CROWN | U+E1D6 |
| PAUSE | U+E12E | HISTORY | U+E1F5 | HEADPHONES | U+E0F1 |
| SKIP_BACK | U+E15F | TRASH_2 | U+E18E | DOWNLOAD | U+E0B2 |
| SKIP_FORWARD | U+E160 | ELLIPSIS_VERTICAL | U+E0B7 | FOLDER_OPEN | U+E247 |
| SHUFFLE | U+E15E | LIST_PLUS | U+E23F | PIN | U+E259 |
| REPEAT | U+E146 | LIST_MINUS | U+E23E | PIN_OFF | U+E2B6 |
| REPEAT_1 | U+E1FD | LIST_CHECKS | U+E1D0 | PICTURE_IN_PICTURE | U+E3AF |
| VOLUME_2 | U+E1AB | RADIO | U+E142 | MAXIMIZE_2 | U+E113 |
| VOLUME_1 | U+E1AA | DISC_3 | U+E494 | SETTINGS | U+E154 |
| USER | U+E19F | LOG_OUT | U+E10E | MUSIC | U+E122 |
| SPARKLES | U+E412 | | | | |

Also `THUMBS_UP = U+E18A` (ui/comments.rs:20). Present in the font but not named in code: U+E10A, U+E11B, U+E13D, U+E2E2. RN: load `lucide.ttf` with expo-font as family `lucide` and render `<Text style={{fontFamily:'lucide'}}>{''}</Text>`, or better draw with Skia (`matchFont`/`Glyphs`) to get ink-bounds centring; do **not** swap for `lucide-react-native` (different geometry/stroke rendering vs. the font).

---

### 7.4 Shared widgets (src/ui/widgets.rs + shared settings controls)

Legend: `h` = hover progress (0..1) via `anim_bool(id, hovered, secs)`; `s` = selected progress; durations are written secs (7.5.1). Unless noted, colours are from 7.1.

#### 7.4.1 Icon button `icon_button` / `icon_button_turning` (widgets.rs:513-544)
- Box: `d = size + 16` square; click target = box. Tooltip = name.
- Hover halo: circle r = `d/2 × grow`, fill `glass(0.10 × h)`; outline 1 px `glass(max(ghost_outline, hover_border) × h)` if > 0. `h` 0.15 s.
- Press: circle `glass(press_fill)` while pressed (if > 0); glyph size × `press_scale` (0.9) while pressed, else × `1 + (hover_scale−1)·h`.
- Glyph colour: `active` → `text()`; else `lerp(text_dim × clamp(idle_alpha,0.5,1), text, h)`.
- Turning variant (`controls.arrow_hover [scale, deg]`): `turned` anim 0.3 s; grow = 1+(scale−1)·t, rotate deg·t (`icon_turned`, widgets.rs:547-554).
- Focus ring (7.4.16) radius d/2.

#### 7.4.2 Pill button `pill` / `pill_button` (widgets.rs:563-625)
- Height 38, radius 19 (full pill). Width = text + 36 (+24 if icon) (`pill_width`, 568-571); unlabelled = 38 square.
- Content: icon 17 at x = left+18+8 (centre), then label (semibold 14) at left+18 (+24 with icon), vertically centred.
- Fills: secondary `glass(button_fill 0.10 + button_hover 0.08 × h)`, fg `text()`. Primary dark: `lerp(gray 240, white, h)`, fg gray 12. Primary light: `lerp(text(), black, h)`, fg white. `accent_primary`: `lerp(accent, white, 0.12h)`, fg `on_fill(accent)`.
- Press: rect shrinks by `(1 − press_scale) × 10` = 1 pt per side; `press_fill` overlay on non-primary.
- Outline: 1 px inside `glass(ghost_outline + hover_border × h)` (non-primary). Shadow `controls.shadow [y, blur, a]` via soft_shadow radius 19.
- `more_pill` (628-636): 38 circle, `glass(0.10 + 0.08h)` (h includes menu open), ELLIPSIS_VERTICAL 18 `text()`.

#### 7.4.3 Chip `chip` / `chip_at_least` (widgets.rs:639-696); `default_chip` (700-714)
- Height `chip_look.height` 34; width `max(text + 28, min_width)`; label `weighted(weight, 13.5)` centred; selected weight `selected_weight ?? weight`.
- Radius `chip_radius ?? clamp(chrome.radius × 0.55, 4, 17)`; segmented → inner radius.
- Off fill `glass(fill ?? rest + (hover ?? more) × h)` with rest/more = Pill/Accent/Tonal 0.09/0.06, Outline 0/0.04, Ghost 0.1/0.05.
- On (selected) by style: Pill → fill `text()`, fg `on_text()`; Accent → accent / `on_fill(accent)`; Tonal → `glass(0.2)` / accent; Ghost → `glass(0.2)` / text. Theme `selected_fill`@`selected_alpha` / `selected_text` override (dark only).
- Fill = `lerp(off, on, s)`; fg = `lerp(off_fg, on_fg, s)`. `h` 0.15 s, `s` 0.2 s.
- Strokes: `border` 1 px `glass(border)`; Outline style 1 px `glass(0.3 × (1−s))`; Ghost 1 px `glass(0.2)`.
- Press: scale to `press_chips` around centre; hover lift `−hover_lift × h` px.
- `default_chip`: always Onii-Sound look, dark: radius 9.9, off white @ (0.09+0.06h), on `TEXT` with fg gray 15.

#### 7.4.4 Card `card` (widgets.rs:869-965)
- Size `width × (width + 58)`; image square `width` at top, radius `card_radius` (≤ width/2) or circle if `c.round` (artists).
- Hover `h` 0.22 s via `pointer_on`. Image rect scaled `1 + (hover_scale−1)h` × `press_cards` (pressed), lifted `lift_px × h`.
- Shadow `card_look.shadow [y, blur, a]` alpha × h (or full if `shadow_rest`). Card bg `glass(card_fill)`, outline `glass(card_stroke)`.
- Image: `paint_cover` with zoom `1 + image_zoom(0.06) × h × hover_k` (UV crop zoom, stays in rounded corners); dim overlay `shade(image_dim 0.28 × h)` (not on round); image outline `glass(image_outline)`; download veil (7.4.12).
- Play button (shows when h > 0.01, always on the active item): centre = image centre (`play_center`) or `right_bottom + (−30, −30 + 8(1−h))` (rises 8 pt). Diameter `max(play_px 44, 32)`; radius `(d/2 + 2·ph) × (1 + (play_hover_scale−1)·ph)`; ph = button hover 0.12 s. Disc fill `shade(lerp(play_alpha 0.62, play_hover_alpha, ph) × h)` or `play_color`; turns accent on hover if `play_hover_accent`. Optional ring 1 px white @ play_ring×h; optional frost `glass.card_play` (size + 4ph, radius 999). Glyph = play triangle or pause bars, r = `play_glyph_px 10`, white × h.
- Title: up to 2 lines at `img.bottom + 10`. Subtitle (linked artists) at `img.bottom + 14 + title_h`, width `width − 36` (− 18 if downloaded mark). ⋮ button 30×30 centred at `(right − 16, sub_y + 8)`.
- Right-click = same menu.

#### 7.4.5 Song row `track_row` (widgets.rs:1640-1890)
- Height `row_look.height` 56 (+ `item_spacing.y` 6 between rows: `row_height`, 1605-1607); virtualised (`visible_rows`, 1612-1637).
- Hover `h` 0.15 s; scale `1 + (hover_scale−1)h` × `press_rows`; lift `hover_lift × h`.
- Background: current `glass(current 0.07 + 0.05h)` (or `current_color` @ that alpha); hovered `glass(hover 0.07 × h)`; radius `row_look.radius` 8 (squircle if theme); outline `glass(max(ghost_outline, hover_border) × h)`; current bar `current_bar` px accent at left; separators `glass(separator)`; selected (multi-select) accent @ 0.14; pick mode outline 1.5 px accent × p (0.12 s).
- Layout: x = left + pad(10). Checkbox (select mode) at x+10, then x += 30. Index slot 24×24 at x+12 (equalizer when current, play triangle r6 on hover > 0.5, else number regular 14 dim), x += 36. Else thumb `thumb_px` 40 at x, radius `row_look.thumb_radius ?? thumb_radius()`; current → `shade(0.45)` + white equalizer inset 10; hover → `shade(image_dim 0.5 × h)` + white play triangle r7 × h; x += thumb + 14.
- Right edge: `right = rect.right − 41 − pad`; duration (52 wide) right-aligned at `right`; rating slot 28 (heart 14 / dislike, in 26 slot); ⋮ 30×30 at `rect.right − 20`; queue × (28 circle, hover `glass(0.16)`, X 15).
- Columns when `avail > 520`: album+plays → title 45%, album at 50%, plays at 82%; album only → title 55%, album 60%; plays only → title 78%, plays 82%.
- Title y = `cy − 18` (with subtitle) or `cy − 9`; subtitle y = `cy + 2`. Disliked rows: opacity 0.58 and thumbnail `panel(0.42)` overlay.

#### 7.4.6 Menus (widgets.rs:1094-1239, theme.rs:97-129, 717-744)
- Frame: `egui::Frame::popup` with fill `menu_fill()`, inner margin `MENU_INSET = 6`, radius `menu_radius()`, shadow `popup_shadow`, stroke `window_stroke`.
- `menu_body`: width `menu_look.min_px` 260, row gap 2.
- Row (`menu_row`): height `max(row_px 36, 26)`; hover fill `glass(menu_look.hover 0.12)` radius `menu_row_radius()` = `row_radius ?? menu_radius − 6`; icon 16 at left+19 (or right−19 if `icon_right`), label regular 14 `text()` at left+40 (left+12 if icon_right); icon colour `text_dim` → `text` on hover (instant, no fade); missing glyph → "↗" semibold 17 when an action; separators `glass(separator)` between rows.
- Opening motion (theme): `menu_look.pop [from, secs]` scale from `from` to 1, ease_out over `secs / anim_speed`; `item_slide` px rows slide in over 0.2 s/anim_speed; `row_slide` px on hover (0.12 s).
- Divider: 5 space, 1 px line inset 8 each side `glass_panel(0.08)`, 5 space (1186-1191).
- Icon-row variant `song_action_icons`: 5 cells 36 tall, gap 2 (1309-1372).
- Frost behind menus/dialogs: `glass.menu` / `glass.dialog` (1094-1149); `dialog_bottom_line`: 1 px `glass(max(menu_border, 0.2))`.
- ⋮ `more_button` (1076-1092): hover rect radius `corner(7)` `glass(0.16)`; ELLIPSIS_VERTICAL 18 or 3 dots (±5.5 px, r 1.7) if `menu_dots_across`; colour `text_dim` → `text`/accent on hover.
- Dropdown (pages.rs:4708-4718): 36 tall, radius `corner(10)`, `glass(0.08 + 0.05h)` (0.12 s), value regular 14 at left+14, chevron 15 at right−18. Option row (pages.rs:4743-4760): 34 tall, radius `menu_item_radius()`, `glass(0.05·selected + 0.08h)`, check 15 at right−16. Scrolling dropdown list scrollbar width 6 (pages.rs:4720-4735).

#### 7.4.7 Shelf header and horizontal shelf (widgets.rs:2029-2268)
- 26 space above; optional 40 circular avatar (`glass(0.1)` placeholder) + 4 gap; strap + title stack; arrows right-aligned (icon_button_turning size 18 → 34 box), disabled one dimmed by egui, both invisible (space kept) when neither applies; 12 space below.
- `h_scroll`: only whole items visible; paging to aligned page starts; glide `animate_value_with_time(0.35 × speed())`; drag lock 6 pt, coast = velocity × 0.3 clamped ±2000; scrollbar hidden.

#### 7.4.8 Skeleton & shimmer (widgets.rs:2270-2397)
- Base blocks `glass_panel(0.06)`; band: width 240 (±120), `glass_panel(0.04)`, `phase = (t × 0.8 mod 1.6) − 0.3`, `x = left + (width + 400) × phase − 200` → one sweep every **2.0 s**; repaint every 66 ms (15 fps).
- `skeleton_rows`: per row thumb 40 at (left+10, cy−20) radius `thumb_radius()`; bar 1 at (left+64, cy−13) size `(min(0.3w, 260), 11)` r4; bar 2 at (left+64, cy+4) `(min(0.18w,160), 9)` r4.
- `skeleton` page: per shelf 26 space, title block 220×26 r6, 14 space, 8 cards: image `card` square r8, line `(0.8·card, 12)` at +12, line `(0.5·card, 10)` at +32, r4; card slot height `card + 50`.

#### 7.4.9 Remote images / covers (widgets.rs:716-865, 2280-2350)
- Placeholder under every cover: `glass_panel(0.07)` with the cover radius; no thumbnail → MUSIC glyph at 30% of width `text_faint()`.
- Pending: shimmer band; ready: fade-in `0.22 / anim_speed` s with ease_out on tint alpha (only for images seen loading); failed: placeholder remains.
- Rounded via image `corner_radius(radius as u8)` (integer-truncated); squircle (`app.squircle` and radius ≥ 6) via textured fan with 0.7 px feather (2325-2350).
- Fetch size: requested px = drawn width × ppp rounded up to `[60,120,180,240,360,544,720,960,1200]` (719-722); thumbnail chosen = smallest with width ≥ min(px,544) else largest (`pick_thumb`, model.rs:82-84); Google CDN URLs rewritten `=w{px}-h{px}[-p]-l90-rj` (model.rs:118-129); square crop via `square_uv` (model.rs:13-26); YouTube video thumbs upgraded to 720p when needed (widgets.rs:779-787). `steady_url` keeps the previous size visible while a new one loads (728-740).
- `paint_disc` (spinning record): textured fan, n = clamp(r·ppp·0.75, 96, 480) sides, 1 px feathered edge (833-865).
- `paint_cover_fill`: cover cropped to rect aspect, for backdrops (811-821).
- Cache (images.rs:15-25, 207-212): memory bytes 32 MB; disk cache files ≤ 256 KB, trimmed to 64 MB LRU at launch; ≤ 8 concurrent downloads; failed retried after 30 s; textures 64 MB budget, textures ≥ 1 MB dropped after 30 s unused. Downloaded songs: `song-cover://{id}` from the file.
- RN: `expo-image` with `cachePolicy="memory-disk"`, `transition={{duration: 143, effect:'cross-dissolve'}}` (0.22 s × 0.65), `contentFit="cover"`, borderRadius; same URL rewriting and size steps in JS; Skia shimmer or Reanimated `LinearGradient` band for pending.

#### 7.4.10 Glyph helpers
- `play_triangle(center, r)`: points `(−0.6r + r/15, −r)`, `(r + r/15, 0)`, `(−0.6r + r/15, r)` (widgets.rs:1518-1525).
- `pause_bars` / `play_pause_glyph`: two bars at ±0.45 r, size `(0.42 r, 1.7 r)`, radius 1.5 (or 0.1 r) (1505-1532).
- `equalizer(rect)`: 3 bars, `bar_w = max(0.22·w, 2)`, gap `0.75·bar_w`, radius bar_w/2; heights `rest [0.35,0.6,0.45]` lerped to `0.3 + 0.7·wave` by `on` (0.35 s); `wave = 0.5 + 0.3 sin(t·a + off) + 0.2 sin(t·b + 1.7·off)` with (a,b,off) = (4.1,2.3,0), (3.3,5.2,1.9), (4.7,2.9,3.7) (1537-1564).
- `download_mark`: accent circle r 6.5 at x+6.5, arrow stroke 1.4 in `on_fill(accent)`; reserved width 18 (974-987).
- `heart`: parametric outline + fill (436-441).

#### 7.4.11 Checkbox (widgets.rs:1964-2023)
Round, 20 px (r 10). `t` on 0.3 s linear, hover 0.12 s, press 0.08 s. `fill = ease_out(t/0.6)`, `tick = ease_out((t−0.3)/0.7)`; pop `r × (1 + 0.14 sin(πt) − 0.1·press)`. Off: `glass(0.06·h·(1−fill))` + ring 1.5 px at r−0.75 `lerp(text_dim, text, h)` × (1−fill). On: accent fill; tick polyline (−4,0.3)→(−1.3,3)→(4,−3) × r/10, width 2.2·r/10, round caps, ink gray 20 if luma(accent) > 160 else white, drawn progressively. `check()` label: Body font, gap 10, min height 22, colour `lerp(text_dim, text, h)`.

#### 7.4.12 Download veil (widgets.rs:992-1020)
Whole cover `shade(0.62 × on)` (on 0.35 s); once fully dark, the dark region recedes from the bottom with progress (anim 0.5 s); fades out when done.

#### 7.4.13 Toggle (pages.rs:4912-4949)
Size `toggle_look.size ?? [44, 26]`, radius h/2. `t` 0.16 s, `h` 0.12 s. Off track `glass(0.16 + 0.06h)` (transparent if `outline`, then 1.5 px `text_dim` ring or `off_outline [px, a]`); on track accent (`lerp(off, accent, t)`); `on_outline`: black fill + 2 px white ring. Knob diameter `knob ?? 20` travels from left+h/2 to right−h/2; shadow same circle offset (0,1) `shade(0.25)`; knob white (gray 24 if accent r+g+b > 620; `text_dim` while off in outline style). Disabled: alpha 0.4.

#### 7.4.14 Slider (pages.rs:4988-5022)
Hit box `width × 26`; track `(width − 16) × 4`, radius 2, `glass(0.15)`; fill from `fill_from ?? lo` to knob in accent; knob r `7 + h` white with `shade(0.25)` shadow at +1 y; hover 0.12 s (hover or drag); value snaps to step; double-click returns to `home`. Step slider row: value semibold 13 in 40 wide box, 6 gap, hi label regular 12 dim, track clamp(60..170) wide, lo label (pages.rs:4953-4983).

Settings row (pages.rs:4851-4897): control column 210 (or wider), gap 20, min height 58, padding (text_h + 26); disabled row alpha 0.45. Divider 1 px `glass_panel(0.07)` (pages.rs:4899-4909). Keycap (pages.rs:5025-5034): 26 tall, width text+18 (≥30), radius `corner(7)`, `glass(0.08)` + 1 px `glass(0.12)` + 2 px bottom `shade(0.25)` lip.

#### 7.4.15 Colour picker (colorpick.rs)
Swatch: 30×30 hit, circle r11 = colour, ring r14 1.5 px `glass(0.18 + 0.27h)` (0.12 s) (13-21). Popup width 216, item spacing 0: SV square 216×150 (saturation →, value ↓; 48×48 texture), 12 gap, hue bar 216×14 (192×1 texture), 12 gap, hex field 216×36 radius `menu_item_radius()` `glass(0.08)` regular 14 inset (12,4) (23-82). Knobs: ring r9.5 1 px black@90/255, disc r8 colour with 2 px white stroke, clamped 4 px inside (86-91). HSV maths (109-132).

#### 7.4.16 Focus ring, loader, tooltips, scroll areas
- Focus ring (widgets.rs:470-482): only if `controls.focus`: stroke `px` (2) `paint(color)` around `rect.expand(px + inner_px)`, radius + px + inner; optional inner black ring `inner_px`. Themes without: egui default; time toggle draws 1 px outline (1949-1951).
- Loader (444-467): egui spinner (egui default size `interact_size.y`), or `morph_loader`: 64-point blob r = 0.46·size, lobes cycle 3→5→8→12 every 1/0.8 s, ease_in_out, wobble 0.14, rotation t·0.5, accent, 30 fps.
- Tooltips: egui `on_hover_text`; frame = `Frame::popup` → `window_fill` (= `surface_fill()`), menu radius, popup shadow; `side_tip` aligns right (25-33). Android: long-press tooltips (`accessibilityHint` + optional toast).
- Scroll areas (theme.rs:1716-1734): egui `ScrollStyle::floating()` (overlay bars), edge fade strength 0, no rubber band (except macOS), `hide_scrollbars` → 0 opacity, `scrollbar [w,a]`. Android: native overscroll off (`overScrollMode="never"`) to mirror "stops at its ends" (#190), thin overlay scrollbar or none.
- Spacing (theme.rs:1713-1715): `item_spacing (8, 6)`, `button_padding (14, 7)`, `menu_margin 6`.

#### 7.4.17 Glass / frosted panels (shader.rs:570-930; preset `app.glass`)
- Each surface (top_bar, bar, menu, search_drop, toast, dialog, card_play, title_card, tabs, switch, resume, instrumental, search) may have `[blur, saturation, contrast]`. Without one the surface is a plain tint (its own fill colour/alpha).
- Implementation: capture of the frame behind the rect (with padding `2.5σ + 2^(n+1)`), **dual-Kawase** blur: σ = blur × pixels_per_point; levels n = clamp(ceil(log2(σ/1.5)), 1, 5) of halving textures; offset clamp(σ / (1.5·2^(n−1)), 0.6, 2); down filter = (4·c + 4 diagonals)/8; up filter = 8 taps weighted (1,2,1,2,1,2,1,2)/12. Show pass: `c = mix(gray, c, saturation)`; `c = clamp((c−0.5)·contrast + 0.5)`; `c *= brightness`; alpha = SDF rounded-rect AA × opacity; optional bottom `fade` and side `feather` smoothsteps (shader.rs:572-655, 786-930).
- Only OpenGL and Settings "glass" on (`glass_ready`); otherwise panels keep tint and menus clamp to ≥ 0.85 opacity (theme.rs:107, shader.rs:712-714).
- `chrome.glass` multiplies the white/black tint alphas (7.1.2).
- Window material (backdrop.rs): Windows 11 Mica / Mica Alt / Acrylic via `DWMWA_SYSTEMBACKDROP_TYPE`, OpenGL + transparent window, saved in `data_dir/backdrop`; desktop-only → **drop on Android**.

#### 7.4.18 Shadows
- `soft_shadow(rect, radius, blur, alpha)` = egui `Shadow{offset [0, blur·0.35], blur, spread 0, black@alpha}`; `soft_shadow_placed` offset 0 (widgets.rs:1430-1465). egui shadow blur ≈ CSS box-shadow blur → RN Skia `Shadow dx=0 dy=0.35·blur blur=blur/2` (Skia sigma ≈ CSS blur/2) or Android `elevation` (not exact; prefer Skia).
- `disc_shadow(center, r, blur, alpha)`: 8 rings × 120 steps from r−4 to r+blur, alpha × (1−t)² (1440-1460).
- Popup shadow [0,8] blur 28 (7.1.3).

#### 7.4.19 Corner tokens summary

| Token | Formula | Onii-Sound value | file:line |
|---|---|---|---|
| widget (egui) | chrome.radius clamp 2..28 | 18 | theme.rs:1765 |
| chip | chip_radius ?? clamp(chrome.radius·0.55, 4, 17) | 9.9 | widgets.rs:655 |
| pill | fixed 19 (height 38) | 19 | widgets.rs:599 |
| card art | card_radius clamp 0..40 | 8 | theme.rs:703 |
| thumb | thumb_radius clamp 0..20 | 5 | theme.rs:708 |
| panel/window | panel_radius clamp 0..32 | 14 | theme.rs:713 |
| menu/dialog/tooltip | menu_radius ?? max(panel_radius,12), clamp 0..32 | 14 | theme.rs:722 |
| menu item | menu_radius − 6 | 8 | theme.rs:729 |
| menu row hover | row_radius ?? menu item | 8 | theme.rs:734 |
| fixed corners | `corner(px) = round(px · menu_radius / 14)` clamp 0..32 | px | theme.rs:740-744 |
| song row | row_look.radius | 8 | preset.rs:1778 |
| search | search_radius | 21 | ytm-rs.json:24 |
| toast | toast_look.radius | 12 | preset.rs:1883 |
| input | input.radius (when set) | — | theme.rs:1787 |

---

### 7.5 Motion

#### 7.5.1 Duration formula (theme.rs:813-926)
- `SPEED = 0.65` (all UI transitions run at 65% of written time); `anim_speed` = user Animation speed 1..4 step 0.25, or Off = 1000; `speed() = 0.65 / anim_speed`.
- `FADE = clamp(app.ui_fade_secs / 0.18, 0.3, 3)` (1.0 when unset).
- `anim / anim_bool / anim_bool_linear / anim_bool_soft`: real secs = written × `speed()` × `FADE`.
- `anim_bool_song` / `anim_song` (lyric-timed): written × 0.65 × FADE (ignore user speed).
- `anim_bool_timed` (theme-set length): written × speed() (ignores FADE).
- `secs(written)` (hand-timed: toasts, menu pop, image fade): written / anim_speed.
- egui internal `animation_time = 0.18 × speed() × FADE` (= 0.117 s default); scroll animation duration / anim_speed, points_per_second × anim_speed (theme.rs:874-879).
- Off: everything completes on its first frame (`anim_off`).

Easing: `ease_out(t) = 1 − (1−t)³`; `ease_in_out` cubic; `anim_bool` progress is linear in time then eased: `controls.spring` → `ease_back` (`c = 1.70158`, overshoot), else `ease_out` (theme.rs:815-926). `anim_bool_linear` = no easing; `anim_bool_soft` = ease_in_out.

#### 7.5.2 Constants table (written secs)

| Interaction | secs | file:line |
|---|---|---|
| icon button / pill / more pill / chip / row / theme card hover | 0.15 | widgets.rs:522, 585, 632, 650, 1667; pages.rs theme_card |
| chip selected | 0.20 | widgets.rs:651 |
| card hover | 0.22 | widgets.rs:878 |
| card play-button hover | 0.12 | widgets.rs:916 |
| icon turn (arrows) | 0.30 | widgets.rs:524 |
| menu row slide on hover | 0.12 | widgets.rs:1222 |
| menu item slide-in | 0.2 (secs()) | widgets.rs:1108, 1218 |
| checkbox on / hover / press | 0.3 linear / 0.12 / 0.08 | widgets.rs:1968-1970 |
| check label hover | 0.12 | widgets.rs:2020 |
| toggle on / hover | 0.16 / 0.12 | pages.rs:4923-4924 |
| slider, dropdown, option row, colour swatch hover | 0.12 | pages.rs:4712, 4746, 5012; colorpick.rs:17 |
| equalizer on | 0.35 | widgets.rs:1539 |
| download veil on / progress | 0.35 / 0.5 | widgets.rs:999, 1006 |
| shelf page glide | 0.35 × speed() | widgets.rs:2181 |
| image fade-in | 0.22 / anim_speed | widgets.rs:2288 |
| shimmer period | 2.0 s, 15 fps | widgets.rs:2271-2278 |
| morph loader | 1.25 s per shape, 30 fps | widgets.rs:455, 466 |
| shelf vertical fling | secs(0.6) | widgets.rs:2261 |
| default press scale (icons) | 0.9 | preset.rs:1590 |
| default play hover scale | 1.05 | preset.rs:1590 |

RN mapping: `withTiming(target, {duration: written*1000*0.65*fade/animSpeed, easing: spring ? Easing.back(1.70158) : Easing.out(Easing.cubic)})`; keep one `useMotion()` hook that computes the factor from the active preset + user speed. Reversals in egui continue linearly from the current progress, which `withTiming` from the current shared value reproduces.

#### 7.5.3 Opacity levels (state → alpha), defaults

| State | Value |
|---|---|
| egui widget idle / hover / pressed / open | glass 0.08 / 0.14 / 0.20 / 0.14 |
| icon button hover halo | glass 0.10 |
| pill secondary rest / +hover | glass 0.10 / +0.08 |
| chip rest / +hover / selected (tonal, ghost) | glass 0.09 / +0.06 / 0.20 |
| menu row hover | glass 0.12 |
| ⋮ hover, queue × hover | glass 0.16 |
| song row hover / current / current+hover | glass 0.07 / 0.07 / 0.12 |
| selected row (multi-select) | accent 0.14 |
| card image dim on hover | shade 0.28; row thumb 0.5; playing thumb 0.45 |
| card play disc | shade 0.62 |
| download veil | shade 0.62 |
| cover placeholder / skeleton / shimmer band | glass_panel 0.07 / 0.06 / 0.04 |
| divider (menu / settings) | glass_panel 0.08 / 0.07 |
| toggle off / +hover | glass 0.16 / +0.06 |
| slider track | glass 0.15 |
| dropdown rest / +hover | glass 0.08 / +0.05 |
| disabled settings row / toggle | ×0.45 / ×0.4 |
| disliked row | ×0.58 |
| idle icon minimum | 0.5 (idle_alpha clamp) |
| text tooltip only when text alpha ≥ 16/255 | |

---

### 7.6 React Native mapping proposal

#### 7.6.1 Token object

```ts
// theme/tokens.ts — computed from (preset, mode, accent, userSettings); recompute on change.
export const BASE = {
  dark:  { bg:'#0c0a0e', text:'#f2f0f5', textDim:'#b2acba', textFaint:'#827c8c', surface:'#1c1820', menu:'#26222a', onText:'#0f0f0f' },
  light: { bg:'#f6f4f8', text:'#16141a', textDim:'#56525e', textFaint:'#7c7684', surface:'#fcfbfd', menu:'#ffffff', onText:'#ffffff' },
  red: '#ff3048',
};
export type Tokens = {
  mode: 'dark'|'light';
  color: { bg; text; textDim; textFaint; onText; surface; menu; menuSolid; accent; onAccent };
  glass(a:number): string;        // white|black @ min(a*max(chrome.glass,1),1)
  glassPanel(a:number): string;   // white|black @ min(a*chrome.glass,1)
  panel(a:number): string;        // dark: black@a, light: white@a
  shade(a:number): string;        // black@a
  radius: { widget; chip; pill:19; card; thumb; panel; menu; menuItem; menuRow; search; row; toast; corner(px):number };
  size: { row; rowThumb; rowPad; chipH; navItemH; menuRow; menuMinW; pillH:38; searchH; barH };
  type: { body:{f:'regular',s:14}; button:{f:'semibold',s:14}; heading:{f:'bold',s:22}; small:{f:'regular',s:12};
          sectionTitle:{f:heading_weight,s:heading_px,tracking}; cardTitle; rowTitle:{f:'semibold',s:14.5}; rowSub:{f:'regular',s:13} };
  fontFamily(weight:'regular'|'medium'|'semibold'|'bold'|'light'|'extrabold'): string; // resolves all_bold + font key
  motion: { factor:number; fade:number; ease:EasingFn; dur(writtenSecs:number):number };
  controls: Preset['app']['controls']; glassLook: Preset['app']['glass'];
  preset: Preset; // raw, for the renderers (lyrics, background, cover, now_playing, chrome)
};
```
Provide `ThemeProvider` + `ForceDark` (nested provider with `mode:'dark'`) for Now playing (7.1.4). Port `lerpColor` (premultiplied), `over`, `deepen`, `onFill`, `luma` verbatim into `theme/color.ts`.

#### 7.6.2 Fonts with expo-font

Register every file as its own family name (Android does not pick weights from one family by `fontWeight` reliably):
```ts
useFonts({
  'Inter-0': require('assets/fonts/Inter-Regular.ttf'),   'Inter-1': require('.../Inter-SemiBold.ttf'),
  'Inter-2': require('.../Inter-ExtraBold.ttf'),          'Inter-3': require('.../Inter-Medium.ttf'),
  'Inter-4': require('.../Inter-Light.ttf'),
  'DMSans-0'…'DMSans-3', 'Figtree-0'…, 'GoogleSansFlex-0'…, 'InstrumentSans-0'…  // per 7.3.2 slot table
  lucide: require('assets/fonts/lucide.ttf'),
});
```
(or the `expo-font` config plugin to embed at build time). `fontFamily(weight)` = `${key}-${slot}` with slot 4 → Regular for non-Inter, slot 5 → slot 2 chain, `all_bold` → slot 2. Set `includeFontPadding:false`, `textAlignVertical:'center'`, and `lineHeight = round(size × lineHeightEm[key])` (Inter 1.21, DM Sans 1.30, Figtree 1.20, Google Sans Flex 1.25, Instrument Sans 1.22) to match egui row heights. Disable `allowFontScaling` for pixel parity. For non-Latin scripts rely on Android system fallback (Noto), which matches the desktop's "Inter then system" chain; lyric lines lacking glyphs in a non-Inter face → render in Inter (port `lacks_letters` via Skia `Typeface.getGlyphIDs`).

For Skia-drawn text (lyrics, faded text, tabular digits), load the same files with `useFonts` from `@shopify/react-native-skia` into a `FontMgr`/`Paragraph` builder.

#### 7.6.3 Glass / blur

- Primary: Skia `<BackdropFilter clip={rrect} filter={<Blur blur={σ}/>}>` followed by `<ColorMatrix matrix={saturate(s)·contrast(c)·brightness(b)}/>` and the surface tint `<RoundedRect color={tint}/>` on top. Use the theme's blur value directly as σ in dp (desktop uses σ = blur × ppp in physical px, i.e. σ = blur in logical units). This requires the content behind to be drawn inside the same Skia Canvas (backdrop is the canvas content), so render background art + glass surfaces in one Canvas layer, or snapshot with `makeImageFromView` for overlays.
- Fallback: `expo-blur` `BlurView` (`intensity ≈ min(100, σ × 2.5)`, `tint="dark"`); on Android it needs `experimentalBlurMethod="dimezisBlurView"`; without it it renders only a translucent tint — which is exactly the desktop's non-OpenGL behaviour, so keep the "not frosted → menu alpha ≥ 0.85" rule (`glassReady = blurSupported && settings.glassOn`).
- Saturation/contrast colour matrix: `sat` → standard luminance-weighted saturation matrix with weights (0.299, 0.587, 0.114) (shader uses these); contrast `c' = (c−0.5)·k + 0.5`.
- Bottom fade (`fade`) → Skia `LinearGradient` mask with smoothstep stops; side feather likewise.

#### 7.6.4 Hover → touch

Android has no hover. Map hover-driven visuals to: `pressed` state (Pressable) for fills/halos/scales, with the same durations; card play button and row ⋮ that appear on hover should be always visible (or on press-and-hold) — decide per screen, but keep their geometry. `press_scale`, `press_cards`, `press_chips`, `press_rows`, `press_fill` apply unchanged. `hover_reveal`/`panel_reveal` in lyrics → reveal while the user is scrolling (already a desktop trigger).

#### 7.6.5 Not ported / platform-specific

Windows window material (backdrop.rs), installed-font scanning (theme.rs:1222-1402), Linux/Windows system mode polling (replace with `Appearance` / `useColorScheme`), Windows accent registry (replace with Material You), egui spinner (use RN `ActivityIndicator` sized 18 with `color = text`), Ctrl +/- zoom.

---

## 8. Backend contract (Req / Resp)

Scope: `src/backend.rs` (`Req`, `Resp`), `src/audio.rs` and `src/media.rs` public surface as the UI uses it, and the player/queue logic that lives in `src/ui/` today (`queue.rs`, `playback.rs`, `shuffle.rs`, `undo.rs`, `resume.rs`, `actions.rs`, `responses.rs`, `row_drag.rs`, `mod.rs` load/save, plus the helpers they call in `collections.rs`, `integrations.rs`, `ab_loop.rs`, `jam.rs`).

All citations are `path:line` against the working tree at the time of writing. "UI" means the egui layer that the Android port replaces.

---

### 8.1 How the channel works

- The UI calls `Backend::request(req)` or `Backend::request_load(req, load)` (`src/backend.rs:1324-1331`). Every request runs as its own tokio task (`src/backend.rs:1333-1370`). Responses go into `resp_rx` and are drained once a frame in `App::pump` (`src/ui/responses.rs:29-31`). Every response wakes the UI (`src/backend.rs:3`).
- `request_load` tags a page load. When it fails, the answer comes back as `Resp::LoadFailed { load, failed }` (`src/backend.rs:625-627`), so a late failure ends only that page's wait (`src/ui/responses.rs:818-822`, `ends_waits` at `src/ui/responses.rs:1207-1211`).
- Quiet requests fail without a toast, only a log line: `Suggest, Account, Channels, ServerQueue, SongRating, Art, Radio{smart:true}, Prefetch, StageNext, GaplessStarted, HomeMore, Lyrics, Segments, ArtistPicture, MusicVideo, LyricsExtras, Comments, CommentsPage, CommentAction, Related, Reachable` (`src/backend.rs:231-233`).
- Account-scoped responses are dropped when the account or channel epoch changed while they were in flight (`Resp::is_account_scoped`, `src/backend.rs:634-664`).
- The backend sends some requests to itself. A `Req::Play` is sent again when a song version will not start, to play the music video instead, or after a refusal (`src/backend.rs:2391-2404`).
- Generation numbers are the anti-staleness mechanism for playback. The UI allocates them (`alloc_generation`, `src/ui/playback.rs:781-784`) and stores the wanted one in `audio.status.wanted_gen` (`src/ui/playback.rs:660`). The backend drops work for an older generation (`src/backend.rs:2269-2271`).

### 8.2 Req variants (`src/backend.rs:32-167`)

Under "Sent from", `file:line` is the construction or send site in the UI. Screen names follow the egui pages.

| Req | Fields | What it does | Sent from (screen) |
|---|---|---|---|
| `Home` | `Option<String>` mood-chip params | Home feed, optionally filtered by a mood chip (`:33-34`) | Startup load 1 `src/ui/mod.rs:1084`. Home visit `mod.rs:1671` then `request_home` `mod.rs:1753-1756` (also from chip `actions.rs:477`, podcasts toggle `playback.rs:963`, locale change `playback.rs:977`, sign-in change `responses.rs:1158`). **Home** |
| `HomeMore` | continuation `String` | Next home shelves (`:35`) | `src/ui/pages.rs:79`. **Home** infinite scroll |
| `MoreQuickPicks` | seed `String` | More Quick Picks songs (`:36`) | `src/ui/pages.rs:644`. **Home** Quick Picks shelf |
| `Explore` | `Vec<String>` preferred artist ids | Explore page (`:37`) | `src/ui/mod.rs:1673`. Ids from `preferred_artist_ids` `collections.rs:512`. **Explore** |
| `Mood` | params `String` | A Moods & genres category (`:38-39`) | `src/ui/mod.rs:1674`. **Mood** page |
| `Search` | query | Search everything (`:40`) | `src/ui/mod.rs:1786` (`search_req`), sent at `mod.rs:1623`, `mod.rs:1675`. **Search** |
| `SearchSignedOut` | query | Signed-out search, used by the Spotify import (`:41-42`) | `src/ui/mod.rs:1786` when `xfer.signed_out_query` matches. **Transfer to Search** |
| `SearchIn` | `query, scope: ytm::Scope` | Library-only or uploads-only search (`:43-44`) | `src/ui/mod.rs:1625` (refresh), `mod.rs:1742` (tab picked). **Search** Library/Uploads tabs |
| `SearchMore` | `query, scope, section: SearchSection, token` | Next page of songs or videos (`:45-46`) | `src/ui/pages.rs:1092`. **Search** "Show all" |
| `Suggest` | `query, round: u64` | Suggestions. `round` drops stale ones (`:47-48`) | `src/ui/responses.rs:181` (debounced `suggest_due` in `pump`). **Search box** |
| `Link` | `link: Link, to: LinkUse{Open,Queue,Preview}` | Resolves a pasted or deep link (`:49-50`, `LinkUse` `:237-244`) | `src/ui/actions.rs:540` (Queue), `actions.rs:551` (Open), `responses.rs:177` (Preview). **Search box**, deep links |
| `ForgetSearch` | token | Removes a past search from history (`:51-52`) | `src/ui/shell.rs:1549`. **Search dropdown** |
| `Album` | `id, load: u64` | Album page (`:53-54`) | `src/ui/collections.rs:172` (`start_load`). **Album** |
| `Artist` | id | Artist page (`:55`) | `src/ui/mod.rs:1680`. **Artist** |
| `ArtistReleases` | `id, asked: Instant, shelf: usize, source` | Next page of an artist's release shelf (`:56`) | `src/ui/pages.rs:1604`. **Artist** |
| `Playlist` | `id, load, stream: bool` | Playlist. `stream` sends the first page, then the rest page by page (`:57-59`) | `src/ui/collections.rs:173`. **Playlist**, Liked Music, kept-downloaded lists, play-from-card |
| `Library` | none | Playlists, albums, artists, podcasts (`:60`) | Startup `mod.rs:1091`. Library visit `mod.rs:1701`/`1730`. `request_library` `collections.rs:509`. `playback.rs:965`, `:979`. **Library**, sidebar |
| `History` | none | History (`:61`) | `src/ui/mod.rs:1681`. **Library > History** |
| `Uploads` | none | Uploaded songs (`:62-63`) | `src/ui/mod.rs:1682`. **Library > Uploads** |
| `Account` | none | Account name and photo (`:64-65`) | `src/ui/mod.rs:1093`, `responses.rs:1162`. **Account button** |
| `Channels` | none | Brand channels (`:66-67`) | `src/ui/pages.rs:2480`. **Settings > Account** |
| `SwitchChannel` | `page_id: Option<String>, epoch` | Acts as another channel (`:68-70`) | `src/ui/pages.rs:2556`. **Settings > Account** |
| `ServerQueue` | none | YouTube Music's cross-device queue (`:71-72`) | `src/ui/playback.rs:379`. Background, at start and on refocus |
| `SongRating` | `video_id, round` | Like/dislike state of one song (`:73`) | `src/ui/ratings.rs:342`. Rating icons |
| `Upload` | `Vec<PathBuf>` | Uploads audio files (`:74-75`) | `src/ui/account.rs:48`. **Upload** picker and drag-drop |
| `Download` | `track, for_video: Option<String>` | Saves one song (`:76-78`) | `src/ui/actions.rs:334`. Song menus |
| `DownloadMany` | `target, title, tracks, confirmed, kept` | Album, playlist or selection download. More than `LARGE_DOWNLOAD` asks first (`:79-83`) | `actions.rs:337` (page/selection), `collections.rs:478` (kept downloaded), `dialogs.rs:353` (confirmed). **Album/Playlist**, selection bar, Downloads |
| `Delete` | `track` | Deletes a downloaded file (`:84-85`) | `src/ui/actions.rs:339`. **Downloads**, song menu |
| `Lyrics` | `Track` | Every source's lyrics (`:86`) | `src/ui/playback.rs:354` (restore), `:417` (hold at start), `:727` (`refresh_lyrics`), `pages.rs:3071` (lyrics settings). **Now playing**, background |
| `Segments` | `video_id` | SponsorBlock segments (`:87-88`) | `src/ui/playback.rs:1001`. Background |
| `ArtistPicture` | `id, name` | Artist photo for the Discord badge (`:89-90`) | `src/ui/integrations.rs:93`. Background |
| `LyricsExtras` | `video_id, source, lines, lang, target` | Romanization and translation (`:91-92`) | `src/ui/playback.rs:92`. **Now playing > Lyrics** |
| `Art` | `key, url: Option<String>` | Cover processed for background and accent (`:93-95`) | `src/ui/playback.rs:218`. Background |
| `Radio` | `seed, song_of, smart, mix, ask` | Radio for the queue. `smart` means Smart shuffle's (`:96-100`) | `src/ui/playback.rs:285` (`ask_radio`), `:311` (`smart_mix`). Background, Start radio |
| `Comments` | `video_id` | First page of comments (`:101-102`) | `src/ui/comments.rs:354`, `:378`. **Now playing > Comments** |
| `Related` | `video_id, generation, epoch` | Related shelves (`:103-104`) | Built at `src/ui/related.rs:47`, sent at `related.rs:71`, `:85`. **Now playing > Related** |
| `CommentsPage` | `token` | Next comments page (`:105-107`) | `src/ui/comments.rs:228`, `:395`. **Comments** |
| `CommentAction` | `endpoint, body, tag` | Post, reply, like (`:108-111`) | `src/ui/comments.rs:413`, `:423`, `:434`. **Comments** |
| `PlayCollection` | `target` | Fetches an album, playlist or artist's songs to play or queue (`:112-113`) | `src/ui/actions.rs:118` (play), `:130` (queue). Cards' Play / Add to queue |
| `Play` | `video_id, generation, at, report, song_of, song` | Resolves a stream, starts the decoder, hands it to the audio engine (`:114-119`) | `src/ui/playback.rs:673` (`start_current`, the only UI send site). Every play |
| `VideoStream` | `video_id, max_height` | Video stream for display (`:120-121`) | `src/ui/nowplaying.rs:2072`, `:2088`. **Now playing** video |
| `MusicVideo` | `Track` | Music video of a song, for the Song/Video switch (`:122-123`) | `src/ui/playback.rs:569`. **Now playing** |
| `Canvas` | `Track` | Animated cover (`:124-125`) | `src/ui/nowplaying.rs:2004`. **Now playing** |
| `Prefetch` | `video_id, song_of` | Resolves and downloads the next track ahead (`:126-127`) | `src/ui/playback.rs:1051` (`prefetch_next`). Background |
| `StageNext` | `video_id, after, generation, song_of, fallback_duration_ms` | Opens the next decoder for gapless (`:128-129`) | `src/ui/playback.rs:816` (`stage_next`). Background |
| `GaplessStarted` | `video_id, generation` | Promotes the staged buffer and reports the play (`:130-131`) | `src/ui/playback.rs:910`. Background |
| `Like` | `video_id, like` | Like or unlike one song (`:132`) | `src/ui/actions.rs:285` (like, immediate), `actions.rs:32` (unlike, deferred through undo). Hearts |
| `UnlikeBoth` | `song, video` | Unlikes a music video and its song version (`:133-134`) | `src/ui/actions.rs:45` (deferred through undo). Player heart |
| `LikeMany` | `video_ids, like, versions: UnlikeVersions` | Bulk like or unlike, paced 400 ms apart (`:135-136`, `LIKE_GAP` `:709`) | `actions.rs:62`, `undo.rs:139`. Selection bar |
| `Dislike` | `video_id, skip_generation` | Dislike. `skip_generation` asks to skip if still playing (`:137`) | `src/ui/actions.rs:312`. Menus |
| `RemoveRating` | `video_id, was_disliked` | Clears a rating (`:138`) | `actions.rs:38` (deferred), `actions.rs:317`. Menus |
| `CreatePlaylist` | `title, video_ids` | New playlist (`:139`) | `src/ui/dialogs.rs:263`. **New playlist dialog**, Save queue |
| `EditPlaylist` | `id, title, description, privacy, cover` | Edits a playlist (`:140-141`) | `src/ui/dialogs.rs:305`. **Edit playlist dialog** |
| `SortPlaylist` | `id, actions: Value` | Saves a sort order (`:142-143`) | `src/ui/actions.rs:404`. **Playlist** Sort |
| `AddToPlaylist` | `playlist_id, tracks, duplicates` | Adds songs (`:144`) | `src/ui/collections.rs:84` (callers `dialogs.rs:230`, `:323`, `mini.rs:2278`, `shell.rs:893` sidebar drop). **Add to playlist** |
| `PlaylistsWith` | video_id | Playlists that contain a song, for ticks (`:145-146`) | `src/ui/actions.rs:353`. **Add to playlist dialog** |
| `RemoveFromPlaylist` | `playlist_id, items: Vec<(videoId,setVideoId)>` | Removes entries (`:147-149`) | Only on undo settle: `src/ui/undo.rs:29`, `:61-64`. **Playlist** rows, queue "Remove from playlist" |
| `MoveInPlaylist` | `playlist_id, move_id, set_id, before` | Reorders an entry (`:150-151`) | `src/ui/actions.rs:393`. **Playlist** drag |
| `DeletePlaylist` | id | Deletes a playlist (`:152`) | Only on undo settle: `src/ui/undo.rs:30`. **Playlist** menu |
| `DeleteUpload` | `entity, title` | Deletes an uploaded song (`:153-154`) | `src/ui/dialogs.rs:138`. **Uploads** |
| `Credits` | `Track` | Song credits (`:155-156`) | `src/ui/actions.rs:430`. **Song info dialog** |
| `Collaboration` | playlist id | Collaboration settings (`:157-158`) | `src/ui/actions.rs:419`. **Collaborate dialog** |
| `SetCollaboration` | `info, change` | Changes collaboration (`:159`) | `src/ui/dialogs.rs:474`. **Collaborate dialog** |
| `SaveToLibrary` | `target, save` | Saves or removes a song, album or playlist in the library (`:160-161`) | `src/ui/actions.rs:452`. Menus |
| `Subscribe` | `channel_id, on` | Subscribes to an artist (`:162`) | `src/ui/actions.rs:465`. **Artist** |
| `SetCookie` | cookie | Signs in (`:163`) | `src/ui/account.rs:76`. **Sign in** |
| `Logout` | none | Signs out (`:164`) | `src/ui/pages.rs:2515`. **Settings** |
| `Reachable` | none | Checks whether YouTube Music can be reached again (`:165-166`) | `src/ui/pages.rs:141`. Offline retry screen |

### 8.3 Resp variants (`src/backend.rs:508-630`) and their handling (`src/ui/responses.rs`)

| Resp | Payload | Handled at | UI state updated |
|---|---|---|---|
| `Home` | `ytm::HomePage` | `responses.rs:215` to `on_home` `:865-892` | `home` (chips, shelves, continuation), `home_loading`, `loading`. Avatar fallback. Writes `home.json` (`HomeCache::store`, `mod.rs:2797`) unless a mood is active |
| `HomeMore` | `HomePage` | `:216-222` | Appends `home.shelves`, `continuation`, clears `loading_more` |
| `QuickPicksMore` | `seed, tracks` | `:621-633` | Extends the Quick Picks shelf by up to 24 new songs, sets `picks_expanded` |
| `Explore` | `Explore` | `:223-226` | `explore`, `loading` |
| `Mood` | `MoodPage` | `:227-232` | `mood`, `loading` |
| `Search` | `SearchResults` | `:254-264` | `search`, `loading`. Dev smoke autoplay |
| `SearchIn` | `SearchResults` | `:266-273` | `scoped` (one per scope), only while that search is shown |
| `SearchMore` | `query, scope, section, token, tracks, continuation` | `:274-276` to `more_search` `:843-862` | Appends de-duplicated tracks. Refuses a self-pointing continuation |
| `VideoStream` | `video_id, max_height, stream` | `:233-247` | `video` player. Toast when unavailable |
| `Canvas` | `video_id, clip` | `:248-253` | `cover_clip` player |
| `Suggest` | `query, round, terms, hits` | `:284-292` | `suggestions` (explicit songs filtered), `suggest_sel` |
| `Collection` | `load, c: Collection, more` | `:293-307` to `collection_in` `collections.rs:263-294` | `lists` cache. `liked` set from Liked Music (`collections.rs:274-279`). Starts a pending play of that playlist (`collections.rs:285-293`). Sort waits. Selection cleared |
| `CollectionMore` | `id, load, tracks, set_ids, more, failed` | `:308-310` to `collection_more` `collections.rs:298-319` | `lists` page. `liked` extended. **Queue fill** (`fill_queue` `collections.rs:491-505`). Kept-download trigger |
| `Artist` | `ArtistPage` | `:311-324` | `artist` (subscribed reconciled by `subscriptions.shown`) |
| `ArtistReleases` | `id, asked, shelf, page` | `:325-331` | `artist.releases[shelf]` |
| `Library` | `Library` | `:332-360` | `library`. Failed halves keep the old data or the sidebar cache. Pending-delete playlist hidden |
| `History` | `Vec<Track>` | `:361-364` | `history` |
| `Uploads` | `Vec<Track>` | `:369-374` | `uploads` |
| `UploadDeleted` | `Vec<Track>` | `:365-368` | `uploads`, toast |
| `Account` | `name, photo` | `:796-799` | `account_name`, `account_avatar` |
| `Channels` | `Channels` | `:800` | `channels` |
| `SwitchedChannel` | `page_id, epoch, error` | `:801-815` | Re-runs `LoggedIn(true)` while keeping `channels`, toast |
| `ServerQueue` | `ytm::ServerQueue` | `:795` to `adopt_server_queue` `playback.rs:385-406` | Replaces the queue (see Part B) |
| `Uploaded` | `done, failed` | `:413-419` | Toast |
| `Downloaded` | `title, path` | `:375-382` | Toast. `all_downloaded` cleared. Downloads reloaded |
| `Deleted` | `id, title, path` | `:383-404` | Toast. `downloads` row removed. Selection shifted |
| `Downloads` | `Vec<DownloadRun>` | `:405` to `on_download_runs` `:941-979` | `download_runs`, start and finish toasts, `kept_failed` |
| `ConfirmDownload` | `target, title, tracks, count, kept` | `:407-412` | Pushes a `DownloadConfirmation` dialog |
| `KeptDownloadChecked` | `KeptDownload` | `:406` to `collections.rs:431-442` | `kept_pending`, `kept_downloaded` |
| `Lyrics` | `video_id, lyrics: LyricsSet` | `:420-435` | `lyrics` (only when `video_id == playing_id`) |
| `UnisonCredit` | `video_id, credits` | `:436-446` | Patches `lyrics` sources |
| `Segments` | `video_id, segments` | `:454-459` | `segments` (only for the playing id) |
| `ArtistPicture` | `id, pic` | `:451-453` | `artist_pics` |
| `LyricsExtras` | `video_id, source, target, extras` | `:460-464` | `lyrics_extras` |
| `Art` | `key, art: Option<Art>` | `:465-479` | `track_art`, `art_key`, `art_uncovered`, accent |
| `Radio` `smart:true` | `seed, tracks, smart, ask` | `:482-489` | `queue.mix_in(tracks)` when `smart_seed` matches and the seed is still current |
| `Radio` `smart:false` | same | `:490-514` | `radio_pending` cleared. `queue.add_radio`. Continues playback if `ended` |
| `RadioFailed` | `ask` | `:516-518` | Clears `radio_pending` so autoplay can ask again |
| `CommentsPage` | `token, page` | `:447` to `comments::on_page` | Comments panel state |
| `Related` | `generation, epoch, shelves` | `:448-450` | `related` |
| `Link` | `link, to, found` | `:519-547` | Preview: `link_preview`. Queue: `Action::Enqueue`. Open: plays the song or list, or opens the page |
| `PlayQueue` | `target, title, tracks` | `:550-566` | Plays (`play_pending`) or queues (`queue_pending`) |
| `Liked` | `video_id, like, other` | `:567-576` | `liked`, `lists.edits`, ratings |
| `Disliked` | `video_id, skip_generation, ok` | `:577-597` | Ratings. **Skips the song** if `skip_disliked` and the generation matches |
| `RatingRemoved` | `video_id, was_disliked, ok` | `:598-619` | `liked`, ratings, reload Liked Music |
| `SongRating` | `video_id, round, rating` | `:620` | `ratings` cache |
| `LikeProgress` | `taken, done, total, like` | `:634-653` | Progress toasts |
| `LikedMany` | `video_ids, failed, like, others` | `:654-660` to `on_liked_many` `:983-1010` | `lists.edits`, toasts, reload on failure |
| `Subscribed` | `channel_id, on, ok` | `:670-686` | `subscriptions`, `artist.subscribed`, library reload |
| `PlaylistCreated` | `id, songs` | `:661-668` | Library reload, toast, navigates to the playlist |
| `PlaylistChanged` | `id, change` | `:669` to `on_playlist_changed` `:1013-1055` | Library and list reloads. On delete: `lists.forget`, **`queue.fill = None`** if it was filling from that playlist (`:1029-1031`), offline snapshot dropped |
| `RemoveFailed` | `id, video_ids, error` | `:692-705` | Dialog ticks put back, reload, toast |
| `DeleteFailed` | `error` | `:687-691` | Library reload, toast |
| `AddedToPlaylist` | `id, video_ids, error` | `:706-709` (ok), `:718-732` (error) | `lists.edits`, ticks, reload |
| `AlreadyInPlaylist` | `id, tracks` | `:710` | Duplicates dialog |
| `PlaylistsWith` | `video_id, ids` | `:711-717` | Add-to-playlist ticks |
| `PlaylistMoved` | `id, move_id, ok` | `:733-741` | `lists.move_answered`, toast on failure |
| `Credits` | `video_id, credits` | `:742-748` | SongInfo dialog |
| `Collaboration` | `ytm::Collaboration` | `:749-756` | Collaborate dialog |
| `PlayError` | `generation, msg, offer_backup_at` | `:794` to `on_play_error` `:1058-1090` | Skip or stop logic (see Part B) |
| `PlayingAs` | `generation, listed, song: Option<Track>` | `:757-782` | `playing_as`. Media metadata and lyrics refreshed |
| `StagedSong` | `generation, listed, song` | `:783-790` | `staged.song` |
| `MusicVideo` | `song, video` | `:791-793` | `music_videos` cache |
| `LoggedIn` | `bool` | `:816` to `on_logged_in` `:1094-1165` | Clears per-account state, including `queue.fill` and `queue_source`, and the undo (see Part B) |
| `SearchForgotten` | none | `:277-283` | Re-asks suggestions when none are pending |
| `Error` | `String` | `:817` to `on_error` `:1175-1200` | Ends waits, toast |
| `Offline` | none | `:831` to `on_offline` `:835-839` | Offline retry screen |
| `LoadFailed` | `load, failed: Box<Resp>` | `:818-822` | `Error` or `Offline` scoped to the load |
| `Reachable` | `bool` | `:825-830` | `refresh()` once back online |

### 8.4 Audio engine surface the UI uses (`src/audio.rs`)

`AudioHandle` (`src/audio.rs:563-680`) is `Clone` and wraps `tx: Sender<AudioCmd>` and `status: Arc<AudioStatus>`.

`AudioCmd` (`src/audio.rs:27-70`). Commands the UI sends:

| Cmd | Meaning | UI send sites |
|---|---|---|
| `Stop` | Stop the current player | `playback.rs:403`, `:443`, `:665`, `:848`, `:1085`. `jam.rs:663`, `:713` |
| `Handoff` | Another song is on its way. With crossfade, fade this one out (`:42-44`) | `playback.rs:665` (when `handoff && from == 0`) |
| `Warm` | Open the device while the stream resolves (`:46-47`) | `playback.rs:666` |
| `Pause` / `Resume` | Pause and resume | `playback.rs:512`, `:1136`. `responses.rs:89-90`. `jam.rs:729`. `recognize.rs:74`, `:95`, `:156`. Also `media.rs:67-70` (Direct path) |
| `Seek(Duration)` | Seek | `playback.rs:1042`, `:1115`. `responses.rs:144`, `:151` (dev). `jam.rs:736` |
| `SeekLive{pos,at}` | Seek that allows for latency (jam) | `jam.rs:736` |
| `ClearNext` | Drop the staged gapless track | `actions.rs:271`, `playback.rs:823`. Also inside `set_crossfade`/`set_gapless` (`audio.rs:616`, `:624`) |
| `SleepAt(Option<Instant>)` | Sleep timer, kept in the engine (`:58-60`) | `playback.rs:424` |
| `SetDestination` | Output device or network speakers | `playback.rs:947`, `pages.rs:4349` |
| `Volume(f32)` | Sent by `set_volume` (`audio.rs:644-647`) | Through `set_volume`: `responses.rs:115`, `:194`, `actions.rs:797` |

`Start`, `QueueNext`, `Replace`, `GaplessStarted`, `Refresh`, `DeviceLost` and `Connected` are sent by the backend or the engine itself.

`AudioHandle` setters the UI calls: `set_normalize` (`mod.rs:1533`, `pages.rs:2701`), `set_log_volume` (`pages.rs:2710`), `set_crossfade` (via `App::set_crossfade` `playback.rs:767-772`), `set_gapless` (`playback.rs:774-779`), `set_spectrum` (`mod.rs:1535`, `pages.rs:3274`), `set_pause_fade` (`mod.rs:1537`, `pages.rs:2716`), `set_skip_silence` (`mod.rs:1538`, `pages.rs:2616`), `set_volume`, `set_eq` (`playback.rs:743-745`), `set_stereo` (`mod.rs:1540`, `pages.rs:4703`), `set_reverb`, `set_speed`, `set_keep_pitch` and `set_pitch` (all in `sync_tempo` `playback.rs:751-760`). Getters: `volume()`, `own_volume()` (`mod.rs:2558`), `remote_state()` (`pages.rs:4323`, `shell.rs:2559`), `normalization()` (`shell.rs:2641`).

`AudioStatus` fields and methods the UI reads or writes (`src/audio.rs:104-270`):

- Reads: `playing`, `position()`, `position_smooth()`, `duration()`, `started(gen)`, `stream_duration(gen)`, `speed()`, `lyric_latency()`, `level()`, `spectrum()`.
- Writes: `wanted_gen` (`playback.rs:660`, `:442`, `:847`, `:1084`), `staged_gen` (`playback.rs:814`, `:822`), `stop_at_end` (`playback.rs:423`), `duration_ms` and `position_ms` (restore and hold paths: `playback.rs:348-349`, `:411-412`, `:519`, `:1113`. `jam.rs:719-720`).

`AudioEvent` (`src/audio.rs:84-96`) is handled in `pump` (`src/ui/responses.rs:32-84`):

| Event | Meaning | Handling |
|---|---|---|
| `Finished{generation}` | The song ended | `:34-60` (see "What plays next") |
| `Ending{generation}` | Crossfade point reached | `:67-77`. Sets `handoff=true`, then next or replay |
| `PrepareNext{generation}` | Time to stage gapless | `:78` to `stage_next` |
| `GaplessAdvanced{generation}` | The staged track is now playing | `:79` to `on_gapless_advanced` |
| `Interrupted{generation, at, failure}` | Download broke off | `:80-81` to `recover` |
| `Error(String)` | Engine error | `:82` toast |

### 8.5 OS media controls (`src/media.rs`)

`Media` (`src/media.rs:79-282`) wraps souvlaki (SMTC, MPRIS, macOS) and the Windows thumb bar. The UI calls:

- `set_track(title, artist, album, cover_url, secs)` from `show_in_media` (`playback.rs:709-719`), which is called on every new play (`playback.rs:674`), gapless advance (`:911`), `PlayingAs` (`responses.rs:775`), restore (`playback.rs:353`), hold-at-start (`:416`) and jam (`jam.rs:723-725`).
- `set_cover(file)` when the proxied cover file arrives (`responses.rs:21-28`, fetched by `fetch_media_cover` `integrations.rs:567`).
- `start(at)` at play start (`playback.rs:675-677`, `:912-914`).
- Every frame (`mod.rs:1978-1991`): `set_direct(open)`, `sync_length(stream_duration)`, `sync(playing, buffering, pos)`, `sync_volume(volume)`, `sync_modes(shuffle, repeat)`.
- `resend_shuffle()` and `resend_repeat()` after OS requests (`responses.rs:103-111`).
- Helpers: `repeat_from_os` (`media.rs:294`), `loop_status` (`:285`), `seek_target` (`:372-384`, `SEEK_STEP` 10 s), `volume_from_os` (`:387`).
- `Direct` (`media.rs:39-77`) handles play and pause on the souvlaki callback thread, straight to `AudioCmd`, when `set_direct(true)`. True means something is queued, no resume is pending and the app is not a jam guest (`mod.rs:1980`).
- Event mapping (`responses.rs:85-129`): Play, Pause, Toggle, Next, Previous, Raise, Quit, SetShuffle (through `toggle_shuffle`), SetLoopStatus (sets `queue.repeat`), SetVolume, and seeks (through `Action::Seek`).

Other per-frame mirrors that read player state: Stream Deck WebSocket `sync_remote` (`integrations.rs:166-199`), with commands handled in `on_remote` (`responses.rs:187-211`); global hotkeys (`hotkeys.rs:66-70`); Discord `sync_discord` (`integrations.rs:53-80`); song notifications (`integrations.rs:116-162`); and the keep-awake lock (`mod.rs:1995-2000`).

---

## 9. App logic living in the UI layer

Subsections keep the labels B1 to B15, and other sections cite them that way (for example "§9, B8").

Notation for each item: **Where**, **Behavior**, **Recommendation**. "Rust core" means a new or extended non-UI module exposed over FFI, for example a `Player` or `Session` object that owns `Queue` and the generation and staging state, and emits snapshots and events to TypeScript.

### B1. Queue model (`src/ui/queue.rs`)

**Where.** The whole file, `src/ui/queue.rs:1-663`. The tests at `:665-1349` are the executable spec and should be ported with it. `queue.rs` has no egui dependency: it imports only `crate::jam::QueueEntry` and `crate::model::Track` (`queue.rs:7-8`). It calls `super::shuffle` and `super::shuffle_to_play` from `shuffle.rs`, which is also egui-free.

**Types.**

- `Entry { track: Track, jam: Option<Arc<JamEntry>>, row: Option<Arc<Row>> }` (`:11-18`). `row` is `{playlist, set_id}`, the playlist row it was played from, used by "Remove from playlist" (`:20-25`). `Entry::listed` drops empty set ids (`:33-37`).
- `Repeat { Off, All, One }`. `next()` cycles Off → All → One → Off (`:50-66`).
- `QueueFill { id, load, ran_out }`: a playlist still streaming in, whose pages join the queue. `ran_out` means playback reached the end and waits for more (`:68-76`).
- `Queue` (`:86-104`): `entries`; `elsewhere: HashSet<id>` (songs that joined after start, used by `plays_elsewhere`); `index: Option<usize>`; `repeat`; `unshuffled: Option<Vec<id>>`, which is the shuffle flag plus the order to restore; `fill`; `hide_explicit`; `mixed: HashSet<id>` (Smart shuffle songs).
- `Saved` (`:111-123`): the undo snapshot, holding a `Fingerprint` (`left`) and `pages` that arrived meanwhile.

**Operations.**

| Op | Lines | Exact behavior |
|---|---|---|
| `replace(tracks, start, fill)` | `:175-191` | Hidden explicit tracks are filtered, and `start` is remapped to the count of clean tracks before it. Empty input returns false and changes nothing. `index = min(start, len-1)`. Clears `elsewhere`, shuffle and `mixed`. Sets `fill` |
| `replace_keeping_shuffle` | `:195-202` | `replace`, then if it was shuffled, `toggle_shuffle()` again so the picked song is first and the rest shuffled (#376) |
| `replace_shuffled(tracks, fill)` | `:219-229` | `shuffle_to_play` the list, then `replace(…, 0)`, then `unshuffled = original order` |
| `keep_current()` | `:206-216` | Queue becomes only the current entry (index 0). Clears elsewhere, shuffle, mixed and fill. Used by Start radio on the playing song |
| `adopt(tracks, index, unshuffled)` | `:234-242` | Restores a session or server queue, then `drop_explicit` |
| `drop_explicit()` | `:245-260` | With `hide_explicit`, removes explicit entries except the current one and shifts the index |
| `advance()` | `:265-280` | `i+1` if it exists. Else if `fill`: set `ran_out`, return false (wait). Else if `Repeat::All`: go to 0. Else false. Then `drop_explicit`. Returns false if the new current is a hidden explicit song. **Repeat One is not handled here**: callers replay |
| `back()` | `:283-292` | `i-1` if `i > 0` |
| `upcoming()` | `:295-303` | One → None. All → `i+1` or first. Off → `i+1`. Used for prefetch |
| `started()` | `:306-310` | Clears `fill.ran_out` |
| `play_next(entry)` | `:371-381` | Inserts at `index+1` (or 0). Marks elsewhere. Returns true if nothing was playing (index becomes 0, caller starts it) |
| `add_many(entries, next)` | `:385-398` | `next` with something playing: `play_next` each in reverse, so the order is kept. Otherwise `enqueue` each |
| `play_now(entry)` | `:402-406` | `play_next`, then index+1 (the rest of the queue stays after it) |
| `enqueue(entry)` | `:409-418` | Push. Returns true if nothing was playing (index becomes last) |
| `remove(i)` | `:421-431` | Not the current one. Saves an undo snapshot. Shifts the index. Returns `Saved` |
| `clear()` | `:436-446` | Keeps only the current one (or nothing). Ends `fill`. Returns `Saved` or None when there is nothing to remove |
| `restore(saved, playing_it)` | `:452-471` | Only if the current fingerprint equals `saved.left` (ids, jam ids, rows, index). Restores everything and replays `pages` that arrived meanwhile through `fill_from`. Returns `Some(true)` when playback was waiting at the end and now has a next song |
| `fill_saved(...)` | `:476-488` | `fill_from`, also appending the page to a pending undo snapshot |
| `move_track(from, gap)` | `:507-521` | Moves an entry to a gap counted before the move. No-op when `gap == from` or `from+1`. The current song keeps playing wherever it lands, and the index is fixed up |
| `insert_at(gap, entry)` | `:525-535` | Inserts at a gap (clamped). Shifts the index if `gap <= index` |
| `mix_in(tracks)` | `:540-554` | Smart shuffle (B3) |
| `drop_mixed()` | `:562-570` | Removes still-upcoming mixed songs that are not jam entries |
| `add_radio(seed, tracks)` | `:574-581` | Appends tracks that are not the seed, not already queued, and not hidden explicit. Marks them elsewhere. Returns `was_at_end` |
| `fill_from(id, load, tracks, more, playing_it)` | `:587-621` | Only for a matching `fill` (id and load). `more == false` ends the fill. If `!playing_it`, the page is ignored but the last page still ends the fill. A page song that Smart shuffle mixed in becomes the playlist's own, and the upcoming mixed copy is removed. Extends `unshuffled` order. Appends entries without hidden explicit songs. When shuffled, re-shuffles everything after `index + (was_at_end ? 1 : 2)`, so the next song (possibly loading) is untouched. Returns `Filled{ran_out, was_at_end}` |
| `songs_once()` | `:625-628` | De-duplicated tracks for Save queue as playlist |
| `saved()`, `saved_order()`, `saved_mixed()`, `restore_mixed()` | `:631-662` | Session persistence window (B9) |

**History.** No separate history list exists. Played songs stay in `entries` before `index`, and Back walks them (`back()`). `prev()` restarts the song if the position is past 3 s, otherwise goes back (`playback.rs:1095-1106`). Clear also removes the played songs (`:433-446`).

**Reorder from drag (`row_drag.rs`).** `row_drag` is pure gesture code. The queue panel builds `Rows{lowest:0, end: queue.len(), spaced: (start, gap)}` and turns drops into `Action::QueueMove{from, gap, id, entry}` (`shell.rs:2876-2879`) and into `Action::QueueInsert{gap, track}` for songs dragged in from other lists (`shell.rs:2880-2882`). The gap math is `gap_at` = round((y-top)/row), clamped to `[lowest, end]` (`row_drag.rs:290-292`), adjusted for the spacer under the current song (`row_drag.rs:56-65`). A drop on its own gap (`g == from || g == from+1`) is no move (`row_drag.rs:143`). `QueueMove` re-checks that row `from` still has the same id and jam entry id before moving (`actions.rs:225-232`).

**Actions that mutate the queue** (`actions.rs`):

- `QueueJump(i)`: index = i, `drop_explicit`, `picked = true`, `play_current` (`:186-196`).
- `QueueRemove(i)`: undo toast (`:197-202`).
- `QueueNext(i)`: `move_track(i, index+1)` (`:203-210`).
- `QueueClear`: undo toast (`:211-215`).
- `QueueInsert` (`:217-224`) and `QueueMove` (`:225-232`). Both set jam order to Added.
- `PlayNext` (`:165-175`) and `Enqueue` (`:176-184`) go through `jam::host_entry`, then `jam::reorder`, toast, and start if the queue was empty.
- `QueueCollection` (`:122-131`): `queue_tracks` (`:593-609`) when the list is complete locally, otherwise `Req::PlayCollection` and later `Resp::PlayQueue` (`responses.rs:562-565`).
- Play paths: `Play` (`:96-100`), `PlayFound` (`:88-91`), `PlayOffline` (`:92-95`), `Shuffle` (`:101-105`), `PlayCollection` (`:109-120`).
- Clicking the song that is already playing toggles pause instead of restarting (`:85-87`).
- Every queue action is blocked or redirected for jam guests (`jam.rs:790-815`).

**Recommendation: move to Rust core, whole and as is.** It is already UI-free and fully unit-tested. Expose it behind a `Player`/`Session` FFI object with commands (`play(list, start, fill)`, `play_next`, `enqueue`, `remove`, `clear`, `move`, `insert_at`, `jump`, `undo`) and a snapshot (`entries`, `index`, `repeat`, `shuffled`, `fill`, `is_mixed` per row). Keep the drag gesture (`row_drag.rs`) in TypeScript, emitting `move(from, gap, id, jamId)` and `insert(gap, track)`. The core must keep the "same row still at `from`" check.

### B2. Repeat modes

**Where.** `Repeat` is at `queue.rs:50-66`. It is loaded from the `repeat` key (`mod.rs:1210-1214`) and saved (`mod.rs:2560-2565`).

**Behavior.**

- **Off**: `advance` stops at the end.
- **All**: `advance` wraps to 0 (`queue.rs:272-273`), except while a playlist is still filling, which waits instead (`:269-271`). `upcoming` wraps too (`:299`). Autoplay `top_up` is skipped on Repeat All (`playback.rs:735`). `skip_disliked` with only one entry and Repeat All does not "next" into itself (`playback.rs:1074`).
- **One**: `advance` still moves (manual Next works). On `Finished` or `Ending`, `repeats_one()` replays through `play_current()` (`responses.rs:49-50`, `:70-71`). `repeats_one()` is false when the current song is hidden explicit (`playback.rs:932-934`). `upcoming` is None (`queue.rs:298`). The gapless stage stages the current track again with `repeat_one` (`playback.rs:789-797`).

Repeat is changed by the player buttons (`shell.rs:2447`, `nowplaying.rs:1155`, `mini.rs:2153`), the palette (`palette.rs:483`), OS media (`responses.rs:107-112`) and Stream Deck (`responses.rs:202-209`). A stale staged gapless track is dropped by `sync_staged` every frame (`playback.rs:829-842`).

**Recommendation: Rust core** (part of `Queue` and `Player`). TypeScript only shows it and calls `set_repeat`/`cycle_repeat`.

### B3. Shuffle and Smart shuffle

**Where.** Algorithm in `src/ui/shuffle.rs:1-204`, tests at `:206-425`. Queue integration in `queue.rs:315-368`, `:537-570`, `:610-619`. App wiring in `playback.rs:288-312` and `:1139-1155`.

**Shuffle on (`Queue::toggle_shuffle`, `queue.rs:315-333`).**

1. Save `unshuffled = ids in current order`.
2. Rotate the current song to index 0.
3. Shuffle all the others, including already-played ones, with `before = [current]`.

**Shuffle off.** Removes upcoming Smart-shuffle songs (`drop_mixed`), then `unshuffle(order)` (`queue.rs:339-368`):

- Each entry gets its position in the saved order. Duplicates take their positions in turn.
- Entries that joined while shuffled have no position. Those before the current song are placed just before it, and those after just after it (sort key tie-break 0/1/2). If the current song itself joined, it is placed after the nearest earlier song that has a position.
- The sort is stable, and the index is re-found.

**Shuffle algorithm (`shuffle.rs`): dithered artist-spread, Spotify 2014 style.**

- Seed: `SystemTime` nanos (`:16`). RNG: xorshift64 seeded by `seed * 0x9e3779b97f4a7c15 | 1` (`:182-204`). `unit()` = `(next >> 11) / 2^53`.
- `spread(v, before)` (`:36-61`):
  1. Group by artist key: first artist name, trimmed and lowercased. No artist means a group of its own (`:172-179`, `groups` `:160-170`).
  2. Within each artist, group by album key. Fisher–Yates each album (`a.swap(j, rng.below(j+1))` for j from len-1 down to 1). Then `merge` the albums so they take turns. This gives the artist's song order.
  3. Compute `last = (group of the artist ending `before`, how many of that artist in a row end `before`)` (`:52-55`).
  4. `merge(artist song lists, last)` gives the final order.
- `dither(items)` (`:153-156`): `place_j = (j + start + (u - 0.5) * 0.2) / n`, where `start` and `u` are uniform in [0,1).
- `merge(groups, last)` (`:69-104`):
  - `most = max over groups g of ceil((len_g + ahead_g) / (n - len_g + 1))`, at least 1. `ahead_g` is `last.1` when `g` is the last group.
  - At each step, with `left` remaining: if the largest group's remaining count satisfies `len > most * (left - len)`, that group must go now ("tight").
  - Otherwise pick the group with the earliest dithered place, excluding the last-picked group. If none, allow it.
  - Implemented with two binary heaps (`fronts` ordered by place then group index; `sizes` by remaining count desc, then group index asc) with lazy invalidation (`:81-102`, `earliest` `:135-149`). `merge_simple` in the tests is the reference (`:382-403`).
- Guarantees, as tests: no same artist back to back when possible (`:253-263`); the first song is not by the playing artist (`:266-276`); a run before counts in full (`:279-286`); the minimum possible longest run (`:318-330`); albums alternate (`:299-306`); 5000 songs shuffle fast (`:357-367`).
- `shuffle_to_play(t, q)` (`:23-34`): with hide-explicit, explicit songs are sorted last and only the clean prefix is shuffled. `before = [current entry]`. If `t[0]` is the currently playing song, swap 0 and 1.

**Smart shuffle.**

- Setting `smart_shuffle` (`mod.rs:1316`, saved `:2568`).
- `smart_mix()` (`playback.rs:305-312`): if Smart shuffle is on, the queue is shuffled and the app is not a jam guest, set `smart_seed = current.id` and send `Req::Radio{smart:true, ask:0}` for the current song. Called after `play_list_filling` (`:237-239`), `play_shuffled` (`:300`) and `toggle_shuffle` (`:1147`).
- Response (`responses.rs:482-489`): only if `smart_seed == seed` and the seed is still the current song: `queue.mix_in(tracks)`.
- `mix_in` (`queue.rs:540-554`), only while shuffled:
  - `at = index + 1`.
  - For each radio track that is not hidden explicit and not already queued: `at += MIX_EVERY (3)`. If `at > len`, stop. Insert at `at`, mark it mixed and elsewhere, then `at += 1`.
  - Result: one radio song after every 3 songs, starting past the next one.
- Mixed songs are removed when shuffle goes off (`drop_mixed`). They are dropped from `mixed` when a playlist page brings the same song (`queue.rs:600-608`). They do not carry over to a new queue (`replace` clears `mixed`). They are persisted across restarts (`saved_mixed`/`restore_mixed`, `queue.rs:652-662`).

**App `toggle_shuffle`** (`playback.rs:1140-1155`):

- A jam guest gets a toast and nothing changes.
- Sets jam order to Added.
- Toggles, then calls `smart_mix`.
- If playback was waiting at the end of a filling playlist and now has a next song, call `next()`.
- Otherwise `top_up()` and `prefetch_next()`.

Shuffle carries over to the next list played (`replace_keeping_shuffle`, `playback.rs:232`), except for jam guests, kept playlists (`play_offline_list` `:243-246`) and radios (`play_for_radio` `:249-252`, plain `replace`).

**Recommendation: Rust core.** The algorithm must match bit for bit for tests and must be fast for 5000+ songs. It depends only on `Track`. Expose `toggle_shuffle()`, `set_smart_shuffle(bool)`, and `shuffled` in the snapshot.

### B4. Playback decisions

#### B4.1 Starting a song (`start_current`, `playback.rs:625-685`)

Inputs: `at`, `report`, and `Start::{Usual, Swap, Kept}` (`:17-21`). In order:

1. `swap` = (`resume_as_song` was set and not Kept) or Swap. `picked` = take the `picked` flag (`:627-628`).
2. `note_where_left()` records the long-track resume point for the outgoing song (`:629`, B7). `left_from = None`.
3. Link start time (`link_start`, `actions.rs:586-589`) applies if `at == 0` and not swap or kept (`:634`).
4. **Long-track resume**: if there is no link time, `picked`, `at == 0`, `report`, not swap, and not a jam, then `at = resume.at(id)` (`:637-638`). A toast shows "Resumed at …" (`:682-684`).
5. **Carried stand-in**: when picking up mid-song (not kept, `at > 0` or swap, not a jam), keep the current `playing_as` song version or music video (`:642`).
6. `queue.started()`, `clear_staged()`, reset `resume_at`, `resume_counts`, `ended` (`:645-649`).
7. New generation (`:650-651`). If `!report`, the scrobble state follows the new generation, so the same play is not re-scrobbled (`:654-659`). Set `wanted_gen` (`:660`).
8. `duration_ms` = the shown track's listed duration (`:662`).
9. Audio: `Handoff` if `handoff && from == 0`, else `Stop`; then `Warm` (`:665-666`). `buffering = true` (`:667`).
10. `song_of`: when the current track is a music video to be played as its song version (`as_song_version`, `:43-45`: "play_songs" setting, `!show_video` or the switch's choice, is a music video, not a jam) and not carried (`:671`).
11. Send `Req::Play{…}` (`:673`). Then `show_in_media`, `media.start`, `request_art`, `refresh_lyrics` (lyrics and SponsorBlock), `top_up` (`:674-681`).

Entry points:

- `play_current()` (`:524-529`): new play from 0, `report=true`, clears `recoveries` and `video_choice`.
- `play_current_at(at, report)` (`:533-535`).
- `start_queue(played, start)` (`:315-326`): jam `queue_replaced`, `drop_pending_play`, `picked = true`, `recoveries = 0`.
- `play_list_filling` (`:226-240`), `play_shuffled` (`:289-301`), `play_offline_list` (`:243-246`), `start_radio` (`:256-279`).

**Song version vs music video.** This is a large part of the playback logic:

- `playing_as` holds the stand-in track for this generation and listed id (`playback.rs:112-114`, struct `mod.rs:2862-2866`).
- `playing_track` is what actually plays. Lyrics, SponsorBlock, scrobbles, Discord and media go by it (`:116-122`).
- The switch logic is in `play_listed_upload` (`:150-168`), `play_song_version` (`:590-604`), `play_music_video` (`:608-622`), `song_video` (`:556-575`, cache capped at 1000) and `shows_video_switch` (`:50-55`). Actions: `ToggleVideo` (`actions.rs:235-246`) and `SongVideo` (`:249-257`).
- The backend decides the song version in `start_playback` (`backend.rs:2248-`) and reports it through `Resp::PlayingAs`.

#### B4.2 What plays next

`Finished{gen == current}` (`responses.rs:34-60`), in priority order:

1. Jam guest: ignore (the host drives).
2. Sleep timer set to song end: `left_at_end`, then `sleep_at_song_end` (B12).
3. A-B loop active: replay from the loop start (`play_current_at(start, false)`).
4. Otherwise `left_at_end()`. If `repeats_one()`, call `play_current()`. Else call `next()`, then set `ended = at_end && !buffering`, and if `ended`, call `top_up()`. When radio tracks arrive later, playback continues (`responses.rs:508-510`).

`Ending{gen}` (crossfade point, `responses.rs:67-77`): not for a jam guest, not with sleep set to song end, ignored while an A-B loop is active. It sets `handoff = true`, does next or replay, then `handoff = false`.

`next()` (`playback.rs:1055-1066`): a jam guest sends `jam::Cmd::Skip`. Otherwise, if `queue.advance()`: `handoff |= crossfade_skips`, then `play_current()`.

`prev()` (`:1095-1106`): a jam guest sends `Cmd::Prev`. If position > 3 s, `seek_to(0)`. Else `back()`, then `play_current()`.

`toggle()` (`:1119-1137`): no index means nothing to do. A jam guest sends `Cmd::Toggle`. If `resume_at` is set (restored or held), start the play there, with `report = resume_counts`. Else Pause or Resume.

`seek_to(at)` (`:1108-1117`): when not loaded (`resume_at`), move the start point and the position. Else `AudioCmd::Seek`.

#### B4.3 Autoplay and radio continuation

- `top_up()` (`playback.rs:734-741`) runs when all of these hold: `autoplay`, no `radio_pending`, not a jam guest, no `fill`, `at_end()`, repeat is not All. It sends `ask_radio(current)` and records `radio_top_up = ask`.
- `ask_radio` (`:282-286`): `radio_asks += 1`, `radio_pending = Some(ask)`, `Req::Radio{seed, song_of, smart:false, mix, ask}`.
- `top_up` is called from `start_current` (`:681`), gapless advance (`:917`), `Finished` at the end, `skip_disliked`, `stop_untracked_gapless`, `fill_queue` (`collections.rs:504`), `toggle_shuffle`, and the radio response for a replaced queue.
- Backend radio (`backend.rs:1665-1685`): looks up the song version of the seed (a music video's radio is music videos; the song's radio is songs). Uses the list's `mix` if given, falling back to the song's radio.
- `Resp::Radio{smart:false}` (`responses.rs:490-514`):
  - Drop if `ask != radio_pending` (replaced). Clear `radio_pending`.
  - Drop if autoplay was turned off and this was the top-up (#648).
  - If the seed is no longer in the queue, `top_up()` for the new queue.
  - Otherwise `add_radio`. If `ended` and the queue grew, `next()`. Else, if not buffering, `prefetch_next()`.
- `RadioFailed` clears `radio_pending` (`:516-518`).
- **Start radio / clicking a song card** (`start_radio`, `playback.rs:256-279`):
  - If it is the playing song, `keep_current()` and the radio replaces what was to come.
  - Else `radio_pending = asks+1` (set before the start, so `top_up` does not race) and `play_for_radio`. Then `ask_radio(seed, mix)`.
  - With autoplay off, clicking a song plays it alone (`actions.rs:146-155`).
  - Hosting a jam, a clicked song is `play_now` (`actions.rs:135-143`).
  - `Action::Mix(first, mix)` is `start_radio` with a mix (`actions.rs:157`).

#### B4.4 Playlists still loading (fill)

`Action::Play` builds `page_fill` (`actions.rs:519-523`) when the playlist on screen is still receiving. `CollectionMore` calls `fill_queue` (`collections.rs:491-505`): `queue.fill_saved(...)` (keeps any queue undo in step). If `ran_out`, `next()`. Else if `was_at_end` and not buffering, `prefetch_next()`. Then `top_up()`. A play-from-card of a playlist not yet opened waits in `play_pending` and starts on its first page (`collections.rs:285-293`).

#### B4.5 Skip rules and error retry

- **PlayError** (`on_play_error`, `responses.rs:1058-1090`), only for the current generation:
  1. If `offer_backup_at` is set and `offer_backup_stream(at)` succeeds: open the backup-stream prompt and return (`playback.rs:504-515`). Conditions: backup stream not already on, prompt not dismissed, not a jam guest.
  2. **Account block**: the message contains "premium", or (signed out and "sign in", "age-restricted" or "confirm your age"). Stop on the song with a Premium or Sign-in toast. No skip (`account_block` `:1295-1304`).
  3. If there is a next song, not a jam guest, and `skip_streak < MAX_SKIPS (3)` (`:1234`): `skip_streak += 1`, toast "skipped", `next()`.
  4. Else `skip_streak = 0`, `ended = !has_next`, toast "failed".
  - `skip_streak` resets when a song actually starts (`responses.rs:137-140`) and on gapless advance (`playback.rs:892`).
- **Interrupted download** (`recover`, `playback.rs:485-502`): if `failure.offer_backup`, offer the backup stream. Else, while `recoveries < MAX_RECOVERIES (3)`, call `play_current_at(at, report=false)` (reopens a fresh stream at the same position). Else `hold_interrupted_track(at)` (paused there, `resume_at = at`) with a "disconnected" toast.
- **Disliked skip** (`skip_disliked`, `playback.rs:1068-1093`), from `Resp::Disliked` when `rating_settings.skip_disliked` is on and the generation still matches (`responses.rs:586-591`). Calls `next()` unless Repeat All with one entry and no fill. If nothing advanced, stop and hold at 0 with `ended = true`, then `top_up()`.
- **Hidden explicit**: `explicit_hidden(t)` blocks with a toast (`playback.rs:922-928`). The queue drops them (`drop_explicit`). `set_hide_explicit` re-filters and prefetches (`:983-992`).

#### B4.6 Gapless and preload

- **Prefetch** (`prefetch_next`, `playback.rs:1047-1053`): `Req::Prefetch` for `queue.upcoming()` unless that track is already staged. Called when buffering ends (`responses.rs:137-140`), on queue edits, after radio, after undo, and so on.
- **Gapless staging** (`stage_next`, `playback.rs:801-817`) on `AudioEvent::PrepareNext`. Requires: generation matches, gapless on, crossfade off, not a jam guest, engine started, no A-B loop. The next track comes from `gapless_next` (`:789-798`): the current track on Repeat One; None at the end of a filling playlist; else `upcoming`; never hidden explicit. It allocates a generation, sets `staged_gen` and `staged = StagedNext{after, generation, repeat_one, want_song, track, song}` (struct `mod.rs:2877-2884`), and sends `Req::StageNext`.
- **Keep valid** (`sync_staged`, `playback.rs:829-842`, every frame): drop the staged track (`ClearNext`) when it no longer matches the expected next track, repeat-one flag or song-version want, or when gapless, crossfade or jam state changed. `set_crossfade` and `set_gapless` clear it (`:767-779`). Loop actions clear it (`actions.rs:262-272`).
- **Advance** (`on_gapless_advanced`, `playback.rs:859-919`):
  - With a matching staged track: `queue.advance()` (unless repeat-one), `started`, `left_at_end`, adopt the generation, reset per-play flags, set `playing_as` from `staged.song` (`Resp::StagedSong` `responses.rs:783-790`). Then `Req::GaplessStarted`, media, art, lyrics, `top_up`, `prefetch_next`.
  - Without one, but `wanted_gen == generation` (a race with `clear_staged`): behave as if `Finished`.
  - If the queue cannot advance: `stop_untracked_gapless` (`:845-855`).

#### B4.7 Crossfade

There is no UI-side mixing. The engine fades on `Handoff` (`audio.rs:42-44`) and emits `Ending` before the end (`audio.rs:86-87`). Settings: `crossfade`, `crossfade_secs` (1..=12, default 5, `mod.rs:1356`, `CROSSFADE_MAX` `:1023`), `crossfade_skips` (manual Next also crossfades, `playback.rs:1062-1065`). Gapless staging is disabled while crossfade is on (`playback.rs:802`). The A-B loop end is kept clear of the crossfade point (`ab_loop.rs:96-102`).

#### B4.8 End of queue

`advance` returns false and playback stops (no `next()` play). `ended = true` lets the radio continue later (`responses.rs:54-57`, `:508-510`). With autoplay off nothing more happens. On Repeat All it wraps, except while filling.

#### B4.9 Offline and downloaded fallback

This is mostly in the backend. `start_playback` opens a downloaded file when one exists (`backend.rs:2611`, `downloads::open` at `backend.rs:2717`). `find_song_version` prefers a downloaded song file for a music video (`backend.rs:2620-2623`). `is_downloaded` is at `backend.rs:1077-1078`. `Download{for_video}` makes that music video play from the file (`actions.rs:330-335`).

The UI side covers offline kept playlists:

- `Action::PlayOffline` plays a kept playlist in saved order with shuffle ignored (`actions.rs:92-95`, `playback.rs:242-246`).
- The Downloads page checks files on a thread and then plays (`poll_offline_play`, `offline_playlists.rs:137-163`).
- The snapshot file is `offline-playlists.json` (`offline_playlists.rs:19`).
- The offline error screen offers Downloads (`responses.rs:835-839`).

#### B4.10 SponsorBlock skip

- `request_segments` (`playback.rs:995-1002`): when the `sponsorblock` setting is on and no segments are loaded, ask for the playing id.
- `skip_segments` (`:1006-1044`), every frame. Skipped when: setting off, jam guest, `resume_at` set, buffering, or not playing. Requires the segments' id to match the playing id, and at least 1.5 s since the last skip.
  - Uses the stream's `duration()`. Segments must `fit(duration)`. Segments containing the A-B loop start are excluded.
  - Finds a segment with `start <= pos < end - 0.3`. If none, schedules a repaint at the next segment start.
  - If an A-B loop is active and the skip passes its end, `loop_back`.
  - Else if the segment ends within 1 s of the end, call next (or replay on Repeat One).
  - Else `AudioCmd::Seek(seg.end)`.

#### B4.11 A-B loop (`src/ui/ab_loop.rs`)

- `AbLoop{id, start, end}` (`:17-22`), `MIN_LEN = 2 s` (`:13`).
- `loop_start_at` (`:66-71`) sets the start, drops an end closer than `MIN_LEN`, and seeks there.
- `loop_end_at` (`:73-90`) is clamped to `loop_latest()` = duration − crossfade×speed (only when the song is longer than two fades) − 0.5×speed (`:96-102`).
- `keep_looping` (`:114-138`), every frame:
  - Clears the loop when another song plays or the app is a jam guest.
  - Returns early while waiting to resume, buffering or paused.
  - Waits for 500 ms after a seek-back.
  - Seeks to the start when `position_smooth >= end`. Otherwise schedules a repaint for the end.
- `Finished` inside a loop replays from the start (`responses.rs:41-46`). `Ending` is ignored while looping (`:67`). No gapless staging while looping (`playback.rs:806-808`).

**Recommendation for B4 as a whole: move to Rust core.** On Android the decisions must keep running while the JS thread is suspended in the background:

- What plays next, autoplay and radio top-up.
- Skip, retry and backup-stream logic.
- Gapless staging and syncing, crossfade handoff.
- SponsorBlock and A-B loop enforcement.
- Sleep timer.
- The generation and `wanted_gen` bookkeeping.

A media-session service drives the player while the screen is off. The egui code already worked around the same issue for its tray state (the comment on `AudioCmd::SleepAt`, `audio.rs:58-60`, and the 250 ms polls in `mod.rs:2132-2136`).

Proposed core API: `Player::{play_list, play_shuffled, start_radio, next, prev, toggle, seek, set_repeat, toggle_shuffle, set_loop(a,b), clear_loop, set_sleep, ...}`, plus an event stream (`StateChanged`, `Toast(key, args)`, `NeedsBackupPrompt`, `PlayingAs`). The per-frame `logic` steps (`sync_staged`, `skip_segments`, `keep_looping`, `sync_sleep`, the `buffering` and `started` transition at `responses.rs:134-155`) become a core tick driven by the audio thread or a timer. TypeScript keeps only presentation: toasts (map the `tr!` keys to `locales/en-US`), the backup prompt dialog, and the Song/Video switch UI, which calls core commands.

### B5. Undo stack (`src/ui/undo.rs`)

**What can be undone** (`undo.rs:13-21`). There is **one** slot (`App.undo: Option<Undo>`, `mod.rs:929`), not a stack:

- `Queue(Saved)`: song removed from the queue, or queue cleared (`actions.rs:197-215`). Local only: no request (`into_req` returns None, `undo.rs:27`).
- `Unlike{targets, liked, was, send}`: unlike of one track, both versions, a selection, or a "Remove like" rating (`unlike_soon`, `undo.rs:80-103`).
- `Removal{id, rows}`: rows removed from your playlist (`remove_playlist_rows`, `actions.rs:489-504`; also unticking in the Add to playlist dialog, `collections.rs:90`).
- `Delete{id, card}`: playlist deleted (`delete_soon`, `undo.rs:144-151`).

**Deferred commit.** YouTube Music is told only when the undo is settled (`settle`, `undo.rs:58-65`, sending `into_req`: `Like`/`UnlikeBoth`/`LikeMany`/`RemoveRating`, `RemoveFromPlaylist`, `DeletePlaylist`). The UI is updated optimistically right away. Settle triggers:

- A new `toast_undo` replaces the old one, settling it first (`undo.rs:41-46`).
- Any plain `toast()` settles the pending undo, unless unlikes are pending; then the new message waits in `toast_after_unlike` (`mod.rs:1907-1916`).
- The toast expires: hold is `max(theme secs, 1.5)`, raised to at least 7 s while an undo exists (`toast_hold` `mod.rs:1919-1922`). Hovering the toast keeps it (`mod.rs:2104-2113`). On expiry, `settle()` (`mod.rs:2114-2119`). A repaint is requested every 1 s while an undo is pending, even when hidden (`mod.rs:2120-2123`).
- App exit: `settle_now` sends synchronously through `backend.request_now` (`undo.rs:69-76`, `mod.rs:2717`).
- Entering the mini player with pending unlikes (`actions.rs:810-813`).
- Signing out and switching channel settle it synchronously first (`settle_now` at `pages.rs:2514` before `Req::Logout`, `pages.rs:2555` before `Req::SwitchChannel`). Whatever is still pending when `Resp::LoggedIn` arrives is dropped without being sent (`responses.rs:1096`).
- A jam host replacing the queue drops a queue undo (`jam.rs:564-570`).
- Reordering the playlist settles its removal first (`settle_removal`, `undo.rs:180-184`, `actions.rs:383-385`).

**Undo** (`undo.rs:199-247`, from the toast button, Ctrl+Z `actions.rs:666`/`:690`, or `Action::Undo`):

- Queue: a jam guest gets a toast. `queue.restore(saved, playing_it)`. If the queue changed since, the toast says "queue changed" and nothing happens. If the fill's load is no longer live, `fill = None`. Then `jam::queue_came_back`. If waiting at the end and now there is a next song, `next()`; else `prefetch_next()`.
- Unlike: restore `liked` and the list rows (`lists.unlike_undone`).
- Removal: re-tick the dialog, `lists.put_back`.
- Delete: re-insert the card at its index, or reload the library.

**Interactions.**

- Re-liking a song whose unlike is pending cancels it through `undo()` (`actions.rs:280-282`, `:296-298`, `:55-57`).
- Rating a song inside a pending unlike splits it: the rated ones are kept, and the rest are sent now (`rating`, `undo.rs:126-140`).
- With the `ratings_unlike_notices` setting off, or the mini player busy, an unlike is sent immediately with no undo (`undo.rs:89-94`).
- Library reloads hide a pending-delete playlist (`responses.rs:350`) and pending removals (`lists.edits`).

**Recommendation: split.**

- **Rust core**: the queue undo (`Saved`/`restore`, already in `Queue`), and the "pending server mutation" ledger. The deferred request, its settle-on-exit guarantee and the optimistic list edits (`lists.edits`) must survive the JS runtime pausing and app kill. `settle_now` on exit should become a core `flush()` called from Android `onPause`/`onStop`.
- **TypeScript**: the toast, its timer (7 s minimum, hover hold), and the Undo button. These call `core.undo()` / `core.settle()`. Keep exactly one undo slot.

### B6. Resume within long tracks (`src/ui/resume.rs`)

**Where.** `Points(Vec<(id, secs)>)` (`resume.rs:18-46`). `LONG = 20 min` (`:8`), `MARGIN = 60 s` (`:12`), `KEPT = 200`, LRU-style, oldest first (`:15`).

**Behavior.**

- `note(id, at, duration)`: ignored if `at < 60`. Otherwise forget, then store only if `duration >= 1200` and `at + 60 < duration`. Trim to 200.
- `forget(id)` when the track plays to the end (`left_at_end`, `playback.rs:701-705`, on `Finished` and gapless advance).
- `note_where_left` (`playback.rs:690-698`) uses `left_from`, which is set once the play has actually started and the app is not a jam guest (`responses.rs:134-136`). It is skipped while buffering, with zero duration, or for a jam guest. It is called at every new start (`playback.rs:629`), at server-queue adopt (`:394`), at `skip_disliked` (`:1080`) and at save (`mod.rs:2711`).
- It is applied only when the play was **picked** (clicked, list played, queue jump), not on Next, autoplay or radio (`playback.rs:637`, `picked` doc `mod.rs:658-661`).
- Persisted as JSON in the `resume_points` key (`mod.rs:1207`, `:2712`).

**Recommendation: Rust core** (pure data plus a hook in `start`/`finish`). Persist it in the core's own store, not in app.ron (see B9).

### B7. Session resume across launches

**Saved on exit or periodic save** (`session_json`, `playback.rs:467-480`; written at `mod.rs:2707-2709` under the key `session`, `SESSION_KEY` `mod.rs:2736`). eframe calls `save` periodically and at exit. `Session` (`mod.rs:2833-2850`):

- `queue: Vec<Track>`: only 50 before and 150 after the current one (`queue.rs:127-130`, `:636-641`).
- `index`, `position_ms` (engine position), `duration_ms`.
- `listened_at`: now if playing, else the last value.
- `playing_as: Option<Track>`.
- `unshuffled: Option<Vec<id>>`: shuffle order, filtered to the kept songs.
- `mixed: Vec<id>`: Smart shuffle songs among the kept ones.

**Restored on start** (`App::new`, `mod.rs:1453-1456`, skipped under `YTM_SMOKE`), through `restore_session` (`playback.rs:336-355`):

- Parse. Bail if the index is out of range or the song is hidden explicit.
- `queue.adopt(queue, index, unshuffled)`, then `restore_mixed`.
- Re-create `playing_as` for the current generation.
- Set `duration_ms`/`position_ms` in the engine status.
- `resume_at = position`. Restore `listened_at`.
- `request_art`, `show_in_media`, `Req::Lyrics`.
- **No audio is loaded.** Play starts it at `resume_at` with `report = resume_counts` (false, so it is not reported again, `playback.rs:1127-1132`).
- **Resume on open** (setting `resume_on_open`): `resume_on_open_pending` is set if a position was restored (`mod.rs:1455`). It is consumed after the first frame's actions (`mod.rs:2026-2028`) and calls `toggle()` unless in a jam (`playback.rs:360-366`). It is cancelled if the app was opened with a deep link (`mod.rs:2018`).

**Cross-device pick-up** (`pick_up_queue` setting, default on):

- `sync_server_queue` (`playback.rs:371-381`, every frame from `mod.rs:2093`). Refreshes `listened_at` while playing. Asks `Req::ServerQueue` when idle (not playing, not buffering, not in a jam), signed in, and either never checked or refocused more than 60 s after the last check.
- `adopt_server_queue` (`:385-406`) adopts the queue when: the setting is on, idle, not hidden explicit, `watched_at > listened_at + 60`, and it is not the same current song. Then it notes where left, adopts, clears `playing_as`, `video_choice` and `queue_source`, sends `Stop`, holds at the start (`hold_at_start` `:410-418`, `resume_counts = true`), and shows a toast.

**Recommendation: Rust core.** The core should own `session.json`, written on each state change (debounced) and on `flush()`, not only on eframe's save. The restore runs in the core at init. TypeScript only decides "resume on open" timing around deep links. On Android, process death without a save callback is common, so save on every track change and pause.

### B8. Settings persistence (`app.ron` through eframe `Storage`)

All values are strings. Bools are `"1"`/`"0"` (helper `b`, `mod.rs:2566`). Loader: `let get = |k| storage.get_string(k)` (`mod.rs:1045`). "Default" is the value when the key is missing. **Bold** marks keys that affect playback or queue logic and so belong to the core settings set.

Read in `App::new` (line) and written in `save` (line):

| Key | Type | Default | Read | Written |
|---|---|---|---|---|
| `egui` | ron `(options:(zoom_factor:f))` | eframe | eframe | `mod.rs:2556` |
| **`volume`** | f32 0..1 | 0.8 (cube root if `log_volume` missing) | `main.rs:244-255` | `mod.rs:2558` (skipped with `YTM_MUTE`) |
| **`repeat`** | `off\|all\|one` | off | `mod.rs:1210-1214` | `:2565` |
| **`autoplay`** | bool | true | `:1221` | `:2567` |
| **`smart_shuffle`** | bool | false | `:1316` | `:2568` |
| `jam_name` | string | "" | `:1510` | `:2569` |
| `account_cache` | JSON `{name, avatar, playlists:[Card]}` | none | `:1513-1519` | `:2570-2575` |
| **`normalize`** | `Normalize::key` | Default | `:1222` | `:2576` |
| **`log_volume`** | bool | true | `:1223`, `main.rs:251` | `:2577` |
| **`pause_fade`** | bool | true | `:1224` | `:2578` |
| **`skip_silence`** | bool | false | `:1225` | `:2579` |
| **`pick_up_queue`** | bool | true | `:1128` | `:2580` |
| **`resume_on_open`** | bool | false | `:1129` | `:2581` |
| `keep_screen_on` | bool | false | `:1226` | `:2582` |
| **`high_quality`** | bool | true | `:1071`, `:1227` | `:2583` |
| **`backup_stream`** | bool | false | `:1072` | `:2584` |
| **`local_network`** | bool | false | `:1229`, `main.rs:259` | `:2585` |
| **`play_songs`** | bool | true | `:1233` | `:2586` |
| **`show_video`** | bool | false (or `YTM_VIDEO`) | `:1234` | `:2587` |
| `video_quality` | u32 in {1080,720,480,360} | 720 | `:1235` | `:2588` |
| `video_fill` | bool | false | `:1238` | `:2589` |
| `ambient_light` | bool | true | `:1241` | `:2590` |
| `animated_covers` | bool | false | `:1243` | `:2591` |
| `hide_search_videos` | bool | false | `:1246` | `:2592` |
| **`hide_explicit`** | bool | false | `:1074` | `:2593` |
| `ratings_player_button` | bool | true | `ratings.rs:45` | `ratings.rs:57-66` |
| `ratings_list_icons` | bool | true | `ratings.rs:46` | same |
| `ratings_dim_disliked` | bool | true | `ratings.rs:47` | same |
| **`ratings_skip_disliked`** | bool | false | `ratings.rs:47` | same |
| `ratings_confirm_unlike` | bool | true | `ratings.rs:48` | same |
| **`ratings_unlike_notices`** | bool | true (controls the unlike undo) | `ratings.rs:50` | same |
| `ratings_dislike_notices` | bool | true | `ratings.rs:51` | same |
| `ratings_unlike_hold_ms` | f32 200..3000 | 600 (legacy `ratings_unlike_hold_seconds` ×1000) | `ratings.rs:42-49` | `ratings.rs:67` |
| `list_sorts` | JSON | default | `mod.rs:1440` | `:2595` |
| `pinned_playlists` | JSON `Vec<String>` | [] | `:1206` | `:2596` |
| `podcasts` | bool | false | `:1080` | `:2597` |
| `comments` | bool | false | `:1081` | `:2598` |
| **`restricted_mode`** | bool | false | `:1076` | `:2599` |
| **`content_language`** | hl code | Locale default | `:1078` | `:2600` |
| **`content_country`** | gl code | Locale default | `:1078` | `:2601` |
| **`download_dir`** | path ("" = default folder) | "" | `:1061` | `:2602-2603` |
| **`download_folder_per_list`** | bool | false | `:1062` | `:2604` |
| **`download_lyrics`** | `FileLyrics` key | default | `:1063` | `:2605` |
| **`download_format`** | `FileFormat` key | default | `:1064` | `:2606` |
| **`download_opus_only`** | bool | false | `:1065` | `:2607` |
| **`output_device`** | `Destination` key | default | `:1255`, `main.rs:257` | `:2608` |
| `output_device_name` | string | "" | `:1256` | `:2609` |
| `language` | UI language ("" = system) | "" | `main.rs:213` | `:2610` |
| `auto_update` | bool | true | `:1261` | `:2611` |
| `update_channel` | `nightly\|stable` | from build version | `:1264-1266` | `:2612` |
| `window` | eframe geometry | eframe | `:1289` | `:2615-2630` |
| `mini_pinned` | bool | true | `mini.rs:583` | `mini.rs:764` |
| `mini_lyrics` | bool | false | `mini.rs:584` | `mini.rs:765` |
| `mini_lyrics_autohide` | bool | true | `mini.rs:585` | `mini.rs:766` |
| `mini_cover_bg` | bool | true | `mini.rs:586` | `mini.rs:767` |
| `mini_pill_extended` | bool | false | `mini.rs:587` | `mini.rs:768` |
| `mini_cover_blur` | f32 0..10 | 3.0 | `mini.rs:588` | `mini.rs:769` |
| `mini_cover_opacity` | f32 0..100 | 69 | `mini.rs:589` | `mini.rs:770` |
| `mini_window` / `mini_pill_window` / `mini_video_window` | JSON place | none | `mini.rs` | `mini.rs:771-776` |
| `close_to_tray` | bool | false | `:1267` | `:2631` |
| `autostart` | `Start` key | Off | `:1268-1271` | `:2632` |
| `tray_click_plays` | bool | false | `:1272` | `:2633` |
| `mini_x11` | bool | false | `:1274` | `:2634` |
| `song_notifications` | bool | false | `:1280` | `:2635` |
| `start_page` | `START_PAGES` key | home | `:1085` | `:2636-2637` |
| `sidebar_collapsed` | bool | false | `:1290` | `:2638` |
| `last_version` | version | none | `:1299` | `:2640-2642` |
| `update_seen` | version | none | `:1293` | `:2643-2645` |
| `discord_enabled` | bool | true | `:1048` | `:2646` |
| `discord` | JSON `discord::Prefs` | default | `:1110` | `:2647` |
| `remote_enabled` | bool | false | `:1049` | `:2648` |
| `default_theme` | legacy bool | — | `:1329` | `:2649` (always "0") |
| `appearance` | light/dark/system | default | `:1332` | `:2651` |
| `custom_accent` | `AccentSource` key | default | `:1333` | `:2652` |
| `theme` | preset id | `preset::DEFAULT_ID` | `:1329` | `:2655` |
| `font` | font choice | "" | `:1047` | `:2658` |
| `accent_controls` | bool | false | `:1334` | `:2660` |
| `anim_bg` | bool | true | `:1335` | `:2661` |
| `queue_width` | f32 300..720 | 340 | `:1391` (`shell.rs:2694`) | `:2662` |
| `bg_speed` | f32 factor | 1.0 | `:1336` | `:2663` |
| `bg_brightness` | f32 0.5..2.0 | 1.0 | `:1337` | `:2664` |
| `anim_speed` | f32 1..4 or `off` | 1.0 | `:1338` | `:2665` |
| `flat_bg` | bool | false | `:1339` | `:2666` |
| `flat_color` | `#rrggbb` | none | `:1340` | `:2667-2669` |
| `glass_on` | bool | true | `:1341` | `:2670` |
| `classic_titlebar` | bool | false | `:1342` | `:2671` |
| `reactive_bg` | bool | true | `:1343` | `:2672` |
| `visualizer` | bool | false | `:1344` | `:2673` |
| `dim_bright` | bool | true | `:1345` | `:2674` |
| `smooth_scroll` | bool | true | `:1346` | `:2675` |
| `seek_knob_always` | bool | false | `:1347` | `:2676` |
| `centered_search_bar` | bool | false | `:1348` | `:2677` |
| `time_left` | bool | false | `:1349` | `:2678` |
| **`sponsorblock`** | bool | false | `:1350` | `:2679` |
| **`download_liked`** | bool | false | `:1191` | `:2680` |
| **`kept_downloaded`** | JSON `Vec<String>` playlist ids | [] | `:1192` | `:2681` |
| **`gapless`** | bool | true | `:1351` | `:2682` |
| **`crossfade`** | bool | false | `:1352` | `:2683` |
| **`crossfade_secs`** | u32 1..12 | 5 | `:1356` | `:2684` |
| **`crossfade_skips`** | bool | false | `:1355` | `:2685` |
| **`eq`** | bool | false | `:1357` | `:2686` |
| **`eq_gains`** | 10 comma-separated dB, clamped to ±`eq::MAX_DB` | flat | `:1358` (`parse_gains` `:1026-1033`) | `:2687` |
| **`eq_no_clip`** | bool | true | `:1359` | `:2688` |
| **`crossfeed`** | `Crossfeed` key | default | `:1361` | `:2689` |
| **`mono`** | bool | false | `:1362` | `:2690` |
| **`balance`** | i8 −100..100 | 0 | `:1363` | `:2691` |
| **`tempo`** | bool (speed button on) | false | `:1365` | `:2692` |
| **`keep_pitch`** | bool | true | `:1367` | `:2693` |
| **`reverb_room`** | `RoomSize` key | default | `:1370` | `:2694` |
| `show_roman` | bool | true | `:1406` | `:2695` |
| `show_trans` | bool | true | `:1407` | `:2696` |
| `quick_lyric_scroll` | bool | false | `:1408` | `:2697` |
| `lyrics_full_rate` | bool | false | `:1409` | `:2698` |
| `lyric_providers` | CSV, `d_` prefix = off | all, NetEase off | `lyric_prefs.rs:41-67` | `lyric_prefs.rs:93` |
| `lyric_lang` | lang | `en` | `lyric_prefs.rs:71` | `:94` |
| `lyric_offset` | f32 | 0 | `lyric_prefs.rs:69-72` | `:95` |
| `lyric_trim_word` | f32 | 0 | same | `:96` |
| `lyric_trim_line` | f32 | 0 | same | `:97` |
| `lyric_scale` | f32 clamped | 1.0 | `lyric_prefs.rs:75` | `:98` |
| `lyric_weight` | weight key | none | `:76` | `lyric_prefs.rs:99` |
| `lyric_deco_scale` | f32 0.6..2.0 | 1.0 | `:77` | `:100` |
| `lyric_look` | preset id | none | `:79` | `:101` |
| `lyric_song_offsets` | JSON map id→f32 | {} | `:80-83` | `:102` |
| `lyric_pins` | JSON map id→provider | {} | `:84-87` | `:103-104` |
| `np_art` | bool (Now playing opens on Art) | false (Lyrics) | `mod.rs:1388` | `:2703` |
| **`session`** | JSON `Session` | none | `:1453` | `:2707-2709` |
| **`resume_points`** | JSON `Points` | empty | `:1207` | `:2712` |

Not persisted, by design: speed (1× each launch), transpose, reverb amount, the sleep timer (`mod.rs:824-839`), and the Song/Video choice.

Data-dir files outside app.ron:

- `home.json` (`mod.rs:2821`, written `:2797-2818`, read `:1521-1527`).
- `offline-playlists.json` (`offline_playlists.rs:19`).
- Hotkeys (`hotkeys::State::new(data_dir)`, `mod.rs:1100`).
- App icon (`appicon::load`, `mod.rs:1050`), renderer and rtss (`mod.rs:1053-1054`).
- Sidebar width (`shell.rs:502-510`).
- Downloads index (`downloads::init`, `mod.rs:1059-1066`), last.fm and ListenBrainz credentials (`mod.rs:1067`, `:1075`).

**Recommendation.**

- **Rust core**: the bold keys, as a typed `CoreSettings` struct, plus `session`, `resume_points`, `kept_downloaded` and `download_liked`. The core persists them itself (JSON in the app's files dir) and exposes get and set over FFI, applying side effects on set. The side effects currently live in UI setters: `set_crossfade`/`set_gapless` clear staged (`playback.rs:767-779`), `set_hide_explicit` re-filters the queue (`:983-992`), `set_show_podcasts`/`set_locale` re-request (`:956-981`), `set_local_network` (`:939-949`).
- **TypeScript** (AsyncStorage or MMKV): theme and appearance, mini player, window, tray, autostart, lyric display prefs, `np_art`, `queue_width`, `pinned_playlists`, `list_sorts`, Discord, `remote_enabled`, update channel.
- Desktop-only keys with no Android meaning, to drop: `window`, `mini_*`, `close_to_tray`, `autostart`, `tray_click_plays`, `mini_x11`, `classic_titlebar`, `sidebar_collapsed`, `egui`, `font`, `discord*`, `remote_enabled`.
- Lyric source order and pins are shared with downloads (`p.share()`, `mod.rs:1414`). Push them to the core too.

### B9. Liked songs and library caches

- **`liked: HashSet<String>`** (`mod.rs:623`): the source of truth for hearts.
  - Rebuilt from the Liked Music playlist (`LIKED_MUSIC = "LM"`, `lists.rs:12`) on its first page or whole copy (`collections.rs:274-279`), and extended page by page (`:305-310`).
  - Loaded at startup (`mod.rs:1441`), on refocus when ratings are stale (`mod.rs:1961-1964`), and after rating failures.
  - Optimistic update in `set_liked` (`collections.rs:196-213`), which also edits the cached list (`lists.set_liked`) and triggers kept-downloaded for Liked Music.
  - `heard_liked` checks both the listed track and its stand-in (`playback.rs:126-128`).
- **`ratings`** (`ratings.rs`): per-song rating cache with rounds, invalidated or confirmed by responses (`responses.rs:567-660`).
- **`lists: Lists`** (`lists.rs`): LRU of opened albums and playlists with load numbers, streaming pages, `complete`, and pending edits (`lists.edits`: adds, removals, likes, moves) reconciled on reload. `keep_lists` pins the page shown and the playing source (`collections.rs:482-488`).
- **Library**: `library`, `sidebar_cache` (from `account_cache`), and `HomeCache`.
- On sign-in change, everything above is cleared (`responses.rs:1094-1165`).

**Recommendation.**

- **Rust core**: `liked` and `Lists` with `edits`. They feed hearts, kept downloads and queue fills, and must match the server through optimistic edits and undo. The core emits "liked set changed" and "list changed (id)" events.
- **TypeScript**: page and view caches (home, explore, search results), which can stay JS-side and be fetched through core requests.

### B10. Scrobbling triggers (`integrations.rs:204-288`)

Runs every frame (`mod.rs:2092`) when Last.fm or ListenBrainz is connected.

- The track is `heard_song()`: the song version over its music video (`playback.rs:143-145`). It runs only while playing and not buffering.
- Per generation: the first frame sends "now playing" and records `scrobble = (generation, due)`.
- The scrobble fires once when `due` = `duration >= 30 s && pos >= min(duration/2, 240 s)`.
- `timestamp` = now − pos/speed.
- A swap or resume of the same play (`report=false`) carries the scrobble state to the new generation (`playback.rs:654-659`), so it is not scrobbled twice.
- An empty artist skips it.

**Recommendation: Rust core.** It must run in the background service, driven by the position tick. Sign-in flows (`lastfm_sign_in`, `listenbrainz_connect`, `:290-332`) can stay as TypeScript screens calling core functions.

### B11. Jam (listen together) sync hooks (`src/ui/jam.rs`)

Hooks into player logic:

- `jam::tick` every frame (`mod.rs:2029`, `jam.rs:255-272`). A host sends state and ticks (`host_send` `:382-423`, which hashes a window of the queue, BEFORE/AFTER around the index). A guest catches up (`guest_follow` `:740-757`, `sync` `:688-738`: loads at the host position plus a learned load latency, seeks with `SeekLive` when drift exceeds `MAX_DRIFT`).
- A guest's state replaces the queue directly (`apply_state` `:651-671`), clearing shuffle, `fill` and pending plays.
- `guest_action` (`:790-815`) turns guest actions into `jam::Cmd` requests or toasts. `next`, `prev` and `toggle` also redirect (`playback.rs:1056-1058`, `:1096-1098`, `:1124-1126`).
- `host_entry` (`:497-507`) tags host-added entries. `reorder` (`:533-556`) applies the "By listener" round-robin (`by_listener` `:589-612`). `queue_replaced` and `queue_came_back` (`:558-581`) are called from `start_queue`, `start_radio`, `play_shuffled` and undo.
- Host handling of guest commands (`host_request` `:434-495`): adds go after other guests' songs and ahead of autoplay (respecting `hide_explicit` and the `GUEST_WAITING` cap), Next, Toggle, Skip, Prev, Seek, Jump.
- Jam effects on the player:
  - Jam guests do not use: autoplay, smart shuffle, SponsorBlock, the sleep timer (cancelled, `playback.rs:434`), gapless, A-B loop, or the resume points.
  - In any jam (guest or host), the app does not use song versions or the Song/Video switch.
  - Normal tempo is forced in a jam (`sync_tempo`).

**Recommendation: Rust core** for the jam session, host/guest sync and `by_listener` order. These are tightly coupled to `Queue` and generations, and must run in the background. TypeScript keeps the lobby and room screens and the order chips (`order_row` `:615-633`) as views that call core commands.

### B12. Sleep timer

- `Sleep::{At(Instant), SongEnd}` (`mod.rs:2855-2858`), not persisted. The menu offers Off, 15, 30, 45 and 60 min, and End of song (`nowplaying.rs:2451-2476`).
- `set_sleep` (`playback.rs:421-428`) sets `audio.status.stop_at_end` for SongEnd and sends `AudioCmd::SleepAt(Some(at))` for At.
- The engine pauses at the time even with the UI idle (`audio.rs:58-60`).
- `sync_sleep` (`playback.rs:432-451`) cancels the timer in a jam. When At has passed and a song is still buffering, it cancels that load and holds at the position (the engine's pause would not stop a pending start).
- SongEnd: `stop_at_end` stops crossfade `Ending` from firing (`audio.rs:149-152`). On `Finished`, `sleep_at_song_end` (`playback.rs:455-465`) advances (or stays on Repeat One or at the end) and holds the next song at its start, paused.

**Recommendation: Rust core.** It is already half in the engine. Move `sleep_at_song_end` and the buffering cancel there too. TypeScript keeps the menu.

### B13. Media-session updates

These are covered in Part A ("OS media controls"). The decisions about what to show are UI-side:

- What to show: `shown` = carried stand-in or the listed track. Art is always the listed track's (`playback.rs:709-719`).
- When: start, gapless advance, `PlayingAs`, restore, hold, jam.
- Per-frame sync of play state, position (`resume_at` or the engine), length and modes (`mod.rs:1978-1991`).
- The Direct path for play and pause (`media.rs:39-77`).

**Recommendation.** On Android this becomes a `MediaSessionService` (Media3 or `react-native-track-player`-style) owned natively. The decision part (which metadata, which position, whether controls go straight to the engine) should be in the Rust core, emitted as a `MediaState{title, artist, album, art_url, duration, position, playing, buffering, shuffle, repeat, can_direct}` snapshot. A thin Kotlin bridge pushes it to the MediaSession. Inbound media buttons map to core commands (Play, Pause, Toggle, Next, Prev, Seek, SetShuffle, SetRepeat), mirroring `responses.rs:85-129`.

### B14. Downloads triggers

- Manual:
  - `Action::Download` (`actions.rs:330-335`): `for_video` is set when the song version of a music video is playing, so the video plays from the file.
  - `Action::DownloadMany` (`:336-338`): a large one gets `Resp::ConfirmDownload`, then a dialog, then a resend with `confirmed:true` (`dialogs.rs:353`).
  - Delete (`:339`). Cancel (`:340-346`, also turns off keep-downloaded).
- **Kept downloaded** (`collections.rs:340-479`): Liked Music by `download_liked`, other playlists by `kept_downloaded`.
  - Triggers: turning it on (`keep_downloaded` `:356-379`), at launch (`load_kept_downloaded` `:395-402`, `mod.rs:1442`), on each complete load of the list (`load_done` `Done::Kept`, `:325`), when liking songs (`set_liked` to `download_kept(LIKED_MUSIC)`, `:198-200`), and when adding to a kept playlist (`add_to_playlist` `:77-83`).
  - `download_kept` de-duplicates. Liked Music is always `confirmed`; other lists ask when the download is large. Checks are serialized per list through `kept_pending` and `kept_followup` (`:445-479`). `kept_now` commits a newly turned-on list after its first check (`:382-391`).
  - Deleting a playlist cancels its kept download (`responses.rs:1026-1028`). Signing out clears the kept state (`responses.rs:1133-1139`).
- Progress and toasts: `on_download_runs` (`responses.rs:941-979`).

**Recommendation: Rust core** for the kept-downloaded policy (`kept_pending`, `kept_followup`, `kept_asking`, the triggers on list load and like). It is policy over core data and must run headless, for example for downloads continuing in a WorkManager or foreground service. TypeScript keeps the confirmation dialog (core emits `NeedsConfirm`, TS answers `confirm(id)`) and the progress UI.

### B15. Other per-frame UI-side timers and logic worth noting

- The buffering-to-started transition (`responses.rs:134-155`): sets `left_from`, clears `buffering` and `skip_streak`, and prefetches. **Move to core.**
- Toast expiry and undo settle (`mod.rs:2102-2123`), covered in B5.
- Sorted-playlist reload timers (`responses.rs:156-169`, `mod.rs:1970-1972`). Keep in TS, or in the core with the lists.
- Search suggestion debounce (`responses.rs:170-184`). Keep in TS.
- Ratings refresh on refocus (`mod.rs:1961-1964`). Map to the app foreground event.
- Keep-awake (`mod.rs:1995-2000`). On Android this becomes a wake lock or keep-screen-on for video, in TS or Kotlin.
- Song notifications (`integrations.rs:116-162`). Superseded by the MediaSession notification.
- Discord and Stream Deck. Desktop-only, so drop them.
- Dev hooks `YTM_*` (`dev.rs`, `mod.rs:1450-1532`, `responses.rs:141-154`). Drop them.

### Summary of recommendations

| Item | Move to Rust core | Keep in TS |
|---|---|---|
| Queue model, fill, history | Yes (`queue.rs` as is, plus tests) | Rendering, drag gestures |
| Repeat | Yes | Buttons |
| Shuffle and Smart shuffle | Yes (`shuffle.rs` as is, plus tests) | Button |
| Play, next, prev, autoplay, radio, skip, retry, gapless, crossfade, SponsorBlock, A-B loop, generations | Yes (new `Player` around `playback.rs` and the `pump` event handling) | Backup prompt, Song/Video switch view |
| Undo | Queue snapshot and pending-mutation ledger, flush on pause | Toast, timer, button |
| Long-track resume points | Yes | none |
| Session save and restore, server-queue pick-up | Yes (own file, save on change) | Resume-on-open vs deep-link ordering |
| Settings | Playback, audio, download, content keys (bold in B8) | Theme, layout, lyric display |
| Liked set, lists cache and edits | Yes | Page caches |
| Scrobbling | Yes | Sign-in screens |
| Jam | Yes | Lobby and room UI |
| Sleep timer | Yes (finish moving it) | Menu |
| Media session | State snapshot plus command mapping in core, Kotlin MediaSession bridge | none |
| Kept downloads policy | Yes | Confirm dialog, progress |

---

## 10. Translations

### 10.1 How the desktop app does it (`src/i18n.rs`)

- **Catalogs.** The catalogs are Fluent (`.ftl`) files in `locales/<locale>/`, compiled into the binary by `fluent_templates::static_loader!`. The fallback language is `en-US` (src/i18n.rs:20-27).
- **Bidi isolation is off.** `set_use_isolating(false)` (src/i18n.rs:25), because the isolation marks would draw as boxes. RTL ordering is handled by `src/bidi.rs` (the Unicode bidi algorithm puts words in display order, because egui shapes one font run at a time), and by `crate::i18n::rtl()`, which mirrors some layout (src/i18n.rs:96-98; src/ui/widgets.rs:43, 207).
- **`tr!` macro** (src/i18n.rs:226-234):
  - `tr!("id")` gives `i18n::text(id)`, a `&'static str` that is looked up once per run, leaked and memoized in a `HashMap`, so it is cheap every frame (src/i18n.rs:179-190).
  - `tr!("id", name = value, ...)` gives `i18n::format(id, args)`, a `String`, with Fluent variables and plural selectors (src/i18n.rs:193-196). Example: `likes-removed = { $count -> [one] Removed { $count } like *[other] Removed { $count } likes }` (locales/en-US/toasts.ftl; test at src/i18n.rs:336).
  - Ids must be string literals. A unit test walks `src/` for every `tr!("` and asserts that each used id exists in `locales/en-US`, that every en-US id is used (except `language-name`), and that no id is defined twice (src/i18n.rs:237-296).
  - Two id families are built at runtime and added to the test by hand: `content-language-<code>` and `content-country-<code>` (src/i18n.rs:258-260, 163-169; src/locale.rs:32).
- **Picking the language** (src/i18n.rs:76-160):
  - `init(picked)` runs **once at start**. The order is: the Settings pick if offered, else the first system locale that is offered (exact match, else same primary language), else `en-US`.
  - `zh-Hant`, `zh-TW`, `zh-HK` and `zh-MO` map to `zh-TW`, and other `zh` maps to `zh-CN` (src/i18n.rs:138-147).
  - A change in Settings › General › Language therefore applies **after a restart**. Settings shows a "restart needed" reason when `resolve(picked) != current()` (src/ui/pages.rs:2209).
- **`LANGUAGES`** (src/i18n.rs:41-63) has 21 entries in picker order. Each pairs a UI locale with the lyrics-translation code: en-US/en, es-ES/es, de-DE/de, ja-JP/ja, fr-FR/fr, pt-BR/pt, pt-PT/pt-PT, ru-RU/ru, it-IT/it, nl-NL/nl, pl-PL/pl, uk-UA/uk, tr-TR/tr, ar/ar, hi-IN/hi, id-ID/id, vi-VN/vi, th-TH/th, ko-KR/ko, zh-CN/zh-CN, zh-TW/zh-TW. The same list feeds the lyrics translation picker (`lyrics_name`, src/i18n.rs:157-160; used at src/ui/nowplaying.rs:2498).
- **Helpers to port:**
  - `name(locale)` gives the language's own name (`language-name` in each `app.ftl`).
  - `decimal(n)` turns "1.5" into "1,5" for de, es, fr, id, it, nl, pl, pt, ru, tr, uk and vi, because Fluent always prints a point (src/i18n.rs:107-115; used at src/cache.rs:146 and src/ui/pages.rs:1524).
  - `rtl()` is true for ar, fa, he, ur, ps, sd, ug, ckb, dv and yi.
  - `current()` is also passed to the sign-in webview and Turnstile (src/login.rs:93, src/turnstile.rs:70) and decides CJK font fallback order (src/theme.rs:1441).
- **Pseudo-locale.** With `YTM_PSEUDO_LOCALE=1`, every message is accented, bracketed and padded with `~` to about 140 % of its length, to test truncation (src/i18n.rs:65-68, 205-212). Keep this as a dev flag in the port.
- **YouTube Music's own text** (titles, names, shelf titles) is not translated. The exception is `browse_label` (src/ui/pages.rs:687-738), which maps 45 known English category and shelf titles ("Moods & genres", "Chill", "K-Pop", "Throwback", …) to `nav-`, `mood-`, `genre-` and `home-` ids. Anything else is shown as it comes.

### 10.2 The catalog files (`locales/en-US/`, the source)

Every language folder has the same 18 files. Messages missing from a language fall back to English, and a language may not define ids that English lacks (test at src/i18n.rs:298-325).

| File | Ids (en-US) | Id prefixes | Content |
|---|---|---|---|
| `app.ftl` | 1 | `language-` | `language-name`, the language's name in itself |
| `activity.ftl` | 43 | `status-` | Status messages and notifications |
| `browse-categories.ftl` | 45 | `genre-`, `mood-`, `home-` | YTM category labels (`browse_label`) |
| `content-locales.ftl` | 192 | `content-` | Language and country names for the Song info pickers |
| `details.ftl` | 37 | `backend-`, `ui-`, `nav-`, `login-`, `audio-`, `status-` | Backend error texts, offline text and similar |
| `dialogs.ftl` | 48 | `dialog-` | Dialog titles, buttons and bodies |
| `features.ftl` | 31 | `comment-` | Comments panel |
| `interface.ftl` | 92 | `ui-` | Shared labels, list actions, menus |
| `jam.ftl` | 63 | `jam-` | Listen together |
| `navigation.ftl` | 64 | `nav-`, `link-` | Navigation, library, browsing, link handling |
| `player.ftl` | 72 | `player-` | Player bar, Now playing, mini player |
| `presence.ftl` | 42 | `discord-` | Discord presence (desktop-only; can be omitted on Android) |
| `settings.ftl` | 494 | `settings-` | Settings categories, sections, rows, descriptions |
| `settings-extra.ftl` | 19 | `extra-` | Extra settings options |
| `status-details.ftl` | 45 | `status-`, `discord-` | Detailed status lines |
| `toasts.ftl` | 39 | `recognize-`, `airplay-`, `cast-`, `likes-` | Toasts |
| `transfer.ftl` | 149 | `transfer-` | Spotify transfer |
| `window.ftl` | 53 | `window-`, `ui-`, `palette-`, `widget-` | Window, palette, widget texts |

That is about 1,529 en-US message ids in total. The 20 other languages are ar, de-DE, es-ES, fr-FR, hi-IN, id-ID, it-IT, ja-JP, ko-KR, nl-NL, pl-PL, pt-BR, pt-PT, ru-RU, th-TH, tr-TR, uk-UA, vi-VN, zh-CN and zh-TW. Most are partial: the en-US `settings.ftl` has 553 lines, against 429-502 in the others, and those use English for the rest. Translator notes are `#` comments above each message, and a file's description is its `###` header. TRANSLATING.md has the contributor rules.

The id prefix tells which screen a message belongs to. The prefix does not always match the file name (for example `nav-` ids in `details.ftl`, or `ui-` ids in `window.ftl`), so look ids up by id, not by file.

### 10.3 Plan for the port

1. **Reuse the `.ftl` files unchanged.** Copy or symlink `locales/` into the RN bundle and load them with `@fluent/bundle` plus `@fluent/langneg`. The id set stays one source of truth, shared with desktop. Set `useIsolating: false`, as on desktop, but test on Android: its text stack handles bidi natively, so the isolation marks may be harmless there, unlike in egui.
2. **A `tr(id, args?)` function** with the same semantics:
   - Memoize the no-args lookups.
   - Fall back to en-US, then to the id itself.
   - Apply `decimal()` where desktop does, or use `Intl.NumberFormat`, which covers it, though check that it gives the same result.
   - Plurals come from Fluent's CLDR rules, the same on both platforms.
3. **Port the id-coverage test.** A Jest test should scan `src/**/*.tsx?` for `tr("…")` literals and assert the same three invariants against `locales/en-US`. Desktop's test asserts that every en-US id is *used by the Rust code*, so ids that exist only for desktop features (Discord, tray, title bar, palette) will look unused in the RN scan. Either share a list of known platform-only ids, or check "used by Rust or RN".
4. **New strings** for phone-only UI (tab bar labels if they differ, PiP, notification actions, permission prompts) go into `locales/en-US/` under existing prefixes, in American English, as AGENTS.md requires. Add them to a new `mobile.ftl` only if the desktop test is taught to ignore it.
5. **Language selection.** Desktop applies a change only after a restart, because egui lays out once. RN can re-render live. Keep the same resolution order: the Settings pick, then the system locales via `expo-localization` `getLocales()`, then en-US, with the same zh mapping. Decide whether to switch live (better on a phone) or keep restart parity. This is a product decision; see §11.
6. **RTL.** Arabic is shipped. Desktop does not mirror the whole layout (it only reorders words and right-aligns some text, src/ui/widgets.rs:43, 207). On Android, `I18nManager.forceRTL` would mirror everything. For parity, keep `allowRTL(false)` and mirror only where desktop does, or treat full mirroring as a deliberate improvement.
7. **Known hard-coded English** to fix while porting: the " (you)" suffix in the jam member list (src/ui/jam.rs:986), and any string the pseudo-locale run shows unbracketed.
8. **Content locale.** The `content_language` and `content_country` settings (`hl`/`gl` sent to YouTube Music, src/ui/mod.rs:1078, 2600) are separate from the UI language and live in the Rust core.

---

## 11. Porting risks and open decisions

### 11.1 The five hardest parts to port faithfully

1. **The karaoke renderer (§6).** About 4,300 lines are a port of Better Lyrics' engine to a custom painter, driven by roughly 80 `LyricStyle` theme knobs across 29 presets. The fidelity-critical pieces:
   - the clock with look-ahead offsets (150 ms word-synced, 115 ms line-synced) and the `TIME_JUMP` seek detection;
   - the per-word sweep gradient (`SWIPE_START`/`SWIPE_END` stops over 1.6× the word's duration);
   - per-letter wave motion with emphasis on held words;
   - glow images cached per word;
   - opacity and blur ladders by distance from the active line;
   - the scroll curve `SCROLL_EASE (0.86, 0, 0.2, 1)` with early scroll, and the 25 s resume after a user scroll;
   - instrumental "note" breaks.

   In Skia this needs glyph-level drawing (`TextBlob.MakeFromRSXform` or `drawGlyphs`), all per-frame math on the UI thread (Reanimated frame callbacks), shaped glyph runs cached once per layout, and blurred lines and glows cached as pictures. RN `Text` cannot do it, and a JS-thread implementation will not hold 60 fps. Text shaping must match too: line wrapping, CJK, RTL lyrics and Inter at weight 800.

2. **The data-driven theme engine (§7.2) with egui's color and motion semantics.** Twenty-nine JSON presets feed a schema of six big structs (`Background`, `LyricStyle`, `CoverStyle`, `NowPlayingStyle`, `Chrome`, `AppStyle`) with hundreds of fields and fallbacks. No code may branch on a theme id.
   - Every component must read its geometry from the resolved preset object: row heights, radii, nav styles (Pill, Bar, Accent, …), floating vs docked bar, glass flags, menu pop, spring easing.
   - The helpers have to be reproduced exactly: `glass()`, `panel()`, `shade()`, `corner()`, premultiplied `with_alpha`, the accent sources, the cover-color extraction (art.rs), and `readable()`/`readable_dim()`.
   - The global duration formula `written × 0.65 / anim_speed × fade` has to be reproduced exactly as well.
   - Any one-off constant in React Native drifts from desktop. Port the preset structs and their defaults first, ideally by generating TS types from Rust with serde and `ts-rs`, or by resolving presets in Rust and passing a resolved token object over FFI.

3. **Glass and blur over a live shader background, at phone frame rates (§6, §7.4.17).**
   - The Kawarp background is a full-screen fragment shader: 4 simplex noises per pixel, crossfading 1.4 s between two 64×64 blurred covers, with an audio-reactive zoom.
   - On top sit frosted panels: dual-Kawase blur of what is behind them, then saturation and contrast, with a rounded-rect SDF mask. These are the sidebar band, the player bar, Now playing panels, the resume button, the instrumental chip and dialogs.
   - On Android this works only if the background and every frosted surface are composited in one Skia canvas (`BackdropFilter` + `Blur` + `ColorMatrix`). A native `BlurView` (expo-blur) over a Skia view will not frost the animated shader the same way.
   - Plan for half-resolution rendering, 30 fps while idle (desktop also drops to 30 fps on Now playing, mod.rs:2124-2146), and freezing the warp while paused, as desktop does.

4. **App logic living in the immediate-mode UI layer (§9).** The queue model, shuffle and Smart shuffle (an exact dithered artist-spread algorithm with tests), playback decisions (autoplay and radio continuation, gapless staging, skip and retry, SponsorBlock, A-B loop, generations), undo with a pending-mutation ledger, long-track resume, session restore, jam sync (all of it in `src/ui/jam.rs`), kept-downloads policy, the sleep timer and media-session state all live in `src/ui/`. Much of it runs as per-frame checks inside `App::update`. Re-implementing any of it in TypeScript would make behavior diverge.
   - Move it into a headless Rust `Player`/`Library` service first, with the existing tests, then expose commands plus a state snapshot or event stream over FFI.
   - This is also what an Android foreground service and MediaSession need: playback must continue with the UI process idle or killed.
   - Persisted settings: `app.ron` keys (§9, B8) split into core-owned and UI-owned keys.

5. **Now playing layout and motion on a phone (§3), and pointer-only interactions everywhere.**
   - Now playing is a continuously interpolated layout: the cover glides between column and panel positions, panel and art visibility cross-fade on staggered ease-outs, tabs cross-fade with an 18-pt rise, portrait/landscape classification has hysteresis, and there are five layout variants (Split, LyricsOnly, CoverHero, Corner, fs_corner) chosen by theme and size.
   - On a portrait phone the stacked layout's 600-pt panel reservation (`portrait_panel`, nowplaying.rs:890-918) shrinks the cover to 100 pt whenever a panel is open. That needs a phone-specific rule that still looks "the same".
   - Desktop also relies on hover and pointer affordances with no touch equivalent:
     - the hover-revealed header chips and row hearts;
     - card play buttons that rise on hover;
     - right-click menus everywhere;
     - drag rows onto sidebar playlists;
     - mouse-wheel seek and volume on covers;
     - Ctrl/Shift multi-select.

   Each must become an explicit touch design (long-press menus, always-visible chips, a selection mode, long-press drag) without changing what the action does.

### 11.2 Other notable risks

- **Fonts.** The bundled families are Inter (Light, Regular, Medium, SemiBold, ExtraBold), Figtree, DM Sans, Google Sans Flex and Instrument Sans, plus `lucide.ttf`. Presets pick a family and weight slots; "bold" is ExtraBold. React Native font loading by family name and weight number must map to those exact files (§7.3). CJK and other scripts fall back to system fonts. On desktop the fallback order follows the UI language (src/theme.rs:1436-1450). On Android, use system fallback and accept small metric differences.
- **Scale.** 1 pt = 1 dp makes desktop sizes large on a phone: the 86-pt player bar, 180-pt cards, the 56-pt row stride. Each section gives the phone adaptation. Don't apply a global scale factor; that would break parity of everything else.
- **Video.** Music-video mode, PiP and video-derived backgrounds (§3.8, §3.11) need a native video surface (ExoPlayer/Media3) whose frames also feed the 64×64 backdrop at most 4 times a second. That is a native module, not JS.
- **Desktop-only Rust modules** must not be linked into the Android core, or must be stubbed: titlebar, tray, autostart, hotkeys, Discord, Stream Deck, AirPlay/Chromecast discovery (re-evaluate; Android has its own Cast SDK), RTSS, backdrop and app icon.

### 11.3 Decisions to make before building

1. Phone rule for the Now playing stacked layout: the panel minimum and the cover size with a panel open (§3.2).
2. Navigation: bottom tabs (Home / Explore / Library / Listen together) plus a search route. Is forward history dropped? (§1.6, §1.13)
3. The language switch: live, or restart parity (§10.3).
4. RTL: desktop parity (partial mirroring), or full Android mirroring (§10.3).
5. Which `app.ron` settings move into the core, and the settings-file format shared with desktop (§9, B8).
6. Hidden desktop-only settings tabs and rows (§4, "Desktop-only summary for Android").
