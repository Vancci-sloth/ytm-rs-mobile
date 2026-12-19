//! Parallel, seek-aware HTTP audio buffer.
//!
//! The file is split into fixed blocks fetched by a few concurrent range requests.
//! Workers always claim the first missing block at or after the one a reader is
//! waiting on, so playback start and seeks are served first and the rest fills in
//! around them. Reads of a missing block block until it arrives (or the download fails).
//!
//! An HLS stream (`Media::Segments`) is buffered the same way, a segment per block.
//!
//! Several readers may share one buffer (the audio engine opens a second, seekable
//! decoder when the user seeks); the download stops once the last reader is dropped.

use std::future::Future;
use std::io::{self, Read, Seek, SeekFrom};
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use bytes::Bytes;

/// The first block is small: a decoder opens after a few hundred bytes (and reads
/// progressively from live chunks before block 0 even finishes). The next `RAMP` blocks
/// double, and the rest are `BLOCK`s. Contiguous file blocks are fetched in streaming
/// HTTP spans up to `SPAN_BYTES` (~1 MiB) so TCP stays at full congestion window without
/// inter-block RTT bubbles while preserving 1 MiB PO-token cutoff detection.
const FIRST: u64 = 32 * 1024;
const RAMP: usize = 3;
const BLOCK: u64 = FIRST << RAMP;
/// Maximum contiguous byte span per HTTP range request for file/feed streams (1 MiB).
/// Starting at block 0 this covers blocks 0..6 (992 KiB < 1 MiB); later spans cover 4 × 256 KiB.
const SPAN_BYTES: u64 = 1024 * 1024;
const WORKERS: usize = 4;
/// Tries per span before the download gives up, waiting a little longer each time
/// (about half a minute in all): long enough to ride out a dropped connection.
const RETRIES: u32 = 6;
/// A response that delivers nothing for this long is dead; a slow one that keeps
/// delivering is fine, however long the block takes.
const STALL: Duration = Duration::from_secs(15);
/// The same for the block a reader is waiting on: playback is silent meanwhile. A phone
/// that changed cells or lost signal for a moment leaves its connections dead without a
/// word, and a new one gets going at once; one given up on that was only slow costs its
/// handshake, since the next request goes on from what it got.
const WAITED_STALL: Duration = Duration::from_secs(4);
/// Fallback check interval for stall/hedge timers (`changed.notified()` wakes seeks immediately).
const TICK: Duration = Duration::from_millis(200);
/// googlevideo occasionally starts rejecting a URL partway through (HTTP 403);
/// a freshly resolved URL for the same video resumes the download.
const MAX_REFRESHES: u32 = 2;
/// A prefetch only fetches this much (224 KB of a file, ~7 s at 256 kbps and twice that
/// at 128; two HLS segments) until playback actually opens it: enough to start at once,
/// without holding a whole extra song in memory.
const HEAD_BLOCKS: usize = RAMP;
const HEAD_SEGMENTS: usize = 2;

/// How many blocks of a file or segments of an HLS stream (`segmented`) a prefetch takes.
fn head(segmented: bool) -> usize {
    if segmented { HEAD_SEGMENTS } else { HEAD_BLOCKS }
}
/// Files larger than this (about 20 minutes at 256 kbps: long mixes, whole albums in
/// one video) aren't kept whole. Each reader keeps a window around where it reads,
/// `AHEAD` blocks forward (about 5 minutes at 256 kbps) and `BEHIND` back; the rest is dropped and
/// fetched again if a seek goes back to it.
const WINDOWED_FROM: u64 = 40 * 1024 * 1024;
const AHEAD: usize = 40;
const BEHIND: usize = 8;

/// Where the doubling blocks end: `FIRST` + 2 × `FIRST` + 4 × `FIRST`.
const RAMP_END: u64 = FIRST * ((1 << RAMP) - 1);

/// Block `idx`'s first byte in a file.
fn block_start(idx: usize) -> u64 {
    if idx <= RAMP { FIRST * ((1 << idx) - 1) } else { RAMP_END + (idx - RAMP) as u64 * BLOCK }
}

/// The block holding byte `pos` of a file.
fn block_of(pos: u64) -> usize {
    if pos < RAMP_END { (pos / FIRST + 1).ilog2() as usize } else { RAMP + ((pos - RAMP_END) / BLOCK) as usize }
}

/// How many blocks a file of `total` bytes takes.
fn block_count(total: u64) -> usize {
    if total == 0 { 0 } else { block_of(total - 1) + 1 }
}

/// What a download fetches.
#[derive(Clone)]
pub enum Media {
    /// One file, in ranges: `FIRST` bytes, twice and four times that, then `BLOCK`s.
    File(String),
    /// A podcast feed's file on its own server: the same ranges, asked for in a
    /// `Range` header (googlevideo's `&range=` means nothing there).
    Feed(String),
    /// An HLS playlist's segments, one block each.
    Segments(Vec<String>),
    /// HLS segments carrying audio and video in MPEG-TS. Only the AAC is buffered.
    TransportStream(Vec<String>),
}

/// Resolves fresh URLs for the same video and format.
pub type Refresh = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = anyhow::Result<Media>> + Send>> + Send + Sync>;

pub struct DownloadFailure {
    pub reason: String,
    pub offer_backup: bool,
}

/// Progressively received bytes of a block before it finishes.
/// Strictly append-only until moved into `blocks[idx]`, so readers can decode TCP packet #1
/// immediately without waiting for the entire block or HLS segment to finish.
#[derive(Default)]
struct LiveBlock {
    chunks: Vec<Bytes>,
    len: usize,
}

impl LiveBlock {
    fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn push(&mut self, chunk: Bytes) {
        if !chunk.is_empty() {
            self.len += chunk.len();
            self.chunks.push(chunk);
        }
    }

    fn copy_at(&self, mut off: usize, out: &mut [u8]) -> usize {
        if off >= self.len || out.is_empty() {
            return 0;
        }
        let mut written = 0;
        for c in &self.chunks {
            if off >= c.len() {
                off -= c.len();
                continue;
            }
            let avail = &c[off..];
            let take = avail.len().min(out.len() - written);
            out[written..written + take].copy_from_slice(&avail[..take]);
            written += take;
            off = 0;
            if written == out.len() {
                break;
            }
        }
        written
    }

    fn snapshot(&self) -> Bytes {
        match self.chunks.as_slice() {
            [] => Bytes::new(),
            [only] => only.clone(),
            many => {
                let mut buf = bytes::BytesMut::with_capacity(self.len);
                for c in many {
                    buf.extend_from_slice(c);
                }
                buf.freeze()
            }
        }
    }

    fn take_bytes(&mut self) -> Bytes {
        self.len = 0;
        let chunks = std::mem::take(&mut self.chunks);
        match chunks.len() {
            0 => Bytes::new(),
            1 => chunks.into_iter().next().unwrap(),
            _ => {
                let total: usize = chunks.iter().map(Bytes::len).sum();
                let mut buf = bytes::BytesMut::with_capacity(total);
                for c in chunks {
                    buf.extend_from_slice(&c);
                }
                buf.freeze()
            }
        }
    }
}

struct Inner {
    blocks: Vec<Option<Bytes>>,
    in_flight: Vec<bool>,
    /// Concurrent HTTP streaming workers currently fetching a span (`claim_span`).
    active_spans: usize,
    /// Block a reader most recently needed; workers prioritize from here.
    want: usize,
    error: Option<String>,
    /// The download stopped on HTTP 403s that fresh URLs didn't get past.
    refused: bool,
    after_bot_check: bool,
    readers: usize,
    /// Set once a reader existed and all were dropped.
    cancelled: bool,
    /// Blocks the workers may fetch; lifted to all of them when a reader opens.
    limit: usize,
    /// Each open reader's id and the block it last read (windowed files keep only
    /// what's near these).
    wants: Vec<(u64, usize)>,
    windowed: bool,
    /// Blocks fetched at least once, and how many: the download counts as finished
    /// once each was, even if a windowed file has dropped some since.
    ever: Vec<bool>,
    fetched: usize,
    /// A download nobody will be waiting on (`Shared::whole_at_once`): every worker from
    /// the start.
    whole: bool,
    /// The blocks readers are waiting on now, one entry per waiting reader.
    blocked: Vec<usize>,
    /// Live chunks received so far for each incomplete block (both while streaming and
    /// when a request yields or fails partway through).
    live: Vec<LiveBlock>,
    /// Where to go on from once the first block is in (`Shared::fetch_from`).
    then: Option<usize>,
}

impl Inner {
    /// Whether block `i` belongs in memory now.
    fn in_window(&self, i: usize) -> bool {
        !self.windowed || self.wants.is_empty() || self.wants.iter().any(|&(_, w)| i + BEHIND >= w && i < w + AHEAD)
    }

    /// A reader waits on a block nobody's fetching (after a seek, mostly): the request for
    /// span `cur..end`, now receiving `cur`, makes way for it, else it would wait for the
    /// rest to finish first, which on a slow line takes seconds. Also when the reader
    /// jumped to a later block of this span (`cur+1..end`), and during playback (`!whole`)
    /// whenever a reader waits on another block, so the line is all its own.
    fn yields_span(&self, cur: usize, end: usize) -> bool {
        self.blocked
            .iter()
            .any(|&b| b != cur && self.blocks[b].is_none() && (!self.in_flight[b] || (cur + 1..end).contains(&b) || !self.whole))
    }

    /// A reader is waiting on block `idx`.
    fn awaited(&self, idx: usize) -> bool {
        self.blocked.contains(&idx)
    }
}

enum SpanClaim {
    /// Contiguous range of blocks `start..end` to fetch in a single streaming request.
    Span(std::ops::Range<usize>),
    Wait,
    Done,
}

struct Look {
    stall: Duration,
    hedge_after: Option<Duration>,
    yields: bool,
}

/// How fast the line is, as `proxy` measures it: how many spans are fetched at once
/// (`Shared::parallel_spans`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Fast,
    Slow,
    VerySlow,
}

impl Line {
    fn now() -> Self {
        if crate::proxy::is_very_slow_link() {
            Line::VerySlow
        } else if crate::proxy::is_slow_link() {
            Line::Slow
        } else {
            Line::Fast
        }
    }
}

/// Responses delivering audio right now, every download's: a transfer measures the line
/// (`proxy::record_throughput`) only while it has it to itself.
static STREAMING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// One response delivering audio, counted in `STREAMING` while it lives.
struct Streaming;

impl Streaming {
    fn start() -> Self {
        STREAMING.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Streaming
    }

    /// No other response is delivering audio.
    fn alone() -> bool {
        STREAMING.load(std::sync::atomic::Ordering::Relaxed) <= 1
    }
}

