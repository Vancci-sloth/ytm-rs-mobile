//! The phone's sound card: a Java `AudioTrack` that a thread of ours writes the mixer into,
//! in place of cpal's AAudio stream (`audio::Output::open_card`).
//!
//! It plays through Android's deep-buffer output, the one other apps' music and videos
//! use. cpal's stream went through the primary one, a stream of its own in the audio
//! hardware's driver beside theirs on the same speakers, and the driver set those speakers
//! up again for it each time another app's stream opened or closed: YouTube opens one each
//! time the phone turns, and each time the song stopped for a moment and went on from where
//! it was. On the output they share, another app's track joins a stream already playing.
//!
//! An AudioTrack also follows the sound wherever Android moves it (a call starting,
//! headphones coming in) and plays on, where an AAudio stream was disconnected and had to
//! be opened again.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;

use jni::objects::{GlobalRef, JObject, JValue};
use jni::signature::{Primitive, ReturnType};
use jni::{JNIEnv, JavaVM};

// android.media's constants.
const USAGE_MEDIA: i32 = 1;
const CONTENT_TYPE_MUSIC: i32 = 2;
const ENCODING_PCM_FLOAT: i32 = 4;
const CHANNEL_OUT_MONO: i32 = 0x4;
const CHANNEL_OUT_STEREO: i32 = 0xc;
const MODE_STREAM: i32 = 1;
/// `AudioTrack.PERFORMANCE_MODE_POWER_SAVING`: the deep-buffer output.
const PERFORMANCE_MODE_POWER_SAVING: i32 = 2;
const STATE_INITIALIZED: i32 = 1;
const WRITE_BLOCKING: i32 = 0;
/// `android.os.Process.THREAD_PRIORITY_AUDIO`, the highest an app may give its own thread.
const THREAD_PRIORITY_AUDIO: i32 = -16;

/// How much the track holds ahead of what's heard, so a pause or a seek is heard soon.
const BUFFER_MS: u32 = 100;
/// How much is written at a time: each write goes through Java.
const CHUNK_MS: u32 = 20;
/// How often the writing thread measures how far behind what it's written the speakers are.
const MEASURE_EVERY: u32 = 1000 / CHUNK_MS;

/// An AudioTrack playing what `open`'s source gives. Dropping it stops the track and hands
/// the source back by dropping it (the mixer's `Bridge` gives the mixer back then).
pub struct Track {
    track: GlobalRef,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// How long after it's written a sample is heard, as last measured.
    latency_ms: Arc<AtomicU32>,
}

impl Track {
    /// Opens a track at the source's format and starts writing to it. `lost` is called, once,
    /// if the track stops taking what's written (Android gave up on it).
    pub fn open<S>(mut source: S, channels: u16, rate: u32, lost: impl Fn() + Send + 'static) -> Result<Self, String>
    where
        S: Iterator<Item = f32> + Send + 'static,
    {
        let mask = match channels {
            1 => CHANNEL_OUT_MONO,
            2 => CHANNEL_OUT_STEREO,
            n => return Err(format!("{n} channels")),
        };
        let vm = java_vm()?;
        let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
        let frame_bytes = 4 * channels as i32;
        let wanted = (rate * BUFFER_MS / 1000) as i32 * frame_bytes;
        let opened = checked(&mut env, |env| {
            env.with_local_frame(16, |env| -> jni::errors::Result<Option<(GlobalRef, i32)>> {
                // Android's least for this format, if that's more (a device whose mixer works
                // in bigger periods).
                let least = env.call_static_method("android/media/AudioTrack", "getMinBufferSize", "(III)I", &[(rate as i32).into(), mask.into(), ENCODING_PCM_FLOAT.into()])?.i()?;
                let track = build(env, rate as i32, mask, wanted.max(least))?;
                if env.call_method(&track, "getState", "()I", &[])?.i()? != STATE_INITIALIZED {
                    env.call_method(&track, "release", "()V", &[])?;
                    return Ok(None);
                }
                let frames = env.call_method(&track, "getBufferSizeInFrames", "()I", &[])?.i()?;
                env.call_method(&track, "play", "()V", &[])?;
                Ok(Some((env.new_global_ref(track)?, frames)))
            })
        })?;
        let (track, buffer_frames) = opened.ok_or("the AudioTrack didn't initialize")?;
        let buffer_ms = (buffer_frames.max(0) as u64 * 1000 / rate.max(1) as u64) as u32;
        // Till it's measured: what the track holds, and Android's own mixer after it.
        let latency_ms = Arc::new(AtomicU32::new(buffer_ms + 40));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let track = track.clone();
            let stop = stop.clone();
            let latency_ms = latency_ms.clone();
            std::thread::Builder::new().name("audio-track".into()).spawn(move || {
                let vm = match java_vm() {
                    Ok(vm) => vm,
                    Err(e) => return gone(&e, &stop, &lost),
                };
                let mut env = match vm.attach_current_thread() {
                    Ok(env) => env,
                    Err(e) => return gone(&e.to_string(), &stop, &lost),
                };
                let writer = Writer { track: &track, stop: &stop, latency_ms: &latency_ms, channels, rate };
                if let Err(e) = writer.run(&mut env, &mut source) {
                    gone(&e, &stop, &lost);
                }
                // The mixer back before the track goes, so the next one can take it at once.
                drop(source);
                let _ = checked(&mut env, |env| env.call_method(&track, "release", "()V", &[]).map(|_| ()));
            })
        };
        let thread = match thread {
            Ok(t) => t,
            Err(e) => {
                let _ = checked(&mut env, |env| env.call_method(&track, "release", "()V", &[]).map(|_| ()));
                return Err(e.to_string());
            }
        };
        log::info!("audio: AudioTrack at {rate} Hz, {channels} channels, holding {buffer_ms} ms");
        Ok(Self { track, stop, thread: Some(thread), latency_ms })
    }

