//! What the core draws itself, with the desktop's own code, on a surface the app hands it
//! (`StageView` in the Kotlin module): the pages' background and Now playing's
//! (`crate::scene`, through the Kawarp shader of `crate::shader`, with a music video's
//! Ambient light), Now playing's lyrics (`ui::karaoke`, the desktop's Better Lyrics
//! renderer, with touch), the music video on show and the cover's animated clip
//! (`crate::video`, decoded in `play::videos`). Each surface
//! gets a thread with its own OpenGL ES context, egui and `egui_glow` as the desktop
//! window has them. It draws only when what it shows changes: the lyrics at the screen's
//! rate while they move, a video or a clip once per picture, and the backgrounds, which
//! drift slowly, 30 times a second as the desktop does.

use std::num::NonZeroU32;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, Rect};
use glutin::api::egl;
use glutin::config::{Api, ConfigSurfaceTypes, ConfigTemplateBuilder};
use glutin::context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, Version};
use glutin::display::GlDisplay;
use glutin::surface::{GlSurface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use jni::JNIEnv;
use jni::objects::{JClass, JObject};
use jni::sys::{jboolean, jfloat, jint, jlong};
use ndk::native_window::NativeWindow;
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::lyrics::Sync;
use crate::play::{show_roman, show_trans};
use crate::scene::{self, Clock, NpDim};
use crate::shader::Background;
use crate::ui::{karaoke, lyric_prefs};

/// What a surface shows.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// The background behind the pages (`shell::background`).
    Page,
    /// Now playing's (`nowplaying::backdrop`), dark whatever the pages are.
    NowPlaying,
    /// Now playing's lyrics (`nowplaying::lyrics_panel`), over its background: the
    /// surface is see-through.
    Lyrics,
    /// The music video on show (`nowplaying::video_stage`'s picture), fitted in the
    /// surface; see-through until its first picture, for the thumbnail under it.
    Video,
    /// The cover's animated clip, over the still cover (`nowplaying::cover_clip`),
    /// fading in once it's moving.
    CoverClip,
    /// The music video in full screen (`nowplaying::video_fullscreen`): on black, fitted
    /// whole or filling the screen; see-through until its first picture.
    VideoFull,
    /// Now playing's scrim and what's over it, see-through, over a theme's cover that
    /// fills the screen (`nowplaying::backdrop`): the app draws that cover between the
    /// two surfaces.
    NpOver,
}

impl Kind {
    fn video(self) -> bool {
        matches!(self, Kind::Video | Kind::VideoFull)
    }

    /// Shows pictures decoded from a stream.
    fn pictures(self) -> bool {
        self.video() || self == Kind::CoverClip
    }

    /// Draws the cover's moving background, which needs its shader.
    fn background(self) -> bool {
        matches!(self, Kind::Page | Kind::NowPlaying)
    }

    /// The least time between two frames that only move the scene on. The lyrics follow a
    /// finger and the song's words, so they get every refresh.
    fn pace(self) -> Duration {
        if matches!(self, Kind::Page | Kind::NowPlaying | Kind::NpOver) { DRIFT } else { Duration::ZERO }
    }

    /// Of `wanted`, the pixels drawn along each side for one shown, and how many of them
    /// make a point. The backgrounds are a cover blurred till only its colours are left:
    /// drawn at half the screen's size, a quarter of the pixels, and scaled up as they're
    /// shown, they look the same. The visualizer's bars have edges, so they get them all.
    fn drawn(self, wanted: &Wanted, sharp: bool) -> ((u32, u32), f32) {
        let (w, h) = wanted.size;
        if self.background() && !sharp { ((w.div_ceil(2), h.div_ceil(2)), wanted.density / 2.0) } else { ((w, h), wanted.density) }
    }
}