impl Drop for Streaming {
    fn drop(&mut self) {
        STREAMING.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Stream buffers alive, for the `YTM_MEM` dev log.
pub static LIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

impl Drop for Shared {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

pub struct Shared {
    inner: Mutex<Inner>,
    ready: Condvar,
    pub total: u64,
    /// Track length reported by the stream metadata (0 if unknown).
    pub duration_ms: u64,
    /// YouTube's loudness for this stream, in dB above its -14 LUFS target.
    pub loudness_db: Option<f32>,
    /// Opus in WebM (or Ogg, a saved .opus); otherwise AAC in MP4, or ADTS in HLS segments.
    pub opus: bool,
    /// A podcast feed's file (`Media::Feed`): MP3 mostly, which seeks by estimate,
    /// since an exact seek in MP3 reads every frame before the spot.
    pub feed: bool,
    /// HLS: each segment's start (s). Its blocks are the segments.
    pub segments: Option<Arc<[f64]>>,
    /// Flips to true once the download task has stopped (complete, failed or cancelled).
    done: tokio::sync::watch::Sender<bool>,
    /// Wakes waiting workers: `limit` lifted, a reader moved or left, or stopped.
    changed: tokio::sync::Notify,
    /// Set when the download fails, for lock-free checks on the audio callback thread.
    failed: Arc<std::sync::atomic::AtomicBool>,
    /// Told once when the download fails on HTTP 403s that fresh URLs didn't get past. Held
    /// while it runs: no other worker's failure is heard before it's done.
    on_refused: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// `on_refused` was told.
    refusal_told: std::sync::atomic::AtomicBool,
    /// A step down to play on a starved line (`innertube::reduced`): never kept.
    reduced: std::sync::atomic::AtomicBool,
}

impl Shared {
    /// A buffer for `total` bytes. `head_only` (a prefetch) fetches just the start until
    /// a reader opens it.
    pub fn new(total: u64, duration_ms: u64, loudness_db: Option<f32>, opus: bool, head_only: bool) -> Arc<Self> {
        Self::build(block_count(total), total, total > WINDOWED_FROM, duration_ms, loudness_db, opus, false, None, head_only)
    }

    /// A buffer for a podcast feed's file of `total` bytes.
    pub fn feed(total: u64, duration_ms: u64, head_only: bool) -> Arc<Self> {
        Self::build(block_count(total), total, total > WINDOWED_FROM, duration_ms, None, false, true, None, head_only)
    }

    /// A buffer for an HLS stream's segments, starting at `starts` (s).
    pub fn segmented(starts: Vec<f64>, duration_ms: u64, loudness_db: Option<f32>, head_only: bool) -> Arc<Self> {
        // About as many segments (~7 s) as a windowed file has blocks (~8 s at 256 kbps).
        let windowed = starts.len() as u64 > WINDOWED_FROM / BLOCK;
        Self::build(starts.len(), 0, windowed, duration_ms, loudness_db, false, false, Some(starts.into()), head_only)
    }

    #[allow(clippy::too_many_arguments)]
    fn build(n: usize, total: u64, windowed: bool, duration_ms: u64, loudness_db: Option<f32>, opus: bool, feed: bool, segments: Option<Arc<[f64]>>, head_only: bool) -> Arc<Self> {
        let limit = if head_only { head(segments.is_some()).min(n) } else { n };
        LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Arc::new(Self {
            inner: Mutex::new(Inner {
                blocks: vec![None; n],
                in_flight: vec![false; n],
                active_spans: 0,
                want: 0,
                error: None,
                refused: false,
                after_bot_check: false,
                readers: 0,
                cancelled: false,
                limit,
                wants: Vec::new(),
                windowed,
                ever: vec![false; n],
                fetched: 0,
                whole: false,
                blocked: Vec::new(),
                live: (0..n).map(|_| LiveBlock::default()).collect(),
                then: None,
            }),
            ready: Condvar::new(),
            total,
            duration_ms,
            loudness_db,
            opus,
            feed,
            segments,
            done: tokio::sync::watch::Sender::new(false),
            changed: tokio::sync::Notify::new(),
            failed: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            on_refused: Mutex::new(None),
            refusal_told: std::sync::atomic::AtomicBool::new(false),
            reduced: std::sync::atomic::AtomicBool::new(false),
        })
    }

    /// A buffer that already holds the whole file (a downloaded song).
    pub fn from_bytes(data: Vec<u8>, duration_ms: u64, loudness_db: Option<f32>) -> Arc<Self> {
        let total = data.len() as u64;
        let data = Bytes::from(data);
        // A saved song is AAC in an .m4a, or Opus: an .opus (Ogg), or WebM as YouTube sent it.
        let opus = data.starts_with(b"OggS") || data.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
        let shared = Self::new(total, duration_ms, loudness_db, opus, false);
        let n = shared.inner.lock().unwrap().blocks.len();
        let blocks: Vec<Option<Bytes>> = (0..n).map(|i| Some(data.slice(block_start(i) as usize..block_start(i + 1).min(total) as usize))).collect();
        {
            let mut inner = shared.inner.lock().unwrap();
            inner.blocks = blocks;
            inner.windowed = false;
            inner.ever = vec![true; n];
            inner.fetched = n;
        }
        shared.done.send_replace(true);
        shared
    }

    /// The whole file, once every block has arrived (a download nobody's reading).
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let inner = self.inner.lock().unwrap();
        let mut out = Vec::with_capacity(self.total as usize);
        for b in &inner.blocks {
            out.extend_from_slice(b.as_ref()?);
        }
        Some(out)
    }

    /// Every block is in memory: readers never wait and the buffer can be replayed.
    pub fn is_complete(&self) -> bool {
        self.inner.lock().unwrap().blocks.iter().all(Option::is_some)
    }

    /// How much of the song's start is in memory, unbroken: reading that far won't wait
    /// on the download. (Estimated from its bytes, outside HLS, including live bytes.)
    pub fn head_in_memory(&self) -> Duration {
        let inner = self.inner.lock().unwrap();
        let n = inner.blocks.iter().take_while(|b| b.is_some()).count();
        let secs = match &self.segments {
            _ if n == inner.blocks.len() => self.duration_ms as f64 / 1000.0,
            Some(starts) => starts.get(n).copied().unwrap_or(0.0),
            None => {
                let bytes = block_start(n).saturating_add(inner.live.get(n).map_or(0, |l| l.len as u64)).min(self.total);
                bytes as f64 / self.total.max(1) as f64 * self.duration_ms as f64 / 1000.0
            }
        };
        Duration::from_secs_f64(secs.max(0.0))
    }

    /// Approximate audio buffered ahead of the reader (`want`), in seconds.
    pub fn buffered_ahead(&self) -> Duration {
        let inner = self.inner.lock().unwrap();
        Duration::from_secs_f64(self.ahead_secs(&inner).max(0.0))
    }

    fn ahead_secs(&self, inner: &Inner) -> f64 {
        let n = inner.blocks.len();
        let from = inner.want.min(n);
        let to = (from..n).find(|&i| inner.blocks[i].is_none()).unwrap_or(n);
        let mut ahead = self.secs_at(to, n) - self.secs_at(from, n);
        if self.segments.is_none() && to < n && !inner.live[to].is_empty() && self.total > 0 {
            let secs = if self.duration_ms > 0 { self.duration_ms as f64 / 1000.0 } else { self.total as f64 / 16_000.0 };
            ahead += inner.live[to].len as f64 / self.total as f64 * secs;
        }
        ahead.max(0.0)
    }

    /// Wait up to `max_wait` for a prefetch's worth (`head`: 224 KB, ~7 s at 256 kbps, or
    /// two HLS segments) to land in memory, so a staged gapless track doesn't stall the
    /// audio callback on the network right after handoff.
    pub fn warm_head(&self, max_wait: Duration) {
        let deadline = std::time::Instant::now() + max_wait;
        let mut inner = self.inner.lock().unwrap();
        let need = head(self.segments.is_some()).min(inner.blocks.len());
        while !inner.cancelled && inner.error.is_none() && (0..need).any(|i| inner.blocks[i].is_none()) {
            let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) else {
                break;
            };
            let (guard, res) = self.ready.wait_timeout(inner, left).unwrap();
            inner = guard;
            if res.timed_out() {
                break;
            }
        }
    }

    /// Wait until the download stops, however it ends.
    #[cfg(test)]
    pub async fn finished(&self) {
        let _ = self.done.subscribe().wait_for(|d| *d).await;
    }

    /// Why the download stopped early, if it failed.
    pub fn error(&self) -> Option<String> {
        self.inner.lock().unwrap().error.clone()
    }

    /// The download failed on HTTP 403s that fresh URLs didn't get past.
    pub fn refused(&self) -> bool {
        self.inner.lock().unwrap().refused
    }

    /// Runs `f` when the download fails on HTTP 403s that fresh URLs didn't get past, as
    /// it fails: before a reader hears of it.
    pub fn on_refused(&self, f: impl FnOnce() + Send + 'static) {
        *self.on_refused.lock().unwrap() = Some(Box::new(f));
    }

    /// `on_refused` was told: this download's refusal is on record.
    pub fn refusal_told(&self) -> bool {
        self.refusal_told.load(std::sync::atomic::Ordering::Acquire)
    }

    /// This stream is a step down to play on a starved line: it's not to be kept.
    pub fn mark_reduced(&self) {
        self.reduced.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// See [`mark_reduced`](Self::mark_reduced).
    pub fn is_reduced(&self) -> bool {
        self.reduced.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn mark_after_bot_check(&self) {
        self.inner.lock().unwrap().after_bot_check = true;
    }

    pub fn failure(&self) -> Option<DownloadFailure> {
        let inner = self.inner.lock().unwrap();
        Some(DownloadFailure {
            reason: inner.error.as_ref()?.clone(),
            offer_backup: inner.after_bot_check && inner.refused,
        })
    }

    /// A block a reader may need now is still to come (a windowed file counts only its
    /// window): downloads in the background make way for it.
    pub fn filling(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        !inner.cancelled && inner.error.is_none() && (0..inner.limit).any(|i| inner.blocks[i].is_none() && inner.in_window(i))
    }

    /// Stopped: cancelled, or every reader it had is gone.
    pub fn abandoned(&self) -> bool {
        self.inner.lock().unwrap().cancelled
    }

    /// Stop downloading (e.g. a prefetch that was superseded).
    pub fn cancel(&self) {
        self.inner.lock().unwrap().cancelled = true;
        self.ready.notify_all();
        self.changed.notify_waiters();
    }

    /// Interrupt all the workers, including requests and retries already in progress.
    async fn stopped(&self) {
        loop {
            // Register before checking, so a stop between the check and await is seen.
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            {
                let inner = self.inner.lock().unwrap();
                if inner.cancelled || inner.error.is_some() {
                    return;
                }
            }
            changed.await;
        }
    }

    /// Fetch with every worker from the start: a download saved to a file, which nobody
    /// listens to as it comes (see `parallel_spans`).
    pub fn whole_at_once(&self) {
        self.inner.lock().unwrap().whole = true;
        self.changed.notify_waiters();
    }

    /// Fetch from `secs` into the song on, for a reader that will start there, after the
    /// first block, which a decoder reads to open.
    pub fn fetch_from(&self, secs: f64) {
        let mut inner = self.inner.lock().unwrap();
        let n = inner.blocks.len();
        let k = (0..n).take_while(|&i| self.secs_at(i, n) <= secs).count().saturating_sub(1);
        if inner.blocks.first().is_some_and(Option::is_some) {
            inner.want = k;
        } else {
            inner.then = Some(k);
        }
        drop(inner);
        self.changed.notify_waiters();
    }

    /// About where in the song block `idx` of `n` starts (s): exact in HLS, estimated
    /// from its bytes in a file (at 128 kbps if its length isn't known).
    fn secs_at(&self, idx: usize, n: usize) -> f64 {
        let secs = self.duration_ms as f64 / 1000.0;
        match &self.segments {
            Some(starts) => starts.get(idx).copied().unwrap_or(secs),
            None if secs > 0.0 && self.total > 0 => block_start(idx.min(n)).min(self.total) as f64 / self.total as f64 * secs,
            None => block_start(idx.min(n)) as f64 / 16_000.0,
        }
    }

    /// How many spans may be fetched at once (`claim_span`). Spans fetched together share
    /// the line and land together, so the one playback needs next lands as late as the
    /// last: more at once only once what's in memory covers it.
    /// - Offline downloads (`whole`): 2 workers on very slow links, 4 on 4G/Wi-Fi.
    /// - File playback (1 MiB spans): 1 worker during startup/low buffer (zero slow-start
    ///   contention), 2 workers once >= 20 s buffered (eliminates inter-span RTT gaps),
    ///   scaling up to 4 on fast links so the track finishes and frees the mobile radio.
    /// - HLS playback (~112 KB segments): 1 worker for segment 0 (instant first sound),
    ///   then 2 workers on 3G/weak 3G (pipelining away per-segment RTT gaps), up to 4 on 4G.
    fn parallel_spans(&self, inner: &Inner, line: Line) -> usize {
        let very_slow = line == Line::VerySlow;
        let slow = very_slow || line == Line::Slow;
        if inner.whole {
            return if very_slow { 2 } else { WORKERS };
        }
        let ahead = self.ahead_secs(inner);
        if self.segments.is_some() {
            if ahead < 5.0 {
                1
            } else if very_slow {
                2
            } else if slow {
                if ahead >= 20.0 { 3 } else { 2 }
            } else {
                (1 + (ahead / 6.0) as usize).min(WORKERS)
            }
        } else if ahead < 16.0 {
            1
        } else if very_slow {
            if ahead >= 22.0 { 2 } else { 1 }
        } else if slow {
            2
        } else {
            (1 + (ahead / 12.0) as usize).min(WORKERS)
        }
    }

    /// Claim the highest-priority missing block, and for file/feed streams (`multi_block`)
    /// extend it into a contiguous streaming span up to `SPAN_BYTES` (~1 MiB).
    fn claim_span(&self, multi_block: bool) -> SpanClaim {
        self.claim_span_on(multi_block, Line::now())
    }

    /// [`claim_span`](Self::claim_span) on a line as fast as `line`.
    fn claim_span_on(&self, multi_block: bool, line: Line) -> SpanClaim {
        let mut inner = self.inner.lock().unwrap();
        if inner.cancelled || inner.error.is_some() {
            return SpanClaim::Done;
        }
        let n = inner.blocks.len();
        let start = inner.want.min(n.saturating_sub(1));
        let flying = inner.active_spans;
        let allowed = self.parallel_spans(&inner, line);
        let fail_from = FAIL_FROM.load(std::sync::atomic::Ordering::Relaxed);
        let refuse_from = REFUSE_FROM.load(std::sync::atomic::Ordering::Relaxed);
        let mut missing = false;
        for i in (start..n).chain(0..start) {
            if inner.blocks[i].is_some() {
                continue;
            }
            let needed = !std::mem::replace(&mut missing, true) || inner.awaited(i);
            if inner.in_flight[i] {
                continue;
            }
            if i < inner.limit && inner.in_window(i) && (needed || flying < allowed) {
                let mut end = i + 1;
                // Extend into a contiguous multi-block span unless this is block 0 of a
                // partway-reopen (`then` jumps away right after block 0).
                if multi_block && !(i == 0 && inner.then.is_some()) {
                    let span_origin = block_start(i);
                    while end < n
                        && end < inner.limit
                        && inner.in_window(end)
                        && inner.blocks[end].is_none()
                        && !inner.in_flight[end]
                        && inner.live[end].is_empty()
                        && end != fail_from
                        && end != refuse_from
                        && block_start(end + 1).min(self.total) - span_origin <= SPAN_BYTES
                    {
                        end += 1;
                    }
                }
                inner.in_flight[i..end].fill(true);
                inner.active_spans += 1;
                return SpanClaim::Span(i..end);
            }
        }
        if missing || (inner.windowed && inner.readers > 0) { SpanClaim::Wait } else { SpanClaim::Done }
    }

    /// Release `in_flight` flags for unfinished blocks in `rem` and decrement `active_spans`.
    fn release_span(&self, rem: std::ops::Range<usize>) {
        let mut inner = self.inner.lock().unwrap();
        for i in rem {
            inner.in_flight[i] = false;
        }
        inner.active_spans = inner.active_spans.saturating_sub(1);
        drop(inner);
        self.changed.notify_waiters();
    }

    /// Bytes already received (and published) for incomplete block `idx`.
    fn live_len(&self, idx: usize) -> usize {
        self.inner.lock().unwrap().live[idx].len
    }

    /// Exact byte size of file block `idx`.
    fn block_len(&self, idx: usize) -> usize {
        (block_start(idx + 1).min(self.total) - block_start(idx)) as usize
    }

    /// Append a live chunk to block `idx` and wake waiting readers immediately.
    fn push_live(&self, idx: usize, chunk: Bytes) {
        if chunk.is_empty() {
            return;
        }
        let mut inner = self.inner.lock().unwrap();
        if inner.blocks[idx].is_some() {
            return;
        }
        inner.live[idx].push(chunk);
        drop(inner);
        self.ready.notify_all();
    }

    /// Append the final piece of block `idx` (if any) and mark the block complete.
    fn finish_live_block(&self, idx: usize, tail: Bytes) {
        let mut inner = self.inner.lock().unwrap();
        if !tail.is_empty() {
            inner.live[idx].push(tail);
        }
        let data = inner.live[idx].take_bytes();
        self.put_locked(&mut inner, idx, data);
        drop(inner);
        self.ready.notify_all();
        self.changed.notify_waiters();
    }

    /// Stream an arbitrary network chunk across consecutive file blocks in `cur..end`.
    fn push_file_chunk(&self, cur: &mut usize, end: usize, mut chunk: Bytes) {
        while !chunk.is_empty() && *cur < end {
            let idx = *cur;
            let b_len = self.block_len(idx);
            let have = self.live_len(idx);
            let need = b_len.saturating_sub(have);
            let take = chunk.len().min(need);
            let piece = chunk.split_to(take);
            if have + take >= b_len {
                self.finish_live_block(idx, piece);
                *cur += 1;
            } else {
                self.push_live(idx, piece);
            }
        }
    }

    /// Stall timeout, proactive hedge delay, and seek-yield check for a span currently
    /// receiving block `cur` of `cur..end`.
    fn look_span(&self, cur: usize, end: usize, got_headers: bool) -> Look {
        let inner = self.inner.lock().unwrap();
        let yields = inner.yields_span(cur, end);
        let awaited = inner.awaited(cur);
        let is_head_missing = inner.readers > 0
            && cur >= inner.want
            && (inner.want..cur).all(|i| inner.blocks[i].is_some());
        let ahead = self.ahead_secs(&inner);
        let rtt = crate::proxy::observed_rtt().unwrap_or(Duration::from_millis(250));
        let stall = if awaited {
            WAITED_STALL
        } else if is_head_missing && got_headers && ahead < 20.0 {
            Duration::from_secs(8)
        } else {
            STALL
        };
        let hedge_after = if awaited {
            if got_headers {
                Some((rtt * 4).clamp(Duration::from_millis(1200), Duration::from_millis(1800)))
            } else {
                Some((rtt * 6).clamp(Duration::from_millis(1800), Duration::from_millis(2600)))
            }
        } else if is_head_missing && ahead < 20.0 {
            if got_headers {
                Some((rtt * 5).clamp(Duration::from_millis(1600), Duration::from_millis(2200)))
            } else {
                Some((rtt * 6).clamp(Duration::from_millis(2200), Duration::from_millis(3000)))
            }
        } else {
            None
        };
        Look { stall, hedge_after, yields }
    }

    fn put_locked(&self, inner: &mut Inner, idx: usize, data: Bytes) {
        inner.blocks[idx] = Some(data);
        inner.in_flight[idx] = false;
        inner.live[idx] = LiveBlock::default();
        if idx == 0
            && let Some(k) = inner.then.take()
            && inner.readers == 0
        {
            inner.want = k;
        }
        if !std::mem::replace(&mut inner.ever[idx], true) {
            inner.fetched += 1;
            if inner.fetched == inner.blocks.len() {
                self.done.send_replace(true);
            }
        }
        if inner.windowed && !inner.wants.is_empty() {
            for i in 0..inner.blocks.len() {
                if inner.blocks[i].is_some() && !inner.in_window(i) {
                    inner.blocks[i] = None;
                }
            }
        }
    }

    fn put(&self, idx: usize, data: Bytes) {
        let mut inner = self.inner.lock().unwrap();
        self.put_locked(&mut inner, idx, data);
        drop(inner);
        self.ready.notify_all();
        // More in memory ahead of the reader may let more blocks be fetched at once.
        self.changed.notify_waiters();
    }

    /// Lock-free flag that flips to true if this download fails partway through.
    pub fn failed_flag(&self) -> Arc<std::sync::atomic::AtomicBool> {
        self.failed.clone()
    }

    /// `for_good`: refused on every fresh URL too, which `on_refused` hears of.
    fn fail(&self, err: String, refused: bool, for_good: bool) {
        log::error!("download failed: {err}");
        // Told first, and any other worker's failure waits for it: the song may be reopened
        // as soon as its reader hears.
        let mut hook = self.on_refused.lock().unwrap();
        if for_good && let Some(tell) = hook.take() {
            tell();
            self.refusal_told.store(true, std::sync::atomic::Ordering::Release);
        }
        drop(hook);
        FAIL_FROM.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
        self.failed.store(true, std::sync::atomic::Ordering::Release);
        let mut inner = self.inner.lock().unwrap();
        inner.error = Some(err);
        inner.refused = refused;
        drop(inner);
        self.ready.notify_all();
        self.changed.notify_waiters();
    }

    /// `fail`, for other modules' tests.
    #[cfg(test)]
    pub fn fail_for_test(&self, err: &str, refused: bool, for_good: bool) {
        self.fail(err.into(), refused, for_good);
    }
}

/// The current URLs plus how many times they have been replaced.
struct UrlSlot {
    url: tokio::sync::Mutex<(Media, u32)>,
    refresh: Option<Refresh>,
    /// Segments the buffer has: fresh ones must be the same.
    segments: Option<usize>,
}

impl UrlSlot {
    /// Replace the URL if `seen` is still current; returns false when out of refreshes.
    async fn renew(&self, seen: u32) -> bool {
        let mut slot = self.url.lock().await;
        if slot.1 != seen {
            return true; // another worker already refreshed it
        }
        let Some(refresh) = self.refresh.as_ref() else { return false };
        if slot.1 >= MAX_REFRESHES {
            log::warn!("stream URL still refused after {MAX_REFRESHES} refreshes");
            return false;
        }
        match refresh().await {
            // The buffer is laid out for the stream it started with.
            Ok(Media::Segments(urls) | Media::TransportStream(urls)) if Some(urls.len()) != self.segments => {
                log::warn!("stream URL refresh: {} segments for a buffer of {:?}", urls.len(), self.segments);
                false
            }
            Ok(media) if std::mem::discriminant(&media) != std::mem::discriminant(&slot.0) => {
                log::warn!("stream URL refresh: the media type changed");
                false
            }
            Ok(media) => {
                log::info!("stream URL refreshed after 403");
                *slot = (media, slot.1 + 1);
                true
            }
            Err(e) => {
                log::warn!("stream URL refresh failed: {e:#}");
                false
            }
        }
    }

    /// Moves a stream that `tried_host` couldn't be reached on, or that sent nothing from
    /// there, to the other host its URLs name (`second_host`): a file's URL, or all of an
    /// HLS stream's segments. True when it's on another host now, by this or another
    /// worker's doing; false when there's none left to try.
    async fn fall_back(&self, tried_host: &str) -> bool {
        let mut slot = self.url.lock().await;
        let urls: &mut [String] = match &mut slot.0 {
            Media::File(url) => std::slice::from_mut(url),
            Media::Segments(urls) | Media::TransportStream(urls) => urls,
            Media::Feed(_) => return false,
        };
        if !urls.iter().any(|u| host_of(u) == Some(tried_host)) {
            return true;
        }
        // All of them or none: segments on two hosts would be two streams to keep track of.
        let Some(next) = urls.iter().map(|u| second_host(u)).collect::<Option<Vec<String>>>() else { return false };
        log::warn!("stream host unreachable or not answering, trying the other one YouTube named");
        urls.clone_from_slice(&next);
        true
    }
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    rest.split(['/', ':', '?']).next()
}

/// The same googlevideo URL on the second host YouTube names for it (#342), as its web
/// player falls back to: `mn` lists the server cluster of the host the URL is on and a
/// second one, `fvip` which server of that second one ("rr{fvip}---{mn[1]}"). `None` for
/// any other URL, and for one already there.
pub(crate) fn second_host(url: &str) -> Option<String> {
    let host = host_of(url)?;
    if !host.ends_with(".googlevideo.com") {
        return None;
    }
    // In the query ("&mn=…"), or in the path as HLS segments have them ("/mn/…/").
    let param = |name: &str| {
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).or_else(|| {
            let mut parts = path.split('/');
            parts.find(|p| *p == name)?;
            parts.next()
        })
    };
    // Commas come percent-encoded too ("sn-a%2Csn-b").
    let mn = param("mn")?.replace("%2C", ",").replace("%2c", ",");
    let cluster = mn.split(',').nth(1)?;
    let server = param("fvip")?;
    let fits = |s: &str, ok: fn(char) -> bool| !s.is_empty() && s.chars().all(ok);
    if !cluster.starts_with("sn-") || !fits(cluster, |c| c.is_ascii_alphanumeric() || c == '-') || !fits(server, |c| c.is_ascii_digit()) {
        return None;
    }
    let next = format!("rr{server}---{cluster}.googlevideo.com");
    (next != host).then(|| url.replacen(&format!("//{host}"), &format!("//{next}"), 1))
}

/// A host that can't be reached, or that took the request and sent nothing for `STALL`
/// (a broken cache, a blackholed address, a connection a phone's change of network left
/// dead): the second host is worth a try at once.
fn unresponsive(e: &anyhow::Error) -> bool {
    e.is::<Stalled>() || e.downcast_ref::<reqwest::Error>().is_some_and(reqwest::Error::is_connect)
}

/// Nothing came for this long (`STALL`, or `WAITED_STALL`).
#[derive(Debug)]
struct Stalled(Duration);

impl std::fmt::Display for Stalled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "no data for {} s", self.0.as_secs())
    }
}