    /// How long a sample takes from leaving the mixer to being heard.
    pub fn latency_ms(&self) -> u32 {
        self.latency_ms.load(Ordering::Relaxed)
    }
}

impl Drop for Track {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let Some(thread) = self.thread.take() else { return };
        // A write waiting for room in the track returns at once once it's paused, and one
        // that comes after finds it emptied: the thread sees `stop` without waiting on it.
        if !thread.is_finished()
            && let Ok(vm) = java_vm()
            && let Ok(mut env) = vm.attach_current_thread()
        {
            let _ = checked(&mut env, |env| {
                env.call_method(&self.track, "pause", "()V", &[])?;
                env.call_method(&self.track, "flush", "()V", &[]).map(|_| ())
            });
        }
        let _ = thread.join();
    }
}

/// The writing thread's share of a `Track`.
struct Writer<'a> {
    track: &'a GlobalRef,
    stop: &'a AtomicBool,
    latency_ms: &'a AtomicU32,
    channels: u16,
    rate: u32,
}

impl Writer<'_> {
    /// Writes `source` to the track, `CHUNK_MS` at a time, till `stop` (or the track fails).
    fn run(&self, env: &mut JNIEnv, source: &mut impl Iterator<Item = f32>) -> Result<(), String> {
        // As the AAudio stream's thread was: the songs are decoded as they're pulled, here.
        let _ = checked(env, |env| env.call_static_method("android/os/Process", "setThreadPriority", "(I)V", &[THREAD_PRIORITY_AUDIO.into()]).map(|_| ()));
        let frames = (self.rate * CHUNK_MS / 1000) as i64;
        let len = frames as i32 * self.channels as i32;
        let array = checked(env, |env| env.new_float_array(len))?;
        let stamp = checked(env, |env| env.new_object("android/media/AudioTimestamp", "()V", &[]))?;
        // Looked up once: by name at every write it cost more than the write.
        let write = checked(env, |env| env.get_method_id("android/media/AudioTrack", "write", "([FIII)I"))?;
        let mut chunk = vec![0.0f32; len as usize];
        let mut written: i64 = 0;
        let mut chunks: u32 = 0;
        while !self.stop.load(Ordering::Relaxed) {
            for s in chunk.iter_mut() {
                *s = source.next().unwrap_or(0.0);
            }
            checked(env, |env| env.set_float_array_region(&array, 0, &chunk))?;
            let mut at = 0;
            while at < len && !self.stop.load(Ordering::Relaxed) {
                let args = [JValue::from(&array), at.into(), (len - at).into(), WRITE_BLOCKING.into()].map(|v| v.as_jni());
                // SAFETY: the method, its arguments and what it returns are as looked up above.
                let wrote = checked(env, |env| unsafe { env.call_method_unchecked(self.track, write, ReturnType::Primitive(Primitive::Int), &args) }?.i())?;
                if wrote < 0 {
                    return Err(format!("write returned {wrote}"));
                }
                // Nothing taken, as by a track paused: not round again at once.
                if wrote == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(CHUNK_MS as u64));
                }
                at += wrote;
            }
            written += frames;
            chunks = chunks.wrapping_add(1);
            if chunks % MEASURE_EVERY == 0
                && let Ok(Some(ms)) = self.measure(env, &stamp, written)
            {
                self.latency_ms.store(ms, Ordering::Relaxed);
            }
        }
        Ok(())
    }

    /// How far behind the `written` frames the speakers are, from where Android says the
    /// track is playing. None till it says (the first moments after it starts).
    fn measure(&self, env: &mut JNIEnv, stamp: &JObject, written: i64) -> Result<Option<u32>, String> {
        checked(env, |env| {
            if !env.call_method(self.track, "getTimestamp", "(Landroid/media/AudioTimestamp;)Z", &[stamp.into()])?.z()? {
                return Ok(None);
            }
            let played = env.get_field(stamp, "framePosition", "J")?.j()?;
            let then = env.get_field(stamp, "nanoTime", "J")?.j()?;
            let now = env.call_static_method("java/lang/System", "nanoTime", "()J", &[])?.j()?;
            // Where it's playing now: the timestamp's frame, moved on by the time since.
            let playing = played as f64 + (now - then) as f64 * self.rate as f64 / 1e9;
            let ms = (written as f64 - playing) * 1000.0 / self.rate as f64;
            Ok((0.0..2000.0).contains(&ms).then_some(ms as u32))
        })
    }
}