/// The surfaces showing the video: the last to go stops its decoding.
static VIDEO_SURFACES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Now playing's surfaces on screen (its background, and what's over a theme's cover):
/// the visualizer's bands are worked out only while one is (`Play::sync_spectrum`).
static NP_SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Now playing is on screen, the app in front.
pub(crate) fn np_shown() -> bool {
    NP_SHOWN.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// A Now playing surface came on screen, or left it.
fn np_shown_by(on: bool) {
    use std::sync::atomic::Ordering::SeqCst;
    if on {
        NP_SHOWN.fetch_add(1, SeqCst);
        // The visualizer's bands are worked out again (`Play::sync_spectrum`).
        crate::api::stir();
    } else {
        let _ = NP_SHOWN.try_update(SeqCst, SeqCst, |n| n.checked_sub(1));
    }
}

/// Now playing's lyrics on screen: the playing song's are asked for at once while they
/// are (`Play::ask_lyrics`), and otherwise once it's played a moment.
static LYRICS_SHOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Now playing's lyrics are on screen, the app in front.
pub(crate) fn lyrics_shown() -> bool {
    LYRICS_SHOWN.load(std::sync::atomic::Ordering::SeqCst) > 0
}

/// A lyrics surface came on screen, or left it.
fn lyrics_shown_by(on: bool) {
    use std::sync::atomic::Ordering::SeqCst;
    if on {
        LYRICS_SHOWN.fetch_add(1, SeqCst);
        crate::api::stir();
    } else {
        let _ = LYRICS_SHOWN.try_update(SeqCst, SeqCst, |n| n.checked_sub(1));
    }
}

/// What the app asks of a surface, as it changes.
#[derive(Clone, Copy, PartialEq)]
struct Wanted {
    /// In physical pixels, and how many to a point (the app's dp).
    size: (u32, u32),
    density: f32,
    /// The pages draw light.
    light: bool,
    /// Now playing's background is just this, from its top to its bottom.
    tint: Option<[Color32; 2]>,
    /// On screen: hidden, it isn't drawn.
    shown: bool,
    /// Kept drawing; false once the surface goes.
    alive: bool,
}

/// What the app hands the drawing thread.
struct Asked {
    wanted: Wanted,
    /// Touches since the last frame, as egui takes them, each with when it came (on
    /// `Play::now`'s clock).
    input: Vec<(f64, egui::Event)>,
    /// A finger is down: frames go on, for egui to see a long press.
    touching: bool,
    /// The first frame is on the surface: the app can show it.
    drawn: bool,
}

type Shared = Arc<(Mutex<Asked>, Condvar)>;

/// A surface being drawn on: what the app holds (as a `long`) between attaching it and
/// letting it go.
struct Stage {
    shared: Shared,
    thread: Option<JoinHandle<()>>,
    /// One of Now playing's (`NP_SHOWN`).
    np: bool,
    /// Now playing's lyrics (`LYRICS_SHOWN`).
    lyrics: bool,
}

/// While nothing moves, how often it looks whether what it shows changed.
const IDLE: Duration = Duration::from_millis(100);
/// The same, for one that shows nothing of what plays.
const STILL: Duration = Duration::from_secs(5);
/// Between a moving background's frames: a little under a 30th of a second, as the swap
/// then waits for the next refresh.
const DRIFT: Duration = Duration::from_millis(30);
/// Between the lyrics' frames as they follow the song: a little under a 60th.
const WORDS: Duration = Duration::from_millis(14);
/// How often it looks for a video's next picture: they come 24 to 60 times a second.
const PICTURE: Duration = Duration::from_millis(5);
/// Between the pages' background's frames under an open Now playing, which covers it but
/// for the moments it slides or is dragged down.
const COVERED: Duration = Duration::from_millis(250);
/// Out of sight this long, a video or a clip stops decoding and lets go of its pictures.
const HIDDEN: Duration = Duration::from_secs(2);

/// One surface fewer shows `kind`'s pictures: with none left they stop being decoded, and
/// are picked up from the music's place when they show again.
fn let_go(kind: Kind) {
    let last = kind.video() && VIDEO_SURFACES.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1;
    let Some(play) = crate::api::play() else { return };
    match kind {
        Kind::Video | Kind::VideoFull if last => play.drop_video(),
        Kind::CoverClip => play.drop_cover_clip(),
        _ => {}
    }
}

/// Starts drawing on `surface` (an `android.view.Surface`), `width`×`height` pixels with
/// `density` to a point; `kind` 0 for the pages' background, 1 for Now playing's, 2 for
/// its lyrics, 3 for the music video, 4 for the cover's clip, 5 for the video in full
/// screen, 6 for what's over a theme's full-screen cover in Now playing. A handle for the calls
/// below, or 0 when it can't.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageAttach(env: JNIEnv, _class: JClass, surface: JObject, kind: jint, width: jint, height: jint, density: jfloat, light: jboolean) -> jlong {
    // SAFETY: a live JNI environment and a Surface object from the caller.
    let Some(window) = (unsafe { NativeWindow::from_surface(env.get_raw(), surface.as_raw()) }) else {
        log::error!("stage: no window for the surface");
        return 0;
    };
    let kind = match kind {
        1 => Kind::NowPlaying,
        2 => Kind::Lyrics,
        3 => Kind::Video,
        4 => Kind::CoverClip,
        5 => Kind::VideoFull,
        6 => Kind::NpOver,
        _ => Kind::Page,
    };
    let wanted = Wanted { size: (width.max(1) as u32, height.max(1) as u32), density: density.max(0.5), light: light != 0, tint: None, shown: true, alive: true };
    let shared: Shared = Arc::new((Mutex::new(Asked { wanted, input: Vec::new(), touching: false, drawn: false }), Condvar::new()));
    let theirs = shared.clone();
    let thread = std::thread::Builder::new().name(format!("stage-{kind:?}")).spawn(move || {
        if let Err(e) = run(&window, kind, &theirs) {
            log::error!("stage {kind:?}: {e:#}");
        }
    });
    let np = matches!(kind, Kind::NowPlaying | Kind::NpOver);
    match thread {
        Ok(t) => {
            // On screen as it comes (`wanted.shown`).
            if np {
                np_shown_by(true);
            }
            let lyrics = kind == Kind::Lyrics;
            if lyrics {
                lyrics_shown_by(true);
            }
            Box::into_raw(Box::new(Stage { shared, thread: Some(t), np, lyrics })) as jlong
        }
        Err(e) => {
            log::error!("stage: {e}");
            0
        }
    }
}

/// The surface is now `width`×`height` pixels.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageResize(_env: JNIEnv, _class: JClass, handle: jlong, width: jint, height: jint) {
    with(handle, |a| a.wanted.size = (width.max(1) as u32, height.max(1) as u32));
}

/// The surface has its first frame. Before it there's nothing to show through the hole a
/// `SurfaceView` makes in the app's window.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageDrawn(_env: JNIEnv, _class: JClass, handle: jlong) -> jboolean {
    let mut drawn = false;
    with(handle, |a| drawn = a.drawn);
    drawn.into()
}

/// Where the song is, for the app's progress lines (SongViews.kt): its milliseconds in the
/// high half, and how long it is in the low.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_songPlace(_env: JNIEnv, _class: JClass) -> jlong {
    let (pos, total) = crate::api::play().map_or((0.0, 0.0), crate::play::Play::place);
    let ms = |secs: f32| (secs.max(0.0) * 1000.0) as u32 as jlong;
    ms(pos) << 32 | ms(total)
}