impl std::error::Error for Stalled {}

/// A request stopped to make way for a block a reader is waiting on (`Inner::yields`).
#[derive(Debug)]
struct Yielded;

impl std::fmt::Display for Yielded {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("made way for a block a reader is waiting on")
    }
}

impl std::error::Error for Yielded {}

/// The buffer a background download makes way for (the playing song's), if any.
pub type Ahead = Arc<dyn Fn() -> Option<Arc<Shared>> + Send + Sync>;

/// Download into `shared` with parallel range requests; returns when complete,
/// failed, or every reader was dropped.
pub async fn download(http: reqwest::Client, media: Media, ua: String, shared: Arc<Shared>, refresh: Option<Refresh>) {
    download_behind(http, media, ua, shared, refresh, None).await;
}

struct SpanGuard {
    shared: Arc<Shared>,
    cur: usize,
    end: usize,
}

impl Drop for SpanGuard {
    fn drop(&mut self) {
        self.shared.release_span(self.cur..self.end);
    }
}

/// `download`, but before each span it waits while `ahead`'s buffer still has blocks
/// to come that a reader may need: the playing song gets the bandwidth first.
pub async fn download_behind(http: reqwest::Client, media: Media, ua: String, shared: Arc<Shared>, refresh: Option<Refresh>, ahead: Option<Ahead>) {
    let segments = shared.segments.as_ref().map(|s| s.len());
    let transport_stream = matches!(&media, Media::TransportStream(_));
    // YouTube sometimes ends a Safari playlist with an empty segment shorter
    // than one AAC frame (e.g. 2 ms).
    let short_tail = transport_stream && shared.segments.as_ref().and_then(|starts| starts.last())
        .is_some_and(|&start| (shared.duration_ms as f64 - start * 1000.0) < 10.0);
    let slot = Arc::new(UrlSlot { url: tokio::sync::Mutex::new((media, 0)), refresh, segments });
    let mut set = tokio::task::JoinSet::new();
    for _ in 0..WORKERS {
        let (http, ua, shared, slot, ahead) = (http.clone(), ua.clone(), shared.clone(), slot.clone(), ahead.clone());
        set.spawn(async move {
            'work: loop {
                if let Some(ahead) = &ahead {
                    while ahead().is_some_and(|s| !Arc::ptr_eq(&s, &shared) && s.filling()) {
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                }
                // Registered before claiming, so a change in between isn't missed.
                let changed = shared.changed.notified();
                tokio::pin!(changed);
                changed.as_mut().enable();
                let span = match shared.claim_span(segments.is_none()) {
                    SpanClaim::Span(span) => span,
                    SpanClaim::Wait => {
                        changed.await;
                        continue;
                    }
                    SpanClaim::Done => break,
                };
                let mut guard = SpanGuard { shared: shared.clone(), cur: span.start, end: span.end };
                let mut attempt = 0u32;
                loop {
                    if guard.cur >= guard.end {
                        break;
                    }
                    let idx = guard.cur;
                    let (base_url, kind, version) = {
                        let slot = slot.url.lock().await;
                        match &slot.0 {
                            Media::File(url) => (url.clone(), FetchKind::Param, slot.1),
                            Media::Feed(url) => (url.clone(), FetchKind::Header, slot.1),
                            Media::Segments(urls) => (urls[idx].clone(), FetchKind::SegmentLive, slot.1),
                            Media::TransportStream(urls) => (urls[idx].clone(), FetchKind::SegmentTs, slot.1),
                        }
                    };
                    let span_end_byte = if segments.is_none() { block_start(guard.end).min(shared.total) - 1 } else { 0 };
                    let what = if segments.is_some() {
                        format!("segment {idx}")
                    } else {
                        let a = block_start(idx) + shared.live_len(idx) as u64;
                        format!("range {a}-{span_end_byte}")
                    };
                    // A refreshed URL is tied to the address that resolved it, which is the
                    // current client's (a proxy may have switched exits since).
                    let client = if version > 0 { crate::proxy::media_http() } else { http.clone() };
                    let res = if idx >= FAIL_FROM.load(std::sync::atomic::Ordering::Relaxed) {
                        Err(anyhow::anyhow!("simulated network failure"))
                    } else if segments.is_none() && idx >= REFUSE_FROM.load(std::sync::atomic::Ordering::Relaxed) {
                        Err(anyhow::Error::new(SimulatedRefusal))
                    } else {
                        fetch_span(&client, &base_url, &ua, kind, &shared, &mut guard.cur, guard.end, span_end_byte, short_tail && Some(idx + 1) == segments).await
                    };
                    match res {
                        Ok(outcome) => {
                            if outcome.hedge_used_second_host {
                                let _ = slot.fall_back(host_of(&base_url).unwrap_or_default()).await;
                            }
                            break;
                        }
                        // A reader waits on another block: drop guard (releasing unfinished blocks
                        // while preserving live/partial bytes) and immediately claim what's wanted.
                        Err(e) if e.is::<Yielded>() => {
                            drop(guard);
                            continue 'work;
                        }
                        Err(e) if is_forbidden(&e) && slot.renew(version).await => {}
                        // A host that can't be reached (one blocked by name) or that sends
                        // nothing (a broken ISP cache) won't do better on a retry: its URL's
                        // second host, at once.
                        Err(e) if unresponsive(&e) && slot.fall_back(host_of(&base_url).unwrap_or_default()).await => {
                            log::warn!("{what}: {e:#}");
                        }
                        Err(e) if attempt < RETRIES && !is_forbidden(&e) => {
                            attempt += 1;
                            log::warn!("{what}: {e:#} (retry {attempt})");
                            tokio::time::sleep(Duration::from_millis(400 * (attempt * attempt) as u64)).await;
                        }
                        Err(e) => {
                            // How many fresh URLs were tried tells a URL that keeps being
                            // refused (the player's URLs, the address) from a one-off.
                            let refreshed = slot.url.lock().await.1;
                            let refused = is_forbidden(&e);
                            let tail = if refused { format!(" after {refreshed} URL refresh(es)") } else { String::new() };
                            // Only a source whose every fresh URL was refused too goes on record:
                            // a refresh that failed or came back different says nothing of it.
                            shared.fail(format!("{what}: {e:#}{tail}"), refused, refused && refreshed >= MAX_REFRESHES);
                            return;
                        }
                    }
                }
            }
        });
    }
    let stopped = shared.stopped();
    tokio::pin!(stopped);
    loop {
        tokio::select! {
            _ = &mut stopped => {
                // Waiting for the workers to finish by themselves can keep a skipped
                // song alive indefinitely (a server trickling data, a URL refresh).
                // Drain them before reporting completion, releasing their buffers too.
                set.shutdown().await;
                break;
            }
            next = set.join_next() => {
                if next.is_none() {
                    break;
                }
            }
        }
    }
    shared.done.send_replace(true);
}

fn is_forbidden(e: &anyhow::Error) -> bool {
    e.is::<SimulatedRefusal>()
        || e.downcast_ref::<reqwest::Error>()
            .and_then(reqwest::Error::status)
            .is_some_and(|s| s == reqwest::StatusCode::FORBIDDEN)
}

/// `YTM_STREAM_REFUSE`'s answer: what googlevideo says to a range it won't serve.
#[derive(Debug)]
struct SimulatedRefusal;

impl std::fmt::Display for SimulatedRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("HTTP status client error (403 Forbidden) (simulated)")
    }
}

impl std::error::Error for SimulatedRefusal {}

/// Dev hook: YTM_STREAM_FAIL=<block> makes the first download fail from that block on,
/// as if the connection died mid-song; later downloads work.
static FAIL_FROM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