/// The writing thread stopped on its own (not by `Track`'s drop): says why, and calls `lost`.
fn gone(why: &str, stop: &AtomicBool, lost: &impl Fn()) {
    if !stop.load(Ordering::Relaxed) {
        log::warn!("audio: AudioTrack stopped taking samples: {why}");
        lost();
    }
}

/// `new AudioTrack.Builder()`, for music, on the deep-buffer output, playing float samples
/// as they're written.
fn build<'a>(env: &mut JNIEnv<'a>, rate: i32, mask: i32, bytes: i32) -> jni::errors::Result<JObject<'a>> {
    const ATTRS: &str = "android/media/AudioAttributes$Builder";
    const FORMAT: &str = "android/media/AudioFormat$Builder";
    const TRACK: &str = "android/media/AudioTrack$Builder";
    let attrs = env.new_object(ATTRS, "()V", &[])?;
    env.call_method(&attrs, "setUsage", "(I)Landroid/media/AudioAttributes$Builder;", &[USAGE_MEDIA.into()])?;
    env.call_method(&attrs, "setContentType", "(I)Landroid/media/AudioAttributes$Builder;", &[CONTENT_TYPE_MUSIC.into()])?;
    let attrs = env.call_method(&attrs, "build", "()Landroid/media/AudioAttributes;", &[])?.l()?;
    let format = env.new_object(FORMAT, "()V", &[])?;
    env.call_method(&format, "setEncoding", "(I)Landroid/media/AudioFormat$Builder;", &[ENCODING_PCM_FLOAT.into()])?;
    env.call_method(&format, "setSampleRate", "(I)Landroid/media/AudioFormat$Builder;", &[rate.into()])?;
    env.call_method(&format, "setChannelMask", "(I)Landroid/media/AudioFormat$Builder;", &[mask.into()])?;
    let format = env.call_method(&format, "build", "()Landroid/media/AudioFormat;", &[])?.l()?;
    let builder = env.new_object(TRACK, "()V", &[])?;
    env.call_method(&builder, "setAudioAttributes", "(Landroid/media/AudioAttributes;)Landroid/media/AudioTrack$Builder;", &[(&attrs).into()])?;
    env.call_method(&builder, "setAudioFormat", "(Landroid/media/AudioFormat;)Landroid/media/AudioTrack$Builder;", &[(&format).into()])?;
    env.call_method(&builder, "setBufferSizeInBytes", "(I)Landroid/media/AudioTrack$Builder;", &[bytes.into()])?;
    env.call_method(&builder, "setTransferMode", "(I)Landroid/media/AudioTrack$Builder;", &[MODE_STREAM.into()])?;
    env.call_method(&builder, "setPerformanceMode", "(I)Landroid/media/AudioTrack$Builder;", &[PERFORMANCE_MODE_POWER_SAVING.into()])?;
    env.call_method(&builder, "build", "()Landroid/media/AudioTrack;", &[])?.l()
}

/// The Java VM `initAndroidContext` kept.
fn java_vm() -> Result<JavaVM, String> {
    let ctx = ndk_context::android_context();
    if ctx.vm().is_null() {
        return Err("no Java VM yet".into());
    }
    // SAFETY: the Java VM `initAndroidContext` kept, alive for the life of the process.
    unsafe { JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())
}

/// Runs `f`, with what Java threw cleared (and logged) so the next call can go on.
fn checked<'local, T>(env: &mut JNIEnv<'local>, f: impl FnOnce(&mut JNIEnv<'local>) -> jni::errors::Result<T>) -> Result<T, String> {
    let result = f(env);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.map_err(|e| e.to_string())
}