/// The pages draw light, or dark.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageSetLight(_env: JNIEnv, _class: JClass, handle: jlong, light: jboolean) {
    with(handle, |a| a.wanted.light = light != 0);
}

/// Now playing's background is one colour fading into another, `top` to `bottom` (as
/// Android writes them), instead of the theme's.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageSetTint(_env: JNIEnv, _class: JClass, handle: jlong, top: jint, bottom: jint) {
    let [top, bottom] = [top, bottom].map(|c| {
        let [_, r, g, b] = c.to_be_bytes();
        Color32::from_rgb(r, g, b)
    });
    with(handle, |a| a.wanted.tint = Some([top, bottom]));
}

/// The surface shows, or is hidden (and isn't drawn).
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageSetShown(_env: JNIEnv, _class: JClass, handle: jlong, shown: jboolean) {
    if handle == 0 {
        return;
    }
    // SAFETY: a handle from `stageAttach` not yet detached.
    let np = unsafe { &*(handle as *const Stage) }.np;
    // SAFETY: as above.
    let lyrics = unsafe { &*(handle as *const Stage) }.lyrics;
    let shown = shown != 0;
    with(handle, |a| {
        if np && a.wanted.shown != shown {
            np_shown_by(shown);
        }
        if lyrics && a.wanted.shown != shown {
            lyrics_shown_by(shown);
        }
        a.wanted.shown = shown;
    });
}

/// A finger on the surface, at `x`, `y` pixels: `action` 0 down, 1 moved, 2 up, 3 the
/// gesture was taken away (by a scroll around it); `pointer` which finger, `first` the
/// gesture's first one (egui's pointer follows it, as egui-winit has it).
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageTouch(_env: JNIEnv, _class: JClass, handle: jlong, action: jint, pointer: jint, first: jboolean, x: jfloat, y: jfloat) {
    use egui::{Event, PointerButton, TouchDeviceId, TouchId, TouchPhase};
    let at = crate::api::play().map_or(f64::NAN, |p| p.now());
    with(handle, |a| {
        let pos = egui::pos2(x, y) / a.wanted.density;
        let phase = match action {
            0 => TouchPhase::Start,
            1 => TouchPhase::Move,
            2 => TouchPhase::End,
            _ => TouchPhase::Cancel,
        };
        let touch = (at, Event::Touch { device_id: TouchDeviceId(0), id: TouchId(pointer as u64), phase, pos, force: None });
        if first == 0 {
            a.input.push(touch);
            return;
        }
        let button = |pressed| (at, Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() });
        match phase {
            TouchPhase::Start => {
                a.touching = true;
                a.input.extend([touch, (at, Event::PointerMoved(pos)), button(true)]);
            }
            TouchPhase::Move => a.input.extend([touch, (at, Event::PointerMoved(pos))]),
            TouchPhase::End => {
                a.touching = false;
                // The finger leaves after egui sees it go up: still on the glass in the pass
                // that looks for a long press first (`passes`).
                a.input.extend([button(false), touch, (at, Event::PointerGone)]);
            }
            TouchPhase::Cancel => {
                a.touching = false;
                a.input.extend([touch, (at, Event::PointerGone)]);
            }
        }
    });
}

/// Stops drawing and lets the surface go: back once nothing draws on it any more.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_stageDetach(_env: JNIEnv, _class: JClass, handle: jlong) {
    if handle == 0 {
        return;
    }
    // SAFETY: a handle from `stageAttach`, detached once (the view forgets it).
    let mut stage = unsafe { Box::from_raw(handle as *mut Stage) };
    {
        let (m, cv) = &*stage.shared;
        let mut a = m.lock().unwrap();
        if stage.np && a.wanted.shown {
            np_shown_by(false);
        }
        if stage.lyrics && a.wanted.shown {
            lyrics_shown_by(false);
        }
        a.wanted.alive = false;
        drop(a);
        cv.notify_all();
    }
    if let Some(t) = stage.thread.take() {
        let _ = t.join();
    }
}

fn with(handle: jlong, f: impl FnOnce(&mut Asked)) {
    if handle == 0 {
        return;
    }
    // SAFETY: a handle from `stageAttach` not yet detached.
    let stage = unsafe { &*(handle as *const Stage) };
    let (m, cv) = &*stage.shared;
    f(&mut m.lock().unwrap());
    cv.notify_all();
}

/// OpenGL ES on the surface, drawn at a size of its own: the system scales it to the surface's.
struct Gl {
    window: NativeWindow,
    surface: egl::surface::Surface<WindowSurface>,
    context: egl::context::PossiblyCurrentContext,
    gl: Arc<glow::Context>,
}