/// Dev hook: YTM_STREAM_REFUSE=<block> answers every file stream's ranges from that
/// block on with HTTP 403, fresh URLs too, as YouTube does past 1 MiB (in block 4) where
/// it wants a PO token for the visionOS player's URLs. HLS segments get through.
static REFUSE_FROM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

pub fn init_dev_hooks() {
    if let Some(b) = std::env::var("YTM_STREAM_FAIL").ok().and_then(|v| v.parse().ok()) {
        FAIL_FROM.store(b, std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(b) = std::env::var("YTM_STREAM_REFUSE").ok().and_then(|v| v.parse().ok()) {
        REFUSE_FROM.store(b, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FetchKind {
    /// googlevideo's `&range=a-b`, streamed progressively across `cur..end`.
    Param,
    /// HTTP `Range: bytes=a-b` header (206), streamed progressively across `cur..end`.
    Header,
    /// Packed-audio HLS segment, streamed progressively into `live[cur]`.
    SegmentLive,
    /// MPEG-TS HLS segment, buffered whole then unpacked via `hls::unpack_audio`.
    SegmentTs,
}

struct FetchOutcome {
    hedge_used_second_host: bool,
}

enum Primary {
    Sending(Pin<Box<dyn Future<Output = Result<reqwest::Response, reqwest::Error>> + Send>>),
    Reading { resp: reqwest::Response, skip: usize },
    Dead,
}

enum PrimaryEvent {
    Headers(Result<reqwest::Response, reqwest::Error>),
    Chunk(Result<Option<Bytes>, reqwest::Error>),
}

async fn next_primary(p: &mut Primary) -> PrimaryEvent {
    match p {
        Primary::Sending(fut) => PrimaryEvent::Headers(fut.await),
        Primary::Reading { resp, .. } => PrimaryEvent::Chunk(resp.chunk().await),
        Primary::Dead => std::future::pending().await,
    }
}

enum Hedge {
    Sending(Pin<Box<dyn Future<Output = Result<reqwest::Response, reqwest::Error>> + Send>>),
    Reading { resp: reqwest::Response, skip: usize },
}

enum HedgeEvent {
    Headers(Result<reqwest::Response, reqwest::Error>),
    Chunk(Result<Option<Bytes>, reqwest::Error>),
}

async fn next_hedge(h: &mut Option<Hedge>) -> HedgeEvent {
    match h {
        Some(Hedge::Sending(fut)) => HedgeEvent::Headers(fut.await),
        Some(Hedge::Reading { resp, .. }) => HedgeEvent::Chunk(resp.chunk().await),
        None => std::future::pending().await,
    }
}

fn build_request(http: &reqwest::Client, base_url: &str, ua: &str, kind: FetchKind, from: u64, to: u64) -> reqwest::RequestBuilder {
    match kind {
        FetchKind::Param => http.get(format!("{base_url}&range={from}-{to}")).header("User-Agent", ua),
        FetchKind::Header => http.get(base_url).header("User-Agent", ua).header("Range", format!("bytes={from}-{to}")),
        FetchKind::SegmentLive | FetchKind::SegmentTs => http.get(base_url).header("User-Agent", ua),
    }
}

#[allow(clippy::too_many_arguments)]
fn deliver_chunk(
    kind: FetchKind,
    shared: &Shared,
    cur: &mut usize,
    end: usize,
    ts_buf: &mut bytes::BytesMut,
    mut chunk: Bytes,
    skip: &mut usize,
    received: &mut u64,
    expect: Option<u64>,
) -> anyhow::Result<()> {
    if *skip > 0 {
        let drop_n = (*skip).min(chunk.len());
        let _ = chunk.split_to(drop_n);
        *skip -= drop_n;
        if chunk.is_empty() {
            return Ok(());
        }
    }
    *received += chunk.len() as u64;
    if let Some(exp) = expect {
        anyhow::ensure!(*received <= exp, "oversized response: {} > {exp}", *received);
    }
    match kind {
        FetchKind::Param | FetchKind::Header => shared.push_file_chunk(cur, end, chunk),
        FetchKind::SegmentLive => shared.push_live(*cur, chunk),
        FetchKind::SegmentTs => ts_buf.extend_from_slice(&chunk),
    }
    Ok(())
}

/// Stream a contiguous span `cur..end` (or single HLS segment) directly into `shared`,
/// waking readers on every chunk, yielding immediately on `shared.changed` when a seek
/// needs another block, and launching a hedged retry on a fresh connection / second host
/// when playback goes silent mid-stream (e.g. cellular handover blackhole).
#[allow(clippy::too_many_arguments)]
async fn fetch_span(
    http: &reqwest::Client,
    base_url: &str,
    ua: &str,
    kind: FetchKind,
    shared: &Shared,
    cur: &mut usize,
    end: usize,
    span_end_byte: u64,
    empty_tail: bool,
) -> anyhow::Result<FetchOutcome> {
    let is_ranged = matches!(kind, FetchKind::Param | FetchKind::Header);
    let initial_from = if is_ranged { block_start(*cur) + shared.live_len(*cur) as u64 } else { 0 };
    let initial_skip = if kind == FetchKind::SegmentLive { shared.live_len(*cur) } else { 0 };
    let mut expect: Option<u64> = is_ranged.then(|| span_end_byte - initial_from + 1);
    let mut received: u64 = 0;
    let mut ts_buf = bytes::BytesMut::new();

    let send_started = tokio::time::Instant::now();
    let warm_rtt_sample = *cur > 0;
    let mut primary = Primary::Sending(Box::pin(build_request(http, base_url, ua, kind, initial_from, span_end_byte).send()));
    let mut primary_err: Option<anyhow::Error> = None;
    let mut hedge: Option<Hedge> = None;
    let mut hedge_is_second_host = false;
    let mut hedge_expect: Option<u64> = None;
    let mut hedge_tried = false;
    let mut hedge_used_second_host = false;

    let mut got_headers = false;
    let mut body_start: Option<tokio::time::Instant> = None;
    // Delivering, and whether it had the line to itself all along: it measures the line.
    let mut streaming: Option<Streaming> = None;
    let mut alone = true;
    let mut heard = tokio::time::Instant::now();
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tick.reset();

    loop {
        // Register change notification BEFORE checking yields so seek wakeups are instant.
        let changed = shared.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        let look = shared.look_span(*cur, end, got_headers);
        if look.yields {
            anyhow::bail!(Yielded);
        }
        tokio::select! {
            ev = next_primary(&mut primary) => match ev {
                PrimaryEvent::Headers(sent) => {
                    let res = sent
                        .and_then(reqwest::Response::error_for_status)
                        .map_err(reqwest::Error::without_url)
                        .map_err(anyhow::Error::from)
                        .and_then(|resp| {
                            if kind == FetchKind::Header {
                                anyhow::ensure!(resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the server sent the whole file, not a range");
                            }
                            Ok(resp)
                        });
                    match res {
                        Ok(resp) => {
                            if warm_rtt_sample && !got_headers {
                                crate::proxy::record_rtt(send_started.elapsed());
                            }
                            got_headers = true;
                            body_start.get_or_insert_with(tokio::time::Instant::now);
                            streaming.get_or_insert_with(Streaming::start);
                            heard = tokio::time::Instant::now();
                            primary = Primary::Reading { resp, skip: initial_skip };
                        }
                        Err(e) => {
                            if hedge.is_some() {
                                primary_err = Some(e);
                                primary = Primary::Dead;
                            } else {
                                return Err(e);
                            }
                        }
                    }
                }
                PrimaryEvent::Chunk(chunk) => match chunk.map_err(reqwest::Error::without_url) {
                    Ok(Some(chunk)) => {
                        heard = tokio::time::Instant::now();
                        alone &= Streaming::alone();
                        if !chunk.is_empty() && hedge.is_some() {
                            // Primary is delivering again; cancel the speculative hedge.
                            hedge = None;
                        }
                        let skip = match &mut primary {
                            Primary::Reading { skip, .. } => skip,
                            _ => unreachable!(),
                        };
                        deliver_chunk(kind, shared, cur, end, &mut ts_buf, chunk, skip, &mut received, expect)?;
                    }
                    Ok(None) => {
                        drop(hedge.take());
                        break;
                    }
                    Err(e) => {
                        let e = anyhow::Error::from(e);
                        if hedge.is_some() {
                            primary_err = Some(e);
                            primary = Primary::Dead;
                        } else {
                            return Err(e);
                        }
                    }
                }
            },
            ev = next_hedge(&mut hedge) => match ev {
                HedgeEvent::Headers(sent) => {
                    let res = sent
                        .and_then(reqwest::Response::error_for_status)
                        .map_err(reqwest::Error::without_url)
                        .map_err(anyhow::Error::from)
                        .and_then(|resp| {
                            if kind == FetchKind::Header {
                                anyhow::ensure!(resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the server sent the whole file, not a range");
                            }
                            Ok(resp)
                        });
                    match res {
                        Ok(resp) => {
                            let skip = if kind == FetchKind::SegmentLive { shared.live_len(*cur) } else { 0 };
                            hedge = Some(Hedge::Reading { resp, skip });
                        }
                        Err(e) => {
                            hedge = None;
                            if matches!(primary, Primary::Dead) {
                                return Err(primary_err.unwrap_or(e));
                            }
                        }
                    }
                }
                HedgeEvent::Chunk(chunk) => match chunk.map_err(reqwest::Error::without_url) {
                    Ok(Some(chunk)) => {
                        let Some(Hedge::Reading { resp, mut skip }) = hedge.take() else { continue };
                        if kind == FetchKind::SegmentTs {
                            ts_buf.clear();
                        }
                        // Promote hedge to primary as soon as it delivers data past any skipped prefix.
                        let mut h_received = 0u64;
                        let drop_n = skip.min(chunk.len());
                        let useful = chunk.len() - drop_n;
                        if useful == 0 {
                            skip -= drop_n;
                            hedge = Some(Hedge::Reading { resp, skip });
                            continue;
                        }
                        log::info!("stream hedge won (second_host={hedge_is_second_host})");
                        hedge_used_second_host = hedge_is_second_host;
                        streaming.get_or_insert_with(Streaming::start);
                        expect = hedge_expect;
                        primary_err = None;
                        got_headers = true;
                        body_start = Some(tokio::time::Instant::now());
                        heard = tokio::time::Instant::now();
                        deliver_chunk(kind, shared, cur, end, &mut ts_buf, chunk, &mut skip, &mut h_received, expect)?;
                        received = h_received;
                        primary = Primary::Reading { resp, skip };
                    }
                    Ok(None) => {
                        hedge = None;
                        if matches!(primary, Primary::Dead) {
                            break;
                        }
                    }
                    Err(e) => {
                        hedge = None;
                        if matches!(primary, Primary::Dead) {
                            return Err(primary_err.unwrap_or_else(|| anyhow::Error::from(e)));
                        }
                    }
                }
            },
            _ = &mut changed => {
                // Re-loop checks `look.yields` right at the top.
            }
            _ = tick.tick() => {
                let look = shared.look_span(*cur, end, got_headers);
                if look.yields {
                    anyhow::bail!(Yielded);
                }
                if let Some(after) = look.hedge_after
                    && !hedge_tried
                    && hedge.is_none()
                    && heard.elapsed() >= after
                {
                    hedge_tried = true;
                    let alt = second_host(base_url);
                    hedge_is_second_host = alt.is_some();
                    let h_url = alt.as_deref().unwrap_or(base_url);
                    let h_from = if is_ranged { block_start(*cur) + shared.live_len(*cur) as u64 } else { 0 };
                    hedge_expect = is_ranged.then(|| span_end_byte - h_from + 1);
                    log::debug!("stream hedging after {:?} (second_host={hedge_is_second_host})", heard.elapsed());
                    hedge = Some(Hedge::Sending(Box::pin(build_request(http, h_url, ua, kind, h_from, span_end_byte).send())));
                }
                if heard.elapsed() >= look.stall {
                    anyhow::bail!(Stalled(look.stall));
                }
            }
        }
    }

    // A hedge overlapped the response it raced, and started cold.
    if let Some(start) = body_start
        && alone
        && !hedge_tried
    {
        crate::proxy::record_throughput(received, start.elapsed());
    }
    drop(streaming);
    if let Some(exp) = expect {
        anyhow::ensure!(received == exp, "short read: {received} of {exp} bytes");
    } else if kind == FetchKind::SegmentLive {
        shared.finish_live_block(*cur, Bytes::new());
        *cur += 1;
    } else if kind == FetchKind::SegmentTs {
        let data = ts_buf.freeze();
        let unpacked = if empty_tail && data.is_empty() { data } else { crate::hls::unpack_audio(&data)? };
        shared.put(*cur, unpacked);
        *cur += 1;
    }
    Ok(FetchOutcome { hedge_used_second_host })
}

/// Where a podcast feed's file ends up after its redirects (trackers, mostly), and its
/// size: asked with a one-byte range, which also shows the server serves ranges.
pub async fn probe_feed(http: &reqwest::Client, url: &str, ua: &str) -> anyhow::Result<(String, u64)> {
    let resp = tokio::time::timeout(STALL, http.get(url).header("User-Agent", ua).header("Range", "bytes=0-0").send())
        .await
        .map_err(|_| anyhow::anyhow!("the podcast's server didn't answer"))?
        .and_then(reqwest::Response::error_for_status)
        .map_err(reqwest::Error::without_url)?;
    anyhow::ensure!(resp.status() == reqwest::StatusCode::PARTIAL_CONTENT, "the podcast's server doesn't serve ranges ({})", resp.status());
    let total = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit_once('/'))
        .and_then(|(_, t)| t.parse().ok())
        .ok_or_else(|| anyhow::anyhow!("the podcast's server didn't give the file's size"))?;
    Ok((resp.url().to_string(), total))
}

pub struct StreamReader {
    shared: Arc<Shared>,
    pos: u64,
    id: u64,
    /// The block this reader last read.
    block: usize,
}

impl StreamReader {
    pub fn new(shared: Arc<Shared>) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        {
            let mut inner = shared.inner.lock().unwrap();
            inner.readers += 1;
            inner.limit = inner.blocks.len();
            inner.wants.push((id, 0));
        }
        shared.changed.notify_waiters();
        Self { shared, pos: 0, id, block: 0 }
    }
}

impl Drop for StreamReader {
    fn drop(&mut self) {
        let mut inner = self.shared.inner.lock().unwrap();
        inner.readers -= 1;
        inner.wants.retain(|&(id, _)| id != self.id);
        if inner.readers == 0 {
            // Stops the workers once their current request finishes.
            inner.cancelled = true;
        }
        self.shared.changed.notify_waiters();
    }
}

fn note_reader_block(shared: &Shared, id: u64, block: &mut usize, inner: &mut Inner, idx: usize) {
    inner.want = idx;
    if idx != *block {
        *block = idx;
        if let Some(w) = inner.wants.iter_mut().find(|(rid, _)| *rid == id) {
            w.1 = idx;
        }
        // The workers go by where the reader is.
        shared.changed.notify_waiters();
    }
}

impl StreamReader {
    /// Block `idx`, once it's completely here; an error if the download failed or stopped first.
    #[cfg(test)]
    pub fn block_at(&mut self, idx: usize) -> io::Result<Bytes> {
        let mut inner = self.shared.inner.lock().unwrap();
        note_reader_block(&self.shared, self.id, &mut self.block, &mut inner, idx);
        if let Some(b) = &inner.blocks[idx] {
            return Ok(b.clone());
        }
        // Waited on: fetched before any other, and a request for it that stalls is given
        // up on sooner (`Shared::look_span`).
        inner.blocked.push(idx);
        self.shared.changed.notify_waiters();
        let got = loop {
            if let Some(b) = &inner.blocks[idx] {
                break Ok(b.clone());
            }
            if let Some(e) = &inner.error {
                break Err(io::Error::other(e.clone()));
            }
            if inner.cancelled {
                break Err(io::Error::other("download cancelled"));
            }
            inner = self.shared.ready.wait(inner).unwrap();
        };
        if let Some(at) = inner.blocked.iter().position(|&b| b == idx) {
            inner.blocked.swap_remove(at);
        }
        got
    }

    /// Read at least 1 byte from block `idx` at `off`, returning immediately from live
    /// streaming chunks as soon as any bytes past `off` arrive (before the block finishes).
    fn read_from_block(&mut self, idx: usize, off: usize, out: &mut [u8]) -> io::Result<usize> {
        let mut inner = self.shared.inner.lock().unwrap();
        note_reader_block(&self.shared, self.id, &mut self.block, &mut inner, idx);
        if let Some(b) = &inner.blocks[idx] {
            let n = out.len().min(b.len().saturating_sub(off));
            out[..n].copy_from_slice(&b[off..off + n]);
            return Ok(n);
        }
        if inner.live[idx].len > off {
            return Ok(inner.live[idx].copy_at(off, out));
        }
        inner.blocked.push(idx);
        self.shared.changed.notify_waiters();
        let got = loop {
            if let Some(b) = &inner.blocks[idx] {
                let n = out.len().min(b.len().saturating_sub(off));
                out[..n].copy_from_slice(&b[off..off + n]);
                break Ok(n);
            }
            if inner.live[idx].len > off {
                break Ok(inner.live[idx].copy_at(off, out));
            }
            if let Some(e) = &inner.error {
                break Err(io::Error::other(e.clone()));
            }
            if inner.cancelled {
                break Err(io::Error::other("download cancelled"));
            }
            inner = self.shared.ready.wait(inner).unwrap();
        };
        if let Some(at) = inner.blocked.iter().position(|&b| b == idx) {
            inner.blocked.swap_remove(at);
        }
        got
    }

    /// Peek up to `n` leading bytes from block 0 without advancing `self.pos`, returning as
    /// soon as `n` bytes (or all of block 0) have arrived.
    pub fn peek_prefix(&mut self, n: usize) -> io::Result<Bytes> {
        let need = (n as u64).min(self.shared.total).min(FIRST) as usize;
        if need == 0 {
            return Ok(Bytes::new());
        }
        let mut inner = self.shared.inner.lock().unwrap();
        note_reader_block(&self.shared, self.id, &mut self.block, &mut inner, 0);
        if let Some(b) = &inner.blocks[0] {
            return Ok(b.slice(..need.min(b.len())));
        }
        if inner.live[0].len >= need {
            let mut buf = vec![0u8; need];
            let got = inner.live[0].copy_at(0, &mut buf);
            buf.truncate(got);
            return Ok(Bytes::from(buf));
        }
        inner.blocked.push(0);
        self.shared.changed.notify_waiters();
        let got = loop {
            if let Some(b) = &inner.blocks[0] {
                break Ok(b.slice(..need.min(b.len())));
            }
            if inner.live[0].len >= need {
                let mut buf = vec![0u8; need];
                let got = inner.live[0].copy_at(0, &mut buf);
                buf.truncate(got);
                break Ok(Bytes::from(buf));
            }
            if let Some(e) = &inner.error {
                break Err(io::Error::other(e.clone()));
            }
            if inner.cancelled {
                break Err(io::Error::other("download cancelled"));
            }
            inner = self.shared.ready.wait(inner).unwrap();
        };
        if let Some(at) = inner.blocked.iter().position(|&b| b == 0) {
            inner.blocked.swap_remove(at);
        }
        got
    }

    /// Return a progressive snapshot `(bytes, complete)` of HLS segment `idx` as soon as at
    /// least `min_len` bytes are available or the segment completes.
    pub fn segment_snapshot(&mut self, idx: usize, min_len: usize) -> io::Result<(Bytes, bool)> {
        let mut inner = self.shared.inner.lock().unwrap();
        note_reader_block(&self.shared, self.id, &mut self.block, &mut inner, idx);
        if let Some(b) = &inner.blocks[idx] {
            return Ok((b.clone(), true));
        }
        if inner.live[idx].len >= min_len {
            return Ok((inner.live[idx].snapshot(), false));
        }
        inner.blocked.push(idx);
        self.shared.changed.notify_waiters();
        let got = loop {
            if let Some(b) = &inner.blocks[idx] {
                break Ok((b.clone(), true));
            }
            if inner.live[idx].len >= min_len {
                break Ok((inner.live[idx].snapshot(), false));
            }
            if let Some(e) = &inner.error {
                break Err(io::Error::other(e.clone()));
            }
            if inner.cancelled {
                break Err(io::Error::other("download cancelled"));
            }
            inner = self.shared.ready.wait(inner).unwrap();
        };
        if let Some(at) = inner.blocked.iter().position(|&b| b == idx) {
            inner.blocked.swap_remove(at);
        }
        got
    }
}

impl Read for StreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.pos >= self.shared.total {
            return Ok(0);
        }
        let idx = block_of(self.pos);
        let off = (self.pos - block_start(idx)) as usize;
        let n = self.read_from_block(idx, off, out)?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for StreamReader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let total = self.shared.total as i64;
        let new = match to {
            SeekFrom::Start(p) => p as i64,
            SeekFrom::End(off) => total + off,
            SeekFrom::Current(off) => self.pos as i64 + off,
        };
        if new < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.pos = new as u64;
        Ok(self.pos)
    }
}

/// Open a decoder over `shared`. Non-seekable AAC decoders start after the first
/// fragment; seekable ones index every fragment first (i.e. effectively wait for the
/// download). Opus ones are always seekable: WebM's index is at the start.
pub fn decoder(shared: Arc<Shared>, seekable: bool) -> anyhow::Result<TrackDecoder> {
    if let Some(starts) = shared.segments.clone() {
        let duration_ms = shared.duration_ms;
        return Ok(TrackDecoder::Hls(Box::new(crate::hls::HlsSource::new(StreamReader::new(shared), starts, duration_ms)?)));
    }
    let size = shared.total;
    if shared.opus {
        let duration_ms = shared.duration_ms;
        return Ok(TrackDecoder::Opus(Box::new(crate::opus::OpusSource::new(StreamReader::new(shared), size, duration_ms)?)));
    }
    let feed = shared.feed;
    // A feed's file is probed for what it is: MP3, or AAC in an MP4 whose index may
    // follow the audio (only a seekable reader gets to it). Without a VBR header, an
    // MP3's length is guessed from its first frames, and gapless trimming would cut
    // whatever runs past the guess.
    let mut reader = StreamReader::new(shared);
    // Symphonia's ISO-MP4 demuxer ignores the `elst` edit list, leaving ~36 ms of leading
    // AAC priming silence and ~5-20 ms of trailing padding on YouTube's fragmented MP4s
    // (itag 140/141, including uploads and downloads). Read `elst` progressively from the
    // first few KB (`ftyp` + `moov` is ~1 KB on YouTube) without waiting for all 32 KB.
    let elst = if feed {
        None
    } else {
        reader.peek_prefix(4096).ok().and_then(|head| {
            parse_mp4_elst(&head).or_else(|| {
                // Local/uploaded files may put a larger box before `moov`/`elst`; if the
                // whole first block is already in memory, scan all of it.
                let full = reader.shared.inner.lock().unwrap().blocks.first().and_then(Clone::clone);
                full.and_then(|b| parse_mp4_elst(&b))
            })
        })
    };
    let builder = rodio::Decoder::builder().with_data(reader).with_byte_len(size).with_seekable(seekable || feed);
    let builder = if feed { builder.with_coarse_seek(true).with_gapless(false) } else { builder.with_mime_type("audio/mp4").with_hint("m4a") };
    let dec = builder.build()?;
    Ok(TrackDecoder::Aac(Mp4Trim::new(dec, elst)))
}

/// Gapless trim points from an MP4 `moov` atom's `elst` edit list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mp4Elst {
    movie_timescale: u32,
    media_timescale: u32,
    segment_duration: u64,
    media_time: u64,
}

/// Trims leading AAC priming samples and trailing padding from an MP4 decoder using its
/// `elst` edit list, keeping `try_seek` and `current_span_len` aligned to the trimmed timeline.
pub struct Mp4Trim<S> {
    inner: S,
    channels: usize,
    rate: u32,
    lead_samples: usize,
    total_samples: Option<usize>,
    skip: usize,
    remaining: Option<usize>,
}

impl<S: rodio::Source> Mp4Trim<S> {
    fn new(inner: S, elst: Option<Mp4Elst>) -> Self {
        let (channels, rate) = (inner.channels().get() as usize, inner.sample_rate().get());
        let scale = |v: u64, ts: u32| ((v as u128 * rate as u128 + ts as u128 / 2) / ts as u128) as usize;
        let (lead_samples, total_samples) = match elst {
            Some(e) if e.media_timescale > 0 && e.movie_timescale > 0 => {
                let lead = scale(e.media_time, e.media_timescale);
                // Ignore non-gapless edit lists that skip deep into a track.
                if lead <= rate as usize {
                    let total = (e.segment_duration > 0).then(|| scale(e.segment_duration, e.movie_timescale) * channels);
                    (lead * channels, total)
                } else {
                    (0, None)
                }
            }
            _ => (0, None),
        };
        Self { inner, channels, rate, lead_samples, total_samples, skip: lead_samples, remaining: total_samples }
    }

    fn samples_to_dur(&self, samples: usize) -> Duration {
        Duration::from_secs_f64(samples as f64 / (self.channels.max(1) as f64 * self.rate.max(1) as f64))
    }
}

impl<S: rodio::Source> Iterator for Mp4Trim<S> {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<rodio::Sample> {
        while self.skip > 0 {
            self.inner.next()?;
            self.skip -= 1;
        }
        if let Some(rem) = &mut self.remaining {
            if *rem == 0 {
                return None;
            }
            *rem -= 1;
        }
        self.inner.next()
    }
}

impl<S: rodio::Source> rodio::Source for Mp4Trim<S> {
    fn current_span_len(&self) -> Option<usize> {
        match (self.inner.current_span_len(), self.remaining) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total_samples.map(|s| self.samples_to_dur(s)).or_else(|| self.inner.total_duration())
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        if pos.is_zero() {
            self.inner.try_seek(Duration::ZERO)?;
            self.skip = self.lead_samples;
            self.remaining = self.total_samples;
            return Ok(());
        }
        self.inner.try_seek(pos + self.samples_to_dur(self.lead_samples))?;
        self.skip = 0;
        let at_samples = (pos.as_secs_f64() * self.rate as f64).round() as usize * self.channels;
        self.remaining = self.total_samples.map(|t| t.saturating_sub(at_samples));
        Ok(())
    }
}

/// Reads the timescale from an `mvhd` or `mdhd` fullbox body (version 0 or 1).
fn mp4_timescale(body: &[u8]) -> Option<u32> {
    match *body.first()? {
        0 => crate::video::be32(body, 12),
        1 => crate::video::be32(body, 20),
        _ => None,
    }
}

/// Parses a single-entry normal-rate `elst` fullbox body: `(segment_duration, media_time)`.
fn mp4_elst_entry(body: &[u8]) -> Option<(u64, u64)> {
    if crate::video::be32(body, 4)? != 1 {
        return None;
    }
    let (dur, mt, rate_off) = match *body.first()? {
        0 => (crate::video::be32(body, 8)? as u64, crate::video::be32(body, 12)? as i32 as i64, 16),
        1 => (crate::video::be64(body, 8)?, crate::video::be64(body, 16)? as i64, 24),
        _ => return None,
    };
    (crate::video::be32(body, rate_off)? == 0x0001_0000 && mt >= 0).then_some((dur, mt as u64))
}

/// The boxes of `b`, the last one as much of it as there is: a box cut off by the end of
/// block 0 still has its first children.
fn mp4_children_clipped(mut b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let size = crate::video::be32(b, 0)? as usize;
        let kind = b.get(4..8)?;
        if size < 8 {
            return None;
        }
        let body = &b[8..size.min(b.len())];
        b = b.get(size..).unwrap_or_default();
        Some((kind, body))
    })
}