impl Gl {
    fn new(window: &NativeWindow, (w, h): (u32, u32)) -> anyhow::Result<Self> {
        let raw = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(window.ptr().cast()));
        // The format is EGL's to pick, as it makes its surface.
        window.set_buffers_geometry(w as i32, h as i32, None)?;
        // SAFETY: Android's one display, and a window kept alive by the caller while this lives.
        let display = unsafe { egl::display::Display::new(RawDisplayHandle::Android(AndroidDisplayHandle::new()))? };
        let template = ConfigTemplateBuilder::new().with_api(Api::GLES3).with_alpha_size(8).with_surface_type(ConfigSurfaceTypes::WINDOW).compatible_with_native_window(raw).build();
        let config = unsafe { display.find_configs(template)? }.next().ok_or_else(|| anyhow::anyhow!("no EGL config"))?;
        let attrs = ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(Some(Version::new(3, 0)))).build(Some(raw));
        let context = unsafe { display.create_context(&config, &attrs)? };
        let size = |v: u32| NonZeroU32::new(v.max(1)).unwrap_or(NonZeroU32::MIN);
        let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(raw, size(w), size(h));
        let surface = unsafe { display.create_window_surface(&config, &attrs)? };
        let context = context.make_current(&surface)?;
        // Each frame waits for the screen's next refresh.
        if let Err(e) = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN)) {
            log::warn!("stage: no vsync: {e}");
        }
        let gl = Arc::new(unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) });
        Ok(Gl { window: window.clone(), surface, context, gl })
    }

    fn resize(&self, (w, h): (u32, u32)) {
        if let Err(e) = self.window.set_buffers_geometry(w as i32, h as i32, Some(self.window.format())) {
            log::warn!("stage: size {w}x{h}: {e}");
        }
        if let (Some(w), Some(h)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
            self.surface.resize(&self.context, w, h);
        }
    }
}

/// What was last drawn from: drawn again when it changes, or while it moves.
#[derive(PartialEq, Clone, Copy)]
struct Drawn {
    art: u64,
    playing: bool,
    look: u64,
    lyrics: u64,
    /// The video's or clip's picture, by its count.
    picture: u64,
    /// What a theme's background shows in place of the cover, by its count.
    live: Option<u64>,
    /// A video's Ambient light is up.
    glow: bool,
    /// Full screen fills the screen with the video, and how much of it is picture.
    fill: Option<Rect>,
    wanted: Wanted,
}

/// The lyrics view as the desktop window keeps it (`lyric_view`, `lyric_clock`), for the
/// song `song` (`Sung::revision`).
#[derive(Default)]
struct LyricView {
    view: karaoke::View,
    clock: lyric_prefs::Clock,
    song: u64,
}

/// The touches since the last frame as egui's passes, each with its time: one up to a
/// finger going down, at the time it did, then one up to it going up, at the time it did,
/// and the rest now (`passed`: the last pass's). egui tells a tap from a long press by the
/// times of the passes that see the finger go down and up: a frame slow to come mustn't
/// make a long press a tap (a jump in the song, on the lyrics). Before a finger goes up a
/// pass sees it still down at that time, for egui to see the long press it was.
fn passes(input: Vec<(f64, egui::Event)>, passed: f64, now: f64) -> Vec<(f64, Vec<egui::Event>)> {
    let mut passes = Vec::new();
    let (mut events, mut at) = (Vec::new(), passed);
    for (t, e) in input {
        if let egui::Event::PointerButton { pressed, .. } = e {
            at = if t.is_finite() { t.clamp(at, now.max(at)) } else { now.max(at) };
            if !pressed {
                passes.push((at, std::mem::take(&mut events)));
            }
            events.push(e);
            passes.push((at, std::mem::take(&mut events)));
        } else {
            events.push(e);
        }
    }
    passes.push((now.max(at), events));
    passes
}

fn run(window: &NativeWindow, kind: Kind, shared: &Shared) -> anyhow::Result<()> {
    let mut wanted = shared.0.lock().unwrap().wanted;
    // Settings › Appearance › Visualizer, over Now playing's background.
    let bars = |w: &Wanted| kind == Kind::NowPlaying && w.tint.is_none() && crate::settings::flag("visualizer", false);
    let (mut size, _) = kind.drawn(&wanted, bars(&wanted));
    let gl = Gl::new(window, size)?;
    let mut painter = egui_glow::Painter::new(gl.gl.clone(), "", None, false).map_err(|e| anyhow::anyhow!("{e}"))?;
    let mut bg = None;
    let ctx = egui::Context::default();
    let mut clock = Clock::default();
    let mut lyric = LyricView::default();
    let mut drawn: Option<Drawn> = None;
    let mut art = None;
    let mut chrome = None;
    let mut moving = true;
    let mut shown_first = false;
    // A video or clip is playing: its next picture is looked for.
    let mut playing_pictures = false;
    // When the last frame was started, for `Kind::pace`.
    let mut framed = Instant::now();
    let mut pace = kind.pace();
    // Frames still to draw after the window's size changed: the first one after goes
    // into the buffer of the old size (Android swaps in the new one after it), so a
    // still picture would stay drawn small in a corner.
    let mut settling = 0u8;
    // The time of egui's last pass: a touch is never put before it.
    let mut passed = 0.0;
    // The video's or clip's picture as a texture, with its count.
    let mut picture: Option<(u64, egui::TextureHandle)> = None;
    let mut glow: Option<Glow> = None;
    // The background following a video (`video_backdrop`), by its count: what was there
    // before this surface came isn't taken up.
    let mut live: Option<Option<u64>> = None;
    // Full screen filling it: where the video's own black bars are (`video_content`), and
    // when that was last looked at.
    let mut content: Option<Rect> = None;
    let mut content_at = f64::NEG_INFINITY;
    if kind.video() {
        VIDEO_SURFACES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    loop {
        let (input, touching) = {
            let (m, cv) = &**shared;
            let mut a = m.lock().unwrap();
            if a.wanted.alive && !a.wanted.shown {
                let hidden = |a: &mut Asked| a.wanted.alive && !a.wanted.shown;
                if kind.pictures() {
                    let (back, out) = cv.wait_timeout_while(a, HIDDEN, hidden).unwrap();
                    a = back;
                    if out.timed_out() && hidden(&mut a) {
                        drop(a);
                        picture = None;
                        let_go(kind);
                        a = cv.wait_while(m.lock().unwrap(), hidden).unwrap();
                        if kind.video() {
                            VIDEO_SURFACES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        }
                    }
                } else {
                    a = cv.wait_while(a, hidden).unwrap();
                }
            } else if a.wanted.alive && a.input.is_empty() && Some(a.wanted) == drawn.map(|d| d.wanted) {
                let wait = if moving {
                    let covered = kind == Kind::Page && crate::api::play().is_some_and(crate::play::Play::np_open);
                    (if covered { COVERED } else { pace }).saturating_sub(framed.elapsed())
                } else if playing_pictures {
                    PICTURE
                } else if a.wanted.tint.is_some() {
                    // Only what the app asks of it changes it, which wakes this.
                    STILL
                } else {
                    IDLE
                };
                if !wait.is_zero() {
                    a = cv.wait_timeout(a, wait).unwrap().0;
                }
            }
            wanted = a.wanted;
            (std::mem::take(&mut a.input), a.touching)
        };
        if !wanted.alive {
            break;
        }
        if kind.background() && wanted.tint.is_none() && bg.is_none() {
            bg = Some(Background::new(&gl.gl)?);
            art = None;
        }
        let (to, density) = kind.drawn(&wanted, bars(&wanted));
        if to != size {
            gl.resize(to);
            size = to;
            drawn = None;
            settling = 2;
        }
        let Some(play) = crate::api::play() else {
            std::thread::sleep(IDLE);
            continue;
        };
        let state = play.scene();
        let sung = matches!(kind, Kind::Lyrics | Kind::Video).then(|| play.sung());
        let fill = kind == Kind::VideoFull && crate::play::video_fill();
        let now = play.now();
        // The picture due now, uploaded once per picture.
        let mut fade = 1.0;
        let due = match kind {
            Kind::Video | Kind::VideoFull => play.video_frame(now),
            Kind::CoverClip => play.cover_clip(size.0, now).map(|(p, shown)| {
                fade = shown;
                p
            }),
            _ => None,
        };
        // A few times a second, the picture widening as brighter frames show more of it;
        // looked for afresh when the screen is filled again.
        if !fill {
            content = None;
            content_at = f64::NEG_INFINITY;
        } else if now - content_at > 0.5
            && let Some((_, image)) = &due
            && due.as_ref().map(|(n, _)| *n) != picture.as_ref().map(|(n, _)| *n)
        {
            content_at = now;
            if let Some(seen) = crate::video::content_uv(image) {
                content = Some(content.map_or(seen, |c| c.union(seen)));
            }
        }
        if kind.pictures() {
            match (&due, &mut picture) {
                (None, _) => picture = None,
                (Some((n, _)), Some((m, _))) if n == m => {}
                (Some((n, image)), Some((m, tex))) => {
                    overwrite(tex, image.clone());
                    *m = *n;
                }
                (Some((n, image)), None) => picture = Some((*n, ctx.load_texture("picture", image.clone(), egui::TextureOptions::LINEAR))),
            }
        }
        if matches!(kind, Kind::NowPlaying | Kind::NpOver) {
            match (play.glow(), &mut glow) {
                (Some(target), Some(g)) => g.target = target,
                (Some(target), None) => glow = Some(Glow::new(&ctx, target, now)),
                (None, _) => glow = None,
            }
        }
        let seen = play.live_art();
        match &live {
            None => live = Some(seen.as_ref().map(|(n, _)| *n)),
            Some(was) if *was != seen.as_ref().map(|(n, _)| *n) => {
                if let Some((n, art)) = seen {
                    if let Some(bg) = &bg {
                        bg.set_live(art);
                    }
                    live = Some(Some(n));
                }
            }
            _ => {}
        }
        let this = Drawn {
            art: state.revision,
            playing: state.playing,
            look: crate::look::revision(),
            lyrics: sung.as_ref().map_or(0, crate::play::Sung::drawn),
            picture: picture.as_ref().map_or(0, |(n, _)| *n),
            live: live.flatten(),
            glow: glow.is_some(),
            fill: fill.then(|| content.unwrap_or(Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)))),
            wanted,
        };
        if !moving && input.is_empty() && drawn == Some(this) {
            continue;
        }
        drawn = Some(this);
        framed = Instant::now();
        if let Some(bg) = &bg
            && art != Some(state.revision)
        {
            bg.set_art(state.art.clone());
            art = Some(state.revision);
        }
        let points = egui::vec2(size.0 as f32, size.1 as f32) / density;
        let raw = |time: f64, events: Vec<egui::Event>| {
            let mut raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, points)),
                time: Some(time),
                max_texture_side: Some(painter.max_texture_side()),
                focused: true,
                events,
                ..Default::default()
            };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(density);
            raw
        };
        let passes = passes(input, passed, now);
        passed = now;
        let light = kind == Kind::Page && wanted.light;
        let mut fading = false;
        let mut animated = false;
        let mut menus = Vec::new();
        let out = crate::look::drawing(light, |choices, look| {
            let s = crate::look::scene(choices, look, &state);
            clock.tick(&s, now);
            animated = s.playing
                && wanted.tint.is_none()
                && match kind {
                    Kind::Page => scene::page_moves(&s),
                    Kind::NowPlaying => scene::np_moves(&s),
                    _ => false,
                };
            if matches!(kind, Kind::Lyrics | Kind::Video) && chrome != Some(this.look) {
                // The theme's fonts (and the lyrics look's) and widgets, as the desktop's `apply_chrome`.
                let style = play.lyric_prefs(|p| p.style(look));
                crate::theme::apply_chrome(&ctx, look, style);
                chrome = Some(this.look);
            }
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("accent"), s.accent));
            // What the passes before the last changed of the font atlas goes with it.
            let mut textures = egui::TexturesDelta::default();
            let mut last = None;
            for (time, events) in passes {
                let mut out = ctx.run_ui(raw(time, events), |ui| {
                    let p = ui.painter().clone();
                    let screen = ui.max_rect();
                    fading = match kind {
                        Kind::Page => scene::page(&p, screen, now, &s, &clock, bg.as_ref()),
                        Kind::NowPlaying | Kind::NpOver => {
                            // Never full screen. A theme's cover filling the screen goes
                            // between the background and the scrim: the app draws it,
                            // and this kind's other surface what's over it.
                            let fullbleed = !s.flat_bg && look.background.fullbleed(false);
                            let under = kind == Kind::NowPlaying;
                            let over = kind == Kind::NpOver || !fullbleed;
                            let mut moves = false;
                            if let Some([top, bottom]) = wanted.tint {
                                scene::vgradient(&p, screen, top, bottom);
                                return;
                            }
                            if under {
                                let d = NpDim::new(&s, false, play.on_video());
                                moves = scene::np_under(&p, screen, now, &s, &clock, bg.as_ref(), d);
                            }
                            if over {
                                scene::np_over(&p, screen, &s);
                                // Settings › Music videos › Ambient light, under a video.
                                if !s.flat_bg
                                    && let Some(g) = &mut glow
                                {
                                    g.paint(&p, screen, now, s.dim_bright);
                                    animated |= s.playing;
                                }
                                // Settings › Appearance › Visualizer, while a song plays.
                                if s.playing && crate::settings::flag("visualizer", false) {
                                    visualizer(&p, screen, s.accent, &play.spectrum());
                                    animated = true;
                                }
                            }
                            moves
                        }
                        Kind::Lyrics => {
                            if let Some(sung) = &sung {
                                lyrics(ui, play, &mut lyric, sung, look, s.accent, screen, now);
                            }
                            false
                        }
                        Kind::Video => {
                            if let Some((_, tex)) = &picture {
                                let at = video_picture(ui, tex, screen, look);
                                if look.now_playing.video_pill
                                    && let Some(sung) = &sung
                                {
                                    video_line_pill(ui, play, sung, at);
                                }
                            }
                            false
                        }
                        Kind::VideoFull => {
                            if let Some((_, tex)) = &picture {
                                video_full(ui, tex, screen, this.fill);
                            }
                            false
                        }
                        Kind::CoverClip => {
                            if let Some((_, tex)) = &picture {
                                // The cover's corners, as the still cover's under it.
                                let radius = (look.cover.radius_pct.map_or(look.cover.radius, |p| p * screen.height())).min(screen.height() / 2.0).clamp(0.0, 255.0) as u8;
                                egui::Image::from_texture(tex).corner_radius(radius).tint(Color32::WHITE.gamma_multiply(fade)).paint_at(ui, screen);
                            }
                            false
                        }
                    };
                });
                menus.extend(karaoke::menu_asked(&ctx));
                textures.append(std::mem::take(&mut out.textures_delta));
                last = Some(out);
            }
            let mut out = last.expect("a pass at least");
            out.textures_delta = textures;
            out
        });
        moving = fading || animated;
        if kind.pictures() {
            // Drawn once per picture, and every refresh as it fades in; paused, it holds.
            moving = fade < 1.0;
            playing_pictures = state.playing && due.is_some();
        }
        if kind == Kind::Lyrics {
            // The view asks for frames while it moves (the song, a scroll, the resume pill).
            let delay = out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
            moving = touching || delay < IDLE;
            // The song's words move on 60 times a second, as many as the view asks for; a
            // finger, or a scroll running on, gets every refresh the screen has.
            pace = if touching || delay.is_zero() { Duration::ZERO } else { WORDS };
            for line in menus {
                let items = crate::content::lyric_menu(play, line);
                crate::api::emit(crate::api::Event::Player { json: serde_json::json!({ "type": "LyricMenu", "items": items }).to_string() });
            }
        }
        if settling > 0 {
            settling -= 1;
            moving = true;
        }
        let mut textures = out.textures_delta;
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        let px = [size.0, size.1];
        // The lyrics, the video and the clip are drawn over what's under them: what they
        // don't cover shows it.
        // Full screen is black around its picture once it has one.
        let black = matches!(kind, Kind::Page | Kind::NowPlaying) || (kind == Kind::VideoFull && picture.is_some());
        let clear = if black { [0.0, 0.0, 0.0, 1.0] } else { [0.0; 4] };
        egui_glow::painter::clear(&gl.gl, px, clear);
        painter.paint_and_update_textures(px, out.pixels_per_point, &prims, &mut textures);
        if let Err(e) = gl.surface.swap_buffers(&gl.context) {
            log::warn!("stage {kind:?}: {e}");
            std::thread::sleep(IDLE);
        } else if !shown_first {
            shown_first = true;
            shared.0.lock().unwrap().drawn = true;
        }
    }
    // Nothing shows the video or the clip now: they stop decoding (picked up from the
    // music's place when they show again).
    let_go(kind);
    drop(picture);
    drop(glow);
    if let Some(bg) = &bg {
        bg.destroy(&gl.gl);
    }
    painter.destroy();
    // Done with the surface before the app lets it go.
    unsafe { gl.gl.finish() };
    Ok(())
}