/// Extracts `elst` from block 0's MP4 header, tolerating `moov` cut off after `trak`
/// (e.g. when embedded cover art in `udta` runs past the first block), or in `trak`,
/// after its `edts` and `mdhd` (a plain file's sample table runs past it for a long song).
fn parse_mp4_elst(mut head: &[u8]) -> Option<Mp4Elst> {
    let moov = loop {
        let raw = crate::video::be32(head, 0)? as u64;
        let kind = head.get(4..8)?;
        let (hdr, size) = match raw {
            0 => (8, head.len() as u64),
            1 => (16, crate::video::be64(head, 8)?),
            n => (8, n),
        };
        if size < hdr as u64 {
            return None;
        }
        if kind == b"moov" {
            let end = usize::try_from(size).unwrap_or(head.len()).min(head.len());
            break &head[hdr..end];
        }
        head = head.get(usize::try_from(size).ok()?..)?;
    };
    let movie_timescale = mp4_timescale(crate::video::find(moov, &["mvhd"])?)?;
    fn child<'a>(b: &'a [u8], kind: &[u8]) -> Option<&'a [u8]> {
        mp4_children_clipped(b).find(|(k, _)| *k == kind).map(|(_, body)| body)
    }
    mp4_children_clipped(moov).filter(|(k, _)| *k == b"trak").find_map(|(_, trak)| {
        let (segment_duration, media_time) = mp4_elst_entry(crate::video::find(trak, &["edts", "elst"])?)?;
        let media_timescale = mp4_timescale(child(child(trak, b"mdia")?, b"mdhd")?)?;
        Some(Mp4Elst { movie_timescale, media_timescale, segment_duration, media_time })
    })
}

/// A song's decoder: rodio's own (AAC, or a podcast feed's MP3) or Opus.
pub enum TrackDecoder {
    Aac(Mp4Trim<rodio::Decoder<StreamReader>>),
    /// Boxed: its decoder state is about 11 KB.
    Opus(Box<crate::opus::OpusSource>),
    /// AAC from HLS segments.
    Hls(Box<crate::hls::HlsSource>),
}