/// A new picture into a texture that's shown picture after picture (`nowplaying::overwrite`):
/// the same size, it's written into the texture's storage.
fn overwrite(tex: &mut egui::TextureHandle, image: Arc<egui::ColorImage>) {
    if tex.size() == image.size {
        tex.set_partial([0, 0], image, egui::TextureOptions::LINEAR);
    } else {
        tex.set(image, egui::TextureOptions::LINEAR);
    }
}

/// The video's picture fitted in `screen`, with its theme's corners (`video_stage`).
/// Where it is.
fn video_picture(ui: &egui::Ui, tex: &egui::TextureHandle, screen: Rect, look: &crate::preset::Preset) -> Rect {
    let [w, h] = tex.size();
    let scale = (screen.width() / w.max(1) as f32).min(screen.height() / h.max(1) as f32);
    let fit = egui::vec2(w as f32 * scale, h as f32 * scale);
    let picture = Rect::from_center_size(screen.center(), fit);
    let radius = look.now_playing.video_radius.unwrap_or(look.cover.radius_pct.map_or(look.cover.radius, |p| p * fit.y)).clamp(0.0, 255.0) as u8;
    egui::Image::from_texture((tex.id(), fit)).corner_radius(radius).paint_at(ui, picture);
    picture
}

/// The video in full screen (`video_fullscreen`): fitted whole in `screen`, or with `fill`
/// (the part of it that's picture) as large as covers the screen, its edges cut.
fn video_full(ui: &egui::Ui, tex: &egui::TextureHandle, screen: Rect, fill: Option<Rect>) {
    let [w, h] = tex.size();
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let content = fill.unwrap_or(Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));
    let (cw, ch) = ((w * content.width()).max(1.0), (h * content.height()).max(1.0));
    let scale = if fill.is_some() { (screen.width() / cw).max(screen.height() / ch) } else { (screen.width() / cw).min(screen.height() / ch) };
    let uv = Rect::from_center_size(content.center(), egui::vec2((screen.width() / scale / w).min(content.width()), (screen.height() / scale / h).min(content.height())));
    let picture = Rect::from_center_size(screen.center(), egui::vec2(uv.width() * w * scale, uv.height() * h * scale));
    ui.painter().image(tex.id(), picture, uv, Color32::WHITE);
}

/// The line being sung over the bottom of the video, in a small pill (`video_line_pill`;
/// a phone's surfaces can't frost what's under them). With Romanization on, a line that
/// has one shows it in its place, as the desktop's mini player does (a blank one keeps
/// the line).
fn video_line_pill(ui: &egui::Ui, play: &crate::play::Play, sung: &crate::play::Sung, picture: Rect) {
    use crate::theme;
    let Some((id, lyrics)) = play.lyric_prefs(|p| sung.chosen(p)) else { return };
    // As the lyrics panel has it: what's audible, on the listener's timing.
    let (heard, ..) = play.heard();
    let (offset, target) = play.lyric_prefs(|p| (p.offset(id, lyrics.provider, lyrics.sync == Sync::Word), p.target.clone()));
    let t = ((heard - offset) * 1000.0) as i32;
    let Some((i, line)) = lyrics.lines.iter().enumerate().find(|(_, l)| !l.instrumental && l.start <= t && t < l.start + l.dur) else { return };
    let (roman, _) = lyric_prefs::decorations(show_roman(), false, &target, sung.extras.as_deref(), id, lyrics);
    let text = match roman.get(i) {
        Some(Some(karaoke::Roman::Timed(_, r) | karaoke::Roman::Text(r))) if !r.trim().is_empty() => r.to_string(),
        _ => line.text.clone(),
    };
    let g = ui.painter().layout(text, theme::semibold(15.0), Color32::WHITE, picture.width() - 64.0);
    let r = Rect::from_center_size(egui::pos2(picture.center().x, picture.bottom() - 34.0), g.size() + egui::vec2(24.0, 12.0));
    ui.painter().rect_filled(r, r.height() / 2.0, theme::shade(0.45));
    ui.painter().galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
}

/// Settings › Music videos › Ambient light (`nowplaying::paint_glow`): the video's
/// colours, eased toward the latest picture's, across all of Now playing.
struct Glow {
    current: Vec<[f32; 3]>,
    target: Vec<[f32; 3]>,
    tex: egui::TextureHandle,
    /// When it was last eased.
    at: f64,
}

impl Glow {
    fn new(ctx: &egui::Context, colors: Vec<[f32; 3]>, now: f64) -> Self {
        let [w, h] = crate::video::GLOW_SIZE;
        let image = egui::ColorImage { size: [w, h], source_size: egui::vec2(w as f32, h as f32), pixels: vec![Color32::BLACK; w * h] };
        let tex = ctx.load_texture("video-glow", image, egui::TextureOptions::LINEAR);
        Glow { current: colors.clone(), target: colors, tex, at: now }
    }

    fn paint(&mut self, painter: &egui::Painter, rect: Rect, now: f64, dim_bright: bool) {
        use crate::theme;
        let k = ((now - self.at) as f32 * 2.5).clamp(0.0, 1.0);
        self.at = now;
        for (c, t) in self.current.iter_mut().zip(self.target.iter()) {
            for i in 0..3 {
                c[i] += (t[i] - c[i]) * k;
            }
        }
        let [w, h] = crate::video::GLOW_SIZE;
        let pixels = self.current.iter().map(|c| Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8)).collect();
        overwrite(&mut self.tex, Arc::new(egui::ColorImage { size: [w, h], source_size: egui::vec2(w as f32, h as f32), pixels }));
        // Bigger than the view, so its coarse edges stay out of sight.
        let full = rect.expand2(rect.size() * 0.08);
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        // Drawn at 150/255 under a quarter's shade; darker still for a bright picture.
        const LEVEL: f32 = 150.0 / 255.0 * 0.75;
        let readable = if dim_bright && !self.current.is_empty() {
            let luma = self.current.iter().map(|c| (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255.0).sum::<f32>() / self.current.len() as f32;
            crate::art::readable_dim(luma * LEVEL)
        } else {
            1.0
        };
        painter.image(self.tex.id(), full, uv, Color32::from_gray((150.0 * readable) as u8));
        painter.rect_filled(rect, 0.0, theme::shade(0.25));
    }
}