impl Iterator for TrackDecoder {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<rodio::Sample> {
        match self {
            Self::Aac(d) => d.next(),
            Self::Opus(d) => d.next(),
            Self::Hls(d) => d.next(),
        }
    }
}

impl rodio::Source for TrackDecoder {
    fn current_span_len(&self) -> Option<usize> {
        match self {
            Self::Aac(d) => d.current_span_len(),
            Self::Opus(d) => d.current_span_len(),
            Self::Hls(d) => d.current_span_len(),
        }
    }
    fn channels(&self) -> rodio::ChannelCount {
        match self {
            Self::Aac(d) => d.channels(),
            Self::Opus(d) => d.channels(),
            Self::Hls(d) => d.channels(),
        }
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        match self {
            Self::Aac(d) => d.sample_rate(),
            Self::Opus(d) => d.sample_rate(),
            Self::Hls(d) => d.sample_rate(),
        }
    }
    fn total_duration(&self) -> Option<Duration> {
        match self {
            Self::Aac(d) => d.total_duration(),
            Self::Opus(d) => d.total_duration(),
            Self::Hls(d) => d.total_duration(),
        }
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        match self {
            Self::Aac(d) => d.try_seek(pos),
            Self::Opus(d) => d.try_seek(pos),
            Self::Hls(d) => d.try_seek(pos),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use rodio::Source;

    /// One response, with the socket kept open so an incomplete body really stalls.
    async fn serve(response: &'static [u8]) -> (String, tokio::sync::oneshot::Receiver<()>, tokio::task::JoinHandle<()>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let (started, waiting) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut chunk = [0; 1024];
                let n = socket.read(&mut chunk).await.unwrap();
                assert!(n > 0, "connection closed before the request headers arrived");
                request.extend_from_slice(&chunk[..n]);
            }
            socket.write_all(response).await.unwrap();
            let _ = started.send(());
            std::future::pending::<()>().await;
        });
        (url, waiting, server)
    }

    #[test]
    fn a_googlevideo_url_has_a_second_host() {
        // As YouTube hands them out: on the first host `mn` names, `mvi` its server.
        let url = "https://rr1---sn-u15hn5-5n.googlevideo.com/videoplayback?expire=1&mvi=1&mn=sn-u15hn5-5n%2Csn-oj5hn5-5g&fvip=3&sig=AB";
        let next = "https://rr3---sn-oj5hn5-5g.googlevideo.com/videoplayback?expire=1&mvi=1&mn=sn-u15hn5-5n%2Csn-oj5hn5-5g&fvip=3&sig=AB";
        assert_eq!(super::second_host(url).as_deref(), Some(next));
        // Once there, there's no other.
        assert_eq!(super::second_host(next), None);
        assert_eq!(super::second_host("http://rr4---sn-a.googlevideo.com:8080/videoplayback?mn=sn-a,sn-b&fvip=2").as_deref(), Some("http://rr2---sn-b.googlevideo.com:8080/videoplayback?mn=sn-a,sn-b&fvip=2"));
        for none in [
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,sn-b",
            "https://example.com/videoplayback?mn=sn-a,sn-b&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,sn-b.evil.com/x&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,evil&fvip=3",
            "https://rr1---sn-a.googlevideo.com/videoplayback?mn=sn-a,sn-b&fvip=3@evil",
        ] {
            assert_eq!(super::second_host(none), None, "{none}");
        }
    }

    #[test]
    fn an_hls_segment_has_a_second_host_in_its_path() {
        // As YouTube lists them: the parameters in the path, and hls_chunk_host signed
        // with the rest, so only the URL's own host may change.
        let url = "https://rr1---sn-u15hn5-5h.googlevideo.com/videoplayback/id/x/itag/234/hls_chunk_host/rr1---sn-u15hn5-5h.googlevideo.com/mn/sn-u15hn5-5h%2Csn-aj4g55-52/fvip/2/sig/AB/file/seg.ts";
        let next = "https://rr2---sn-aj4g55-52.googlevideo.com/videoplayback/id/x/itag/234/hls_chunk_host/rr1---sn-u15hn5-5h.googlevideo.com/mn/sn-u15hn5-5h%2Csn-aj4g55-52/fvip/2/sig/AB/file/seg.ts";
        assert_eq!(super::second_host(url).as_deref(), Some(next));
        assert_eq!(super::second_host(next), None);
    }

    /// An HLS stream's segments all move to the second host together.
    #[tokio::test]
    async fn an_hls_streams_segments_fall_back_together() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let _ = socket.read(&mut [0; 4096]).await;
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "[::1]:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .build()
            .unwrap();
        let segment = |i: usize| format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback/mn/sn-first%2Csn-second/fvip/2/seg/{i}");
        let shared = super::Shared::segmented(vec![0.0, 1.0], 2000, None, false);
        let download = super::download(http, super::Media::Segments(vec![segment(0), segment(1)]), String::new(), shared.clone(), None);
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the download hung");
        server.abort();
        assert_eq!(shared.error(), None);
        assert!(shared.is_complete());
    }

    /// A host that takes the request and sends nothing (a broken cache): after `STALL`,
    /// the download goes on from the second host, rather than waiting it out again there.
    /// Not on macOS: its loopback has no 127.0.0.2, and on ::1 instead paused time runs
    /// out the stall before the socket answers. The fallback is the same code everywhere.
    #[tokio::test(start_paused = true)]
    #[cfg_attr(target_os = "macos", ignore)]
    async fn a_host_that_sends_nothing_falls_back_to_the_second_one() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = silent.local_addr().unwrap().port();
        let answers = tokio::net::TcpListener::bind(("127.0.0.2", port)).await.unwrap();
        // How many times the first host was asked.
        let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let held = tokio::spawn({
            let asked = asked.clone();
            async move {
                let mut kept = Vec::new();
                while let Ok((socket, _)) = silent.accept().await {
                    asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    kept.push(socket);
                }
            }
        });
        let served = tokio::spawn(async move {
            loop {
                let (mut socket, _) = answers.accept().await.unwrap();
                let _ = socket.read(&mut [0; 4096]).await;
                let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.2:0".parse().unwrap())
            .build()
            .unwrap();
        let url = format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2");
        let shared = super::Shared::new(1, 0, None, false, true);
        super::download(http, super::Media::File(url), String::new(), shared.clone(), None).await;
        held.abort();
        served.abort();
        assert_eq!(shared.error(), None);
        assert_eq!(shared.bytes().as_deref(), Some(&b"x"[..]));
        // Asked once, and left: retried there, it would be asked once per try. (Not timed:
        // paused time can count a wait for the second host as a stall too.)
        assert_eq!(asked.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    /// A host that refuses the connection: the download goes on from the URL's second
    /// host (#342). Retried on the first, it never would.
    #[tokio::test]
    async fn an_unreachable_host_falls_back_to_the_second_one() {
        let (served, _, server) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
        let port = served.split(':').nth(2).and_then(|p| p.split('/').next()).unwrap().to_owned();
        let shared = super::Shared::new(1, 0, None, false, true);
        // The first host's address listens on nothing; the second's is the server.
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "[::1]:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .build()
            .unwrap();
        let url = format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2");
        let download = super::download(http, super::Media::File(url), String::new(), shared.clone(), None);
        // Windows takes about 2 s to give up on a refused connection.
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the download hung");
        server.abort();
        assert_eq!(shared.error(), None);
        assert_eq!(shared.bytes().as_deref(), Some(&b"x"[..]));
    }

    /// The first blocks double from `FIRST` up to `BLOCK`, and each byte is in one block.
    #[test]
    fn blocks_double_up_to_full_size() {
        let sizes: Vec<u64> = (0..6).map(|i| super::block_start(i + 1) - super::block_start(i)).collect();
        assert_eq!(sizes, [32, 64, 128, 256, 256, 256].map(|k| k * 1024));
        for i in 0..10 {
            assert_eq!(super::block_of(super::block_start(i)), i);
            assert_eq!(super::block_of(super::block_start(i + 1) - 1), i);
        }
        assert_eq!(super::block_count(1), 1);
        assert_eq!(super::block_count(super::RAMP_END + 1), super::RAMP + 1);
    }

    fn claimed(shared: &super::Shared, line: super::Line) -> Option<std::ops::Range<usize>> {
        match shared.claim_span_on(shared.segments.is_none(), line) {
            super::SpanClaim::Span(span) => Some(span),
            _ => None,
        }
    }

    /// A span's request finished: its blocks are in, and it no longer counts as fetching.
    fn landed(shared: &super::Shared, span: std::ops::Range<usize>) {
        for i in span.clone() {
            shared.put(i, bytes::Bytes::new());
        }
        shared.release_span(span.end..span.end);
    }

    /// A song to play fetches one span at a time until enough is in memory ahead of
    /// where it's read for more to land together before it's needed: on a slow line,
    /// spans fetched together would each take the time of all of them.
    #[test]
    fn a_song_to_play_starts_one_span_at_a_time() {
        use super::Line::*;
        // 5 MB in 300 s: about 17 KB a second.
        let shared = super::Shared::new(5_000_000, 300_000, None, false, false);
        assert_eq!(claimed(&shared, Fast), Some(0..6), "the first megabyte in one request");
        assert_eq!(claimed(&shared, Fast), None, "another span with the first");
        landed(&shared, 0..6);
        // 992 KB in memory, about 60 s: a slow line takes two at once, a fast one more.
        assert_eq!(claimed(&shared, Slow), Some(6..10));
        assert_eq!(claimed(&shared, Slow), Some(10..14));
        assert_eq!(claimed(&shared, Slow), None);

        // 224 KB in memory, about 13 s: one at a time, whatever the line.
        let shared = super::Shared::new(5_000_000, 300_000, None, false, false);
        let first = claimed(&shared, Fast).unwrap();
        for i in 0..3 {
            shared.put(i, bytes::Bytes::new());
        }
        shared.release_span(3..first.end);
        assert_eq!(claimed(&shared, Fast), Some(3..7));
        assert_eq!(claimed(&shared, Fast), None);
    }

    /// A stream readied to reopen a song partway fetches its first segment, which the
    /// decoder opens with, then goes on from the segment the song reopens in.
    #[test]
    fn a_stream_to_reopen_partway_goes_on_from_there_after_the_first_segment() {
        let starts = (0..30).map(|i| i as f64 * 10.0).collect();
        let shared = super::Shared::segmented(starts, 300_000, None, false);
        shared.fetch_from(95.0);
        assert_eq!(claimed(&shared, super::Line::Fast), Some(0..1));
        landed(&shared, 0..1);
        assert_eq!(claimed(&shared, super::Line::Fast), Some(9..10));
        // Already past its first segment, it goes there at once.
        shared.fetch_from(200.0);
        landed(&shared, 9..10);
        assert_eq!(claimed(&shared, super::Line::Fast), Some(20..21));
    }

    /// A song downloaded to be saved takes every worker from the start, and fewer on a
    /// line too slow to share.
    #[test]
    fn a_download_to_save_takes_every_worker_at_once() {
        let shared = super::Shared::new(5_000_000, 300_000, None, false, false);
        shared.whole_at_once();
        let spans: Vec<_> = (0..5).map(|_| claimed(&shared, super::Line::Fast)).collect();
        assert_eq!(spans, [Some(0..6), Some(6..10), Some(10..14), Some(14..18), None]);
        let shared = super::Shared::new(5_000_000, 300_000, None, false, false);
        shared.whole_at_once();
        let spans: Vec<_> = (0..3).map(|_| claimed(&shared, super::Line::VerySlow)).collect();
        assert_eq!(spans, [Some(0..6), Some(6..10), None]);
    }

    /// A reader that jumps ahead (a seek) gets the block it waits on fetched however many
    /// others are, the requests for those making way until it's on its way, and a stall
    /// of the request for it is given up on sooner.
    #[test]
    fn a_block_a_reader_waits_on_goes_first() {
        let shared = super::Shared::new(5_000_000, 300_000, None, false, false);
        shared.whole_at_once();
        let spans: Vec<_> = (0..5).map(|_| claimed(&shared, super::Line::Fast)).collect();
        assert_eq!(spans, [Some(0..6), Some(6..10), Some(10..14), Some(14..18), None]);
        let look = shared.look_span(6, 10, true);
        assert_eq!((look.stall, look.yields), (super::STALL, false));
        let mut reader = super::StreamReader::new(shared.clone());
        let waiting = std::thread::spawn(move || reader.block_at(20).map(|b| b.len()));
        while !shared.inner.lock().unwrap().awaited(20) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(shared.look_span(6, 10, true).yields, "the others don't make way");
        assert_eq!(claimed(&shared, super::Line::Fast).map(|s| s.start), Some(20));
        assert!(!shared.look_span(6, 10, true).yields, "the others still make way");
        let look = shared.look_span(20, 21, false);
        assert_eq!((look.stall, look.yields), (super::WAITED_STALL, false));
        assert!(look.hedge_after.is_some(), "silence on the awaited block is raced");
        shared.put(20, bytes::Bytes::from_static(b"twenty"));
        assert_eq!(waiting.join().unwrap().unwrap(), 6);
        assert_eq!(shared.look_span(20, 21, true).stall, super::STALL);
    }

    /// Requests that make way for a block a reader waits on keep what they got, and the
    /// reader gets its block while they hang.
    #[tokio::test(flavor = "multi_thread")]
    async fn requests_make_way_for_a_block_a_reader_waits_on() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let wanted = super::block_start(8);
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut chunk = [0; 1024];
                        match socket.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => request.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let line = String::from_utf8_lossy(&request).lines().next().unwrap_or_default().to_owned();
                    let range = line.split("range=").nth(1).and_then(|r| r.split([' ', '&']).next()).unwrap_or_default().to_owned();
                    let (a, b) = range.split_once('-').map(|(a, b)| (a.parse::<u64>().unwrap(), b.parse::<u64>().unwrap())).unwrap();
                    let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", b - a + 1).as_bytes()).await;
                    if a == wanted {
                        let _ = socket.write_all(&vec![8; (b - a + 1) as usize]).await;
                    } else {
                        // A little, then nothing more.
                        let _ = socket.write_all(&[1; 100]).await;
                        std::future::pending::<()>().await;
                    }
                });
            }
        });
        let shared = super::Shared::new(5_000_000, 300_000, None, false, false);
        shared.whole_at_once();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let download = tokio::spawn(super::download(client, super::Media::File(url), String::new(), shared.clone(), None));
        // Every worker on a span that hangs.
        while shared.inner.lock().unwrap().active_spans < super::WORKERS {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let mut reader = super::StreamReader::new(shared.clone());
        let got = tokio::task::spawn_blocking(move || reader.block_at(8).map(|b| b.len()));
        let got = tokio::time::timeout(Duration::from_secs(5), got).await.expect("the reader waited for the others").unwrap().unwrap();
        assert_eq!(got as u64, super::BLOCK);
        let kept = shared.inner.lock().unwrap().live.iter().filter(|l| l.len == 100).count();
        assert!(kept >= 1, "what was got before making way is lost");
        shared.cancel();
        let _ = tokio::time::timeout(Duration::from_secs(5), download).await;
        server.abort();
    }

    /// A request cut off partway: the next one asks for the rest of the block, not all of
    /// it again.
    #[tokio::test]
    async fn a_block_cut_off_partway_goes_on_from_where_it_stopped() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let data: Vec<u8> = (0..super::FIRST).map(|i| (i % 251) as u8).collect();
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let server = tokio::spawn({
            let (data, asked) = (data.clone(), asked.clone());
            async move {
                for n in 0.. {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut chunk = [0; 1024];
                        let got = socket.read(&mut chunk).await.unwrap();
                        assert!(got > 0, "connection closed before the request headers arrived");
                        request.extend_from_slice(&chunk[..got]);
                    }
                    let line = String::from_utf8_lossy(&request).lines().next().unwrap().to_owned();
                    let range = line.split("range=").nth(1).unwrap().split([' ', '&']).next().unwrap().to_owned();
                    asked.lock().unwrap().push(range.clone());
                    let (a, b) = range.split_once('-').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
                    let body = &data[a..=b];
                    socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).await.unwrap();
                    // The first answer stops halfway: the connection drops.
                    let sent = if n == 0 { body.len() / 2 } else { body.len() };
                    socket.write_all(&body[..sent]).await.unwrap();
                }
            }
        });
        let shared = super::Shared::new(super::FIRST, 0, None, false, false);
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let download = super::download(client, super::Media::File(url), String::new(), shared.clone(), None);
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the download hung");
        server.abort();
        assert_eq!(shared.error(), None);
        assert_eq!(shared.bytes().as_deref(), Some(&data[..]));
        let (half, last) = (super::FIRST / 2, super::FIRST - 1);
        assert_eq!(*asked.lock().unwrap(), [format!("0-{last}"), format!("{half}-{last}")]);
    }

    /// Skipping a song must release its buffer even if the server stops mid-block.
    #[tokio::test]
    async fn dropping_last_reader_stops_a_stalled_download() {
        let (url, waiting, server) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 262144\r\n\r\nx").await;
        let shared = super::Shared::new(super::FIRST + super::BLOCK, 0, None, false, false);
        shared.put(0, bytes::Bytes::from(vec![0; super::FIRST as usize]));
        let reader = super::StreamReader::new(shared.clone());
        let weak = std::sync::Arc::downgrade(&shared);
        let mut download = tokio::spawn(super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(url), String::new(), shared.clone(), None,
        ));
        tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap();
        drop(reader);
        drop(shared);
        let stopped = tokio::time::timeout(Duration::from_secs(1), &mut download).await;
        server.abort();
        if stopped.is_err() {
            download.abort();
        }
        stopped.expect("a skipped song kept its stalled download alive").unwrap();
        assert!(weak.upgrade().is_none(), "the old song's buffer is still held");
    }

    #[tokio::test]
    async fn cancelling_a_prefetch_interrupts_url_refresh() {
        use std::sync::Arc;

        let (url, _, server) = serve(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").await;
        let entered = Arc::new(tokio::sync::Notify::new());
        let refresh: super::Refresh = Arc::new({
            let entered = entered.clone();
            move || {
                entered.notify_one();
                Box::pin(std::future::pending())
            }
        });
        let shared = super::Shared::new(1, 0, None, false, true);
        let weak = Arc::downgrade(&shared);
        let mut download = tokio::spawn(super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(url), String::new(), shared.clone(), Some(refresh),
        ));
        tokio::time::timeout(Duration::from_secs(5), entered.notified()).await.unwrap();
        shared.cancel();
        drop(shared);
        let stopped = tokio::time::timeout(Duration::from_secs(1), &mut download).await;
        server.abort();
        if stopped.is_err() {
            download.abort();
        }
        stopped.expect("a cancelled prefetch kept refreshing its URL").unwrap();
        assert!(weak.upgrade().is_none(), "the prefetch buffer is still held");
    }

    #[tokio::test]
    async fn cancelled_background_download_stops_waiting_for_playback() {
        use std::sync::Arc;

        let playing = super::Shared::new(1, 0, None, false, false);
        let shared = super::Shared::new(1, 0, None, false, true);
        let entered = Arc::new(tokio::sync::Notify::new());
        let ahead: super::Ahead = Arc::new({
            let entered = entered.clone();
            move || {
                entered.notify_one();
                Some(playing.clone())
            }
        });
        let weak = Arc::downgrade(&shared);
        let mut download = tokio::spawn(super::download_behind(
            reqwest::Client::new(), super::Media::File(String::new()), String::new(),
            shared.clone(), None, Some(ahead),
        ));
        tokio::time::timeout(Duration::from_secs(5), entered.notified()).await.unwrap();
        shared.cancel();
        drop(shared);
        let stopped = tokio::time::timeout(Duration::from_secs(1), &mut download).await;
        if stopped.is_err() {
            download.abort();
        }
        stopped.expect("a cancelled download kept waiting for the playing song").unwrap();
        assert!(weak.upgrade().is_none(), "the cancelled buffer is still held");
    }

    #[tokio::test]
    async fn failure_stops_workers_waiting_on_the_prefetch_limit() {
        let shared = super::Shared::new(super::RAMP_END + 2 * super::BLOCK, 0, None, false, true);
        for i in 0..super::HEAD_BLOCKS {
            shared.put(i, bytes::Bytes::from_static(b"head"));
        }
        let mut download = tokio::spawn(super::download(
            reqwest::Client::new(), super::Media::File(String::new()), String::new(), shared.clone(), None,
        ));
        // Poll the coordinator until it is waiting, then fail the buffer as a worker would.
        assert!(tokio::time::timeout(Duration::from_millis(50), &mut download).await.is_err());
        shared.fail("test download failed".into(), true, true);
        tokio::time::timeout(Duration::from_secs(1), download).await.expect("workers slept through failure").unwrap();
        shared.finished().await;
        assert!(shared.refused());
        assert_eq!(shared.error().as_deref(), Some("test download failed"));
    }

    #[tokio::test]
    async fn a_download_refused_past_its_url_refreshes_tells_once() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        // Every request refused, fresh URLs too.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/audio?test=1", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut chunk = [0; 1024];
                        match socket.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => request.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let _ = socket.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                });
            }
        });
        let refreshes = Arc::new(AtomicUsize::new(0));
        let refresh: super::Refresh = Arc::new({
            let (refreshes, url) = (refreshes.clone(), url.clone());
            move || {
                refreshes.fetch_add(1, Ordering::Relaxed);
                let url = url.clone();
                Box::pin(async move { Ok(super::Media::File(url)) })
            }
        });
        let told = Arc::new(AtomicUsize::new(0));
        let shared = super::Shared::new(1, 0, None, false, false);
        shared.on_refused({
            let told = told.clone();
            move || {
                told.fetch_add(1, Ordering::Relaxed);
            }
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let download = super::download(client.clone(), super::Media::File(url.clone()), String::new(), shared.clone(), Some(refresh));
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the refused download didn't stop");
        assert!(shared.refused() && shared.refusal_told());
        assert_eq!(refreshes.load(Ordering::Relaxed), super::MAX_REFRESHES as usize);
        assert_eq!(told.load(Ordering::Relaxed), 1);

        // A refresh that fails says nothing of the source: refused, but not on record.
        let failing: super::Refresh = Arc::new(|| Box::pin(async { Err(anyhow::anyhow!("resolver timed out")) }));
        let shared = super::Shared::new(1, 0, None, false, false);
        shared.on_refused({
            let told = told.clone();
            move || {
                told.fetch_add(1, Ordering::Relaxed);
            }
        });
        let download = super::download(client, super::Media::File(url), String::new(), shared.clone(), Some(failing));
        tokio::time::timeout(Duration::from_secs(10), download).await.expect("the refused download didn't stop");
        server.abort();
        assert!(shared.refused() && !shared.refusal_told());
        assert_eq!(told.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn stopping_before_download_starts_is_not_missed() {
        let playing = super::Shared::new(1, 0, None, false, false);
        let ahead: super::Ahead = std::sync::Arc::new(move || Some(playing.clone()));
        for fail in [false, true] {
            let shared = super::Shared::new(1, 0, None, false, true);
            if fail {
                shared.fail("test download failed".into(), false, false);
            } else {
                shared.cancel();
            }
            tokio::time::timeout(Duration::from_secs(1), super::download_behind(
                reqwest::Client::new(), super::Media::File(String::new()), String::new(), shared.clone(), None, Some(ahead.clone()),
            )).await.expect("a stop before registration was missed");
            shared.finished().await;
            assert_eq!(shared.error().is_some(), fail);
        }
    }

    #[tokio::test]
    async fn completed_download_can_be_read_again() {
        let (url, _, server) = serve(b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nx").await;
        let shared = super::Shared::new(1, 0, None, false, false);
        tokio::time::timeout(Duration::from_secs(5), super::download(
            reqwest::Client::builder().no_proxy().build().unwrap(),
            super::Media::File(url), String::new(), shared.clone(), None,
        )).await.expect("a successful download didn't finish");
        server.abort();
        assert!(shared.is_complete());
        assert!(shared.error().is_none());
        for _ in 0..2 {
            assert_eq!(super::StreamReader::new(shared.clone()).block_at(0).unwrap(), b"x"[..]);
        }
    }

    #[tokio::test]
    async fn windowed_download_keeps_workers_until_last_reader_leaves() {
        let shared = super::Shared::build(1, 1, true, 0, None, false, false, None, false);
        let reader = super::StreamReader::new(shared.clone());
        shared.put(0, bytes::Bytes::from_static(b"x"));
        // Fetching every block once signals finished, but seeks may need evicted blocks again.
        shared.finished().await;
        let mut download = tokio::spawn(super::download(
            reqwest::Client::new(), super::Media::File(String::new()), String::new(), shared.clone(), None,
        ));
        assert!(tokio::time::timeout(Duration::from_millis(50), &mut download).await.is_err());
        drop(reader);
        tokio::time::timeout(Duration::from_secs(1), download).await.expect("the windowed download stayed alive").unwrap();
        assert!(shared.error().is_none());
    }

    #[test]
    fn backup_offer_requires_both_a_bot_check_and_a_refused_stream() {
        let shared = || super::Shared::new(1, 0, None, false, false);
        let ordinary = shared();
        ordinary.fail("403".into(), true, true);
        assert!(!ordinary.failure().unwrap().offer_backup);

        let interrupted = shared();
        interrupted.mark_after_bot_check();
        assert!(interrupted.failure().is_none());
        interrupted.fail("connection lost".into(), false, false);
        assert!(!interrupted.failure().unwrap().offer_backup);

        let refused = shared();
        refused.mark_after_bot_check();
        refused.fail("403".into(), true, true);
        assert!(refused.failure().unwrap().offer_backup);
    }

    #[test]
    fn mp4_elst_parses_and_trims_leading_and_trailing_padding() {
        use std::num::NonZero;
        fn box_bytes(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
            let mut out = ((body.len() + 8) as u32).to_be_bytes().to_vec();
            out.extend_from_slice(kind);
            out.extend_from_slice(body);
            out
        }
        // Minimal ftyp + moov (mvhd + trak{edts/elst + mdia/mdhd}) matching YouTube AAC.
        let mut mvhd = vec![0u8; 20];
        mvhd[12..16].copy_from_slice(&44_100u32.to_be_bytes());
        let mut mdhd = vec![0u8; 20];
        mdhd[12..16].copy_from_slice(&44_100u32.to_be_bytes());
        let mut elst = vec![0u8; 20];
        elst[4..8].copy_from_slice(&1u32.to_be_bytes()); // entry_count = 1
        elst[8..12].copy_from_slice(&100u32.to_be_bytes()); // segment_duration = 100 frames
        elst[12..16].copy_from_slice(&16u32.to_be_bytes()); // media_time = 16 frames
        elst[16..18].copy_from_slice(&1i16.to_be_bytes()); // media_rate = 1.0
        let edts = box_bytes(b"edts", &box_bytes(b"elst", &elst));
        let mdia = box_bytes(b"mdia", &box_bytes(b"mdhd", &mdhd));
        let mut trak_body = edts;
        trak_body.extend_from_slice(&mdia);
        let mut moov_body = box_bytes(b"mvhd", &mvhd);
        moov_body.extend_from_slice(&box_bytes(b"trak", &trak_body));
        let mut mp4 = box_bytes(b"ftyp", b"dash\0\0\0\0");
        mp4.extend_from_slice(&box_bytes(b"moov", &moov_body));

        let parsed = super::parse_mp4_elst(&mp4).unwrap();
        assert_eq!(parsed, super::Mp4Elst { movie_timescale: 44_100, media_timescale: 44_100, segment_duration: 100, media_time: 16 });

        // Large embedded cover art in `udta` pushing `moov` past the 64 KB first block still parses.
        let mut big_moov_body = moov_body;
        big_moov_body.extend_from_slice(&box_bytes(b"udta", &vec![0u8; 80_000]));
        let mut big_mp4 = box_bytes(b"ftyp", b"dash\0\0\0\0");
        big_mp4.extend_from_slice(&box_bytes(b"moov", &big_moov_body));
        assert_eq!(super::parse_mp4_elst(&big_mp4[..65_536]), Some(parsed));

        // So does a long song laid out plain, its sample table in `trak` past the first block.
        let mdia = box_bytes(b"mdia", &[box_bytes(b"mdhd", &mdhd), box_bytes(b"minf", &box_bytes(b"stbl", &vec![0u8; 80_000]))].concat());
        let trak = box_bytes(b"trak", &[box_bytes(b"edts", &box_bytes(b"elst", &elst)), mdia].concat());
        let long_mp4 = [box_bytes(b"ftyp", b"M4A \0\0\0\0"), box_bytes(b"moov", &[box_bytes(b"mvhd", &mvhd), trak].concat())].concat();
        assert_eq!(super::parse_mp4_elst(&long_mp4[..65_536]), Some(parsed));

        // Stereo stream of 140 frames: 16 leading zeros, 100 ones, 24 trailing zeros.
        let mut samples = vec![0.0f32; 16 * 2];
        samples.extend(std::iter::repeat_n(1.0f32, 100 * 2));
        samples.extend(std::iter::repeat_n(0.0f32, 24 * 2));
        let src = rodio::buffer::SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap(), samples);
        let trimmed: Vec<f32> = super::Mp4Trim::new(src, Some(parsed)).collect();
        assert_eq!(trimmed.len(), 100 * 2);
        assert!(trimmed.iter().all(|&s| s == 1.0));
    }

    /// Progressive streaming delivers bytes from live chunks before block 0 finishes,
    /// allowing Opus/AAC/HLS decoders to open on the first TCP packet.
    #[tokio::test(flavor = "multi_thread")]
    async fn progressive_read_returns_before_block_zero_completes() {
        use std::io::Read;
        let shared = super::Shared::new(super::FIRST * 2, 10_000, None, false, false);
        let mut reader = super::StreamReader::new(shared.clone());
        let read_task = tokio::task::spawn_blocking(move || {
            let prefix = reader.peek_prefix(4).unwrap();
            let mut buf = [0u8; 16];
            let n = reader.read(&mut buf).unwrap();
            (prefix, buf[..n].to_vec())
        });
        while !shared.inner.lock().unwrap().awaited(0) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        // Only 10 bytes arrived out of 32 KB block 0: reader must wake and return immediately.
        shared.push_live(0, bytes::Bytes::from_static(b"OggS123456"));
        let (prefix, read_bytes) = tokio::time::timeout(Duration::from_secs(2), read_task).await.expect("reader waited for full block 0").unwrap();
        assert_eq!(&prefix[..], b"OggS");
        assert_eq!(&read_bytes[..], b"OggS123456");
        assert!(shared.inner.lock().unwrap().blocks[0].is_none(), "block 0 was not complete yet");
    }

    /// Multi-block spans bundle blocks 0..6 (992 KiB < 1 MiB) in one streaming HTTP range,
    /// clamp prefetches to `HEAD_BLOCKS`, and clamp partway reopens (`fetch_from`) to block 0.
    #[test]
    fn multi_block_spans_bundle_first_megabyte_and_respect_limits() {
        let full = super::Shared::new(4_000_000, 200_000, None, false, false);
        let span0 = match full.claim_span(true) {
            super::SpanClaim::Span(s) => s,
            _ => panic!("expected span 0"),
        };
        assert_eq!(span0, 0..6, "blocks 0..6 total 992 KiB (< 1 MiB)");
        // Prefetch clamps to HEAD_BLOCKS (3 blocks = 224 KiB in a single request).
        let prefetch = super::Shared::new(4_000_000, 200_000, None, false, true);
        let pspan = match prefetch.claim_span(true) {
            super::SpanClaim::Span(s) => s,
            _ => panic!("expected prefetch span"),
        };
        assert_eq!(pspan, 0..super::HEAD_BLOCKS);
        // Reopen partway (`fetch_from`) only claims block 0 first, then jumps to the target.
        let reopen = super::Shared::new(4_000_000, 200_000, None, false, false);
        reopen.fetch_from(120.0);
        let rspan = match reopen.claim_span(true) {
            super::SpanClaim::Span(s) => s,
            _ => panic!("expected reopen span 0"),
        };
        assert_eq!(rspan, 0..1);
    }

    /// Mid-stream silence on an actively played track triggers a proactive hedge to the
    /// second host and resumes from the exact byte already received without hitting STALL.
    #[tokio::test(flavor = "multi_thread")]
    #[cfg_attr(target_os = "macos", ignore)]
    async fn hedged_retry_recovers_mid_stream_blackhole() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let blackhole = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = blackhole.local_addr().unwrap().port();
        let backup = tokio::net::TcpListener::bind(("127.0.0.2", port)).await.unwrap();
        let total = super::FIRST as usize;
        let payload: Vec<u8> = (0..total).map(|i| (i % 251) as u8).collect();
        let bh_task = tokio::spawn({
            let payload = payload.clone();
            async move {
                let mut kept = Vec::new();
                while let Ok((mut s, _)) = blackhole.accept().await {
                    let mut req = Vec::new();
                    while !req.ends_with(b"\r\n\r\n") {
                        let mut b = [0u8; 512];
                        let Ok(n) = s.read(&mut b).await else { break };
                        if n == 0 { break; }
                        req.extend_from_slice(&b[..n]);
                    }
                    // Deliver half, then go silently blackholed forever.
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n\r\n").as_bytes()).await;
                    let _ = s.write_all(&payload[..total / 2]).await;
                    kept.push(s);
                }
            }
        });
        let backup_ranges = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let bk_task = tokio::spawn({
            let (payload, backup_ranges) = (payload.clone(), backup_ranges.clone());
            async move {
                loop {
                    let (mut s, _) = backup.accept().await.unwrap();
                    let mut req = Vec::new();
                    while !req.ends_with(b"\r\n\r\n") {
                        let mut b = [0u8; 512];
                        let n = s.read(&mut b).await.unwrap();
                        if n == 0 { break; }
                        req.extend_from_slice(&b[..n]);
                    }
                    let line = String::from_utf8_lossy(&req).lines().next().unwrap_or_default().to_owned();
                    let range = line.split("range=").nth(1).unwrap().split([' ', '&']).next().unwrap().to_owned();
                    backup_ranges.lock().unwrap().push(range.clone());
                    let (a, b) = range.split_once('-').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())).unwrap();
                    let slice = &payload[a..=b];
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", slice.len()).as_bytes()).await;
                    let _ = s.write_all(slice).await;
                }
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .resolve("rr4---sn-first.googlevideo.com", "127.0.0.1:0".parse().unwrap())
            .resolve("rr2---sn-second.googlevideo.com", "127.0.0.2:0".parse().unwrap())
            .build()
            .unwrap();
        let url = format!("http://rr4---sn-first.googlevideo.com:{port}/videoplayback?mn=sn-first,sn-second&fvip=2");
        let shared = super::Shared::new(total as u64, 10_000, None, false, false);
        let mut reader = super::StreamReader::new(shared.clone());
        let read_all = tokio::task::spawn_blocking(move || reader.block_at(0));
        let t0 = Instant::now();
        let dl = super::download(http, super::Media::File(url), String::new(), shared.clone(), None);
        tokio::time::timeout(Duration::from_secs(6), dl).await.expect("hedged download stalled");
        let got = read_all.await.unwrap().unwrap();
        let elapsed = t0.elapsed();
        bh_task.abort();
        bk_task.abort();
        assert_eq!(&got[..], &payload[..]);
        // Hedge must beat WAITED_STALL (4 s) AND resume exactly from half!
        assert!(elapsed < Duration::from_secs(3), "took {elapsed:?}, hedge did not fire early");
        assert_eq!(*backup_ranges.lock().unwrap(), [format!("{}-{}", total / 2, total - 1)]);
    }

    /// A real podcast's newest episode played the way an RSS episode is: found past its
    /// tracking redirects, downloaded in `Range` requests, decoded as MP3, seeked.
    /// `cargo test --release -- --ignored feed_file_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn feed_file_live() {
        let (http, ua) = (reqwest::Client::new(), crate::webmusic::UA);
        let rss = http.get("https://feeds.npr.org/510289/podcast.xml").header("User-Agent", ua).send().await.unwrap().text().await.unwrap();
        let tag = &rss[rss.find("<enclosure").unwrap()..];
        let url = tag[tag.find(" url=\"").unwrap() + 6..].split('"').next().unwrap().replace("&amp;", "&");
        let (file, size) = super::probe_feed(&http, &url, ua).await.unwrap();
        println!("{url}\n  -> {file}: {size} bytes");
        let shared = super::Shared::feed(size, 0, false);
        let t = Instant::now();
        super::download(http, super::Media::Feed(file), ua.to_owned(), shared.clone(), None).await;
        assert!(shared.error().is_none(), "{:?}", shared.error());
        println!("  downloaded in {:?}", t.elapsed());
        let mut d = super::decoder(shared.clone(), true).unwrap();
        let (ch, rate) = (d.channels().get() as usize, d.sample_rate().get() as usize);
        let secs = d.by_ref().count() as f64 / (ch * rate) as f64;
        println!("  {ch} ch {rate} Hz, {secs:.1} s");
        assert!(secs > 60.0, "too short: {secs} s");
        let mut d = super::decoder(shared, true).unwrap();
        let half = Duration::from_secs_f64(secs / 2.0);
        let t = Instant::now();
        d.try_seek(half).unwrap();
        println!("  seek to {:.1} s took {:?}", half.as_secs_f64(), t.elapsed());
        let left = d.count() as f64 / (ch * rate) as f64;
        println!("  {left:.1} s left");
        // Coarse: an estimate from the bitrate.
        assert!((left - (secs - half.as_secs_f64())).abs() < 5.0, "seek off");
    }

    /// Signed out: how songs start and keep playing on a phone's mobile data. Each song's
    /// stream is resolved and downloaded through `YTM_NETSIM`, an HTTP proxy that plays a
    /// 3G or 4G link (its latency, its rate shared by every connection, TCP's slow start);
    /// its first sound is timed, and its playback from there is played out against when
    /// each part arrived. `YTM_BENCH_HLS=1`: the HLS segments instead of the file.
    /// `YTM_NETSIM=http://127.0.0.1:8899 cargo test -- --ignored mobile_network_live --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn mobile_network_live() {
        let api = crate::ytmapi::Api::new(&std::env::temp_dir().join("ytm-rs-netsim-test"));
        let vd = api.visitor_data(false).await.unwrap();
        // As the app has them: the API's client and the streams'.
        let client = |b: reqwest::ClientBuilder| match std::env::var("YTM_NETSIM") {
            Ok(p) => b.proxy(reqwest::Proxy::all(p).unwrap()).build().unwrap(),
            Err(_) => b.build().unwrap(),
        };
        let http = client(crate::proxy::tune(reqwest::Client::builder()));
        let media = client(crate::proxy::tune_media(reqwest::Client::builder()));
        let hls = std::env::var_os("YTM_BENCH_HLS").is_some();
        if std::env::var_os("YTM_BENCH_WARM").is_some() {
            let _ = http.head(crate::innertube::WARM_URL).header("User-Agent", crate::innertube::UA).send().await;
            if hls {
                let _ = http.head(crate::innertube::MANIFEST_WARM_URL).header("User-Agent", crate::innertube::UA).send().await;
            }
        }
        let seek_to: Option<f64> = std::env::var("YTM_BENCH_SEEK").ok().and_then(|s| s.parse().ok());
        let ids = std::env::var("YTM_BENCH_IDS").unwrap_or_else(|_| "4RzTAS6njw4,kJQP7kiw5Fk,fJ9rUzIMcZQ".into());
        for id in ids.split(',') {
            let t0 = Instant::now();
            let (shared, source) = if hls {
                let s = crate::innertube::hls_audio(&http, &media, id, &vd).await.unwrap();
                let (starts, urls) = s.segments.into_iter().unzip();
                (super::Shared::segmented(starts, s.duration_ms, s.loudness_db, false), super::Media::Segments(urls))
            } else {
                let s = crate::innertube::audio_stream(&http, id, &vd, crate::innertube::Want::Play).await.unwrap();
                (super::Shared::new(s.size, s.duration_ms, s.loudness_db, s.opus, false), super::Media::File(s.url))
            };
            let resolved = t0.elapsed();
            let t1 = Instant::now();
            let n = shared.inner.lock().unwrap().blocks.len();
            let watcher = tokio::spawn({
                let shared = shared.clone();
                async move {
                    let mut at = vec![None; n];
                    loop {
                        {
                            let inner = shared.inner.lock().unwrap();
                            for (i, a) in at.iter_mut().enumerate() {
                                if a.is_none() && inner.ever[i] {
                                    *a = Some(t1.elapsed().as_secs_f64());
                                }
                            }
                        }
                        if at.iter().all(Option::is_some) || *shared.done.borrow() {
                            break at;
                        }
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                }
            });
            // `YTM_BENCH_PLAY=<s>`: that much is played out in real time as well, with half a
            // second's output buffer, each time it runs dry counted as a stall.
            let play_for: f64 = std::env::var("YTM_BENCH_PLAY").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let opener = tokio::task::spawn_blocking({
                let shared = shared.clone();
                move || {
                    let mut d = super::decoder(shared, seek_to.is_some()).unwrap();
                    d.next();
                    let first_sound = t1.elapsed().as_secs_f64();
                    let seek_took = seek_to.map(|secs| {
                        let ts = Instant::now();
                        d.try_seek(Duration::from_secs_f64(secs)).unwrap();
                        d.next();
                        ts.elapsed().as_secs_f64()
                    });
                    let per_sec = (d.channels().get() as usize * d.sample_rate().get() as usize) as f64;
                    let start = Instant::now();
                    let (mut n, mut waited, mut stalls) = (0usize, 0.0, 0);
                    while play_for > 0.0 && d.next().is_some() {
                        n += 1;
                        if n % 4800 != 0 {
                            continue;
                        }
                        let heard = n as f64 / per_sec;
                        let clock = start.elapsed().as_secs_f64() - waited;
                        if clock > heard {
                            if clock - heard > 0.05 {
                                stalls += 1;
                            }
                            waited += clock - heard;
                        } else if heard > clock + 0.5 {
                            std::thread::sleep(Duration::from_secs_f64(heard - clock - 0.5));
                        }
                        if heard >= play_for {
                            break;
                        }
                    }
                    (first_sound, seek_took, stalls, waited, d)
                }
            });
            super::download(media.clone(), source, crate::innertube::UA.to_owned(), shared.clone(), None).await;
            let whole = t1.elapsed().as_secs_f64();
            let (first_sound, seek_took, played_stalls, played_waited, decoder) = opener.await.unwrap();
            drop(decoder);
            if let Some(s) = seek_took {
                println!("{id}: seek to {:.0} s took {s:.2} s", seek_to.unwrap());
            }
            if play_for > 0.0 {
                println!("{id}: played {play_for:.0} s: first sound {first_sound:.2} s, {played_stalls} stalls ({played_waited:.1} s)");
            }
            let at = watcher.await.unwrap();
            assert!(shared.error().is_none(), "{id}: {:?}", shared.error());
            let bytes: usize = shared.inner.lock().unwrap().blocks.iter().map(|b| b.as_ref().map_or(0, |b| b.len())).sum();
            let secs = shared.duration_ms as f64 / 1000.0;
            let starts: Vec<f64> = (0..n)
                .map(|i| match &shared.segments {
                    Some(s) => s[i],
                    None => super::block_start(i) as f64 / bytes as f64 * secs,
                })
                .collect();
            // Played from the first sound on: each part is due when playback reaches it,
            // later by however long it has waited so far.
            let (mut waited, mut stalls) = (0.0, 0);
            for i in 1..n {
                let due = first_sound + waited + starts[i];
                let got = at[i].unwrap();
                if got > due {
                    waited += got - due;
                    stalls += 1;
                }
            }
            println!(
                "{id}: resolve {:.2} s, first part {:.2} s, first sound {first_sound:.2} s, {stalls} stalls ({waited:.1} s), whole {whole:.1} s ({:.0} kbps, {:.0} kbps audio)",
                resolved.as_secs_f64(),
                at[0].unwrap(),
                bytes as f64 * 8.0 / whole / 1000.0,
                bytes as f64 * 8.0 / secs / 1000.0,
            );
        }
    }
}