/// How far up from the bottom Now playing's content ends: the player bar is over the
/// rest (in points, set by the app).
static NP_BOTTOM: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub(crate) fn set_np_bottom(points: f32) {
    NP_BOTTOM.store(points.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// Settings › Appearance › Visualizer (`nowplaying::visualizer`): a bar per band along the
/// content's bottom, in the accent, faint enough for the lyrics and art over it.
fn visualizer(painter: &egui::Painter, rect: Rect, accent: Color32, bars: &[f32]) {
    let bottom = rect.bottom() - f32::from_bits(NP_BOTTOM.load(std::sync::atomic::Ordering::Relaxed));
    let (gap, max_h) = (4.0, rect.height() * 0.22);
    let w = (rect.width() - gap * (bars.len() + 1) as f32) / bars.len() as f32;
    let color = crate::theme::with_alpha(accent, 0.35);
    for (i, v) in bars.iter().enumerate() {
        let h = (v * max_h).max(2.0);
        let x = rect.left() + gap + i as f32 * (w + gap);
        painter.rect_filled(Rect::from_min_max(egui::pos2(x, bottom - h), egui::pos2(x + w, bottom)), w.min(6.0) / 2.0, color);
    }
}

/// Now playing's lyrics panel over `rect`, as the desktop's `lyrics_panel`: loading,
/// the synced view, the plain lyrics, or none.
#[allow(clippy::too_many_arguments)]
fn lyrics(ui: &mut egui::Ui, play: &crate::play::Play, lv: &mut LyricView, sung: &crate::play::Sung, look: &'static crate::preset::Preset, accent: Color32, rect: Rect, now: f64) {
    use crate::theme;
    if sung.revision != lv.song {
        lv.view.reset();
        lv.song = sung.revision;
    }
    let Some(lyrics) = sung.lyrics.as_deref() else {
        ui.add_space(rect.height() * 0.35);
        ui.vertical_centered(|ui| {
            crate::ui::loader::loader(ui);
            ui.label(egui::RichText::new(crate::tr!("player-loading-lyrics")).color(theme::text_dim()));
        });
        return;
    };
    let (id, set) = lyrics;
    // What the listener's settings make of them, read once.
    let (style, chosen, target, own, lyric_look) = play.lyric_prefs(|p| {
        let own = karaoke::Own { scale: p.text_scale, weight: p.weight, deco_scale: p.deco_scale, size: None, anchor: None, padding: None, ink: None, follow: false, active_row: false };
        (p.style(look), sung.shown(p), p.target.clone(), own, p.look.clone())
    });
    let hide_break_only = style.hide_instrumental_only;
    let Some(lyrics) = chosen.and_then(|p| set.get(p)).filter(|l| !hide_break_only || !l.lines.iter().all(|x| x.instrumental)) else {
        ui.add_space(rect.height() * 0.4);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(crate::tr!("player-no-lyrics")).font(theme::semibold(20.0)).color(theme::text_dim()));
        });
        return;
    };
    let panel = Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.bottom() - 4.0));
    let layout = |ui: &egui::Ui, text: &str, font: egui::FontId, color: Color32, width: f32| ui.painter().layout(text.to_owned(), font, color, width);
    if lyrics.sync == Sync::None {
        karaoke::plain(ui, panel, lyrics, style, own.weight, |ui, text, font, color, width, _rows| layout(ui, text, font, color, width));
        return;
    }
    let (heard, playing, speed, latency) = play.heard();
    let pos = lv.clock.tick(heard, playing, now, speed);
    let offset = play.lyric_prefs(|p| p.offset(id, lyrics.provider, lyrics.sync == Sync::Word));
    let t = pos - offset;
    let (roman, trans) = lyric_prefs::decorations(show_roman(), show_trans(), &target, sung.extras.as_deref(), id, lyrics);
    let key = lyric_prefs::view_key(id, lyrics, &look.id, lyric_look.as_deref(), &roman, &trans);
    // A phone is narrow: the lines are centred, as in the desktop's narrow window, unless
    // the theme starts them at the left. The break's chip has nothing behind it to frost
    // on a surface of its own.
    let frame = karaoke::Frame { lyrics, key, roman, romanized: &[], trans, t, playing, now, rect: panel, style, accent, centered: !style.portrait_left, own, fullscreen: false, glass_chip: None, quick_scroll: crate::settings::flag("quick_lyric_scroll", false), soft: false, copy_menu: true };
    let out = lv.view.show(ui, frame);
    if let Some(s) = out.seek {
        // The line's time on the player's clock: `t` above, the other way round.
        let at = s + offset + latency;
        play.media_command(crate::play::MediaCommand::SeekTo { ms: (at.max(0.0) * 1000.0) as u64 });
    }
    if out.animating {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
    karaoke::resume_button(&mut lv.view, ui, panel, style, accent, false, out.user_scrolling, layout);
}
