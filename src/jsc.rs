//! Solves the challenges on signed-in stream URLs (the `sig` signature and the `n`
//! throttling parameter) with yt-dlp's EJS solver, run in an embedded QuickJS, so no
//! Node or yt-dlp process is involved.
//!
//! The player script is preprocessed once per player version and cached on disk, along
//! with its compiled bytecode (source and debug info stripped). Loading that takes a
//! fraction of parsing the 4 MB script, so the worker thread can exit soon after each
//! burst of solves and give QuickJS's ~20 MB back instead of holding it all session.
//!
//! Each client's URLs are solved with its own build of the script ([`Variant`]): the web
//! player's for YouTube Music's web client, the TV player's `tcl` build for the TV client.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, Sender};
use rquickjs::{Context, Runtime, qjs};
use tokio::sync::oneshot;

/// yt-dlp/ejs 0.9.0 (Unlicense; bundles meriyah, ISC, and astring, MIT), the one yt-dlp
/// 2026.12.06 runs: it solves the `tcl` builds the TV client needs.
const LIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/solver-lib.z"));
const CORE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/solver-core.z"));
/// What ejs 0.9.0's core expects around it, as yt-dlp sets it up (`ejs.py`): its
/// libraries through `require`, and `structuredClone`, which a runtime may lack.
const SETUP: &str = r#"
function require(name) {
  const result = (lib?.lib ?? lib)[name];
  if (!result) {
    throw `Missing library: ${name}`;
  }
  return result;
}
if (typeof structuredClone !== "function") {
  globalThis.structuredClone = (x) => JSON.parse(JSON.stringify(x));
}
"#;
/// A song's resolve and the next one's prefetch solve within seconds of each other.
const IDLE: Duration = Duration::from_secs(20);
/// YouTube rolls out new player versions every few days.
const PLAYER_TTL: Duration = Duration::from_secs(3600);
/// Preparing a player holds its lock, so every stream lookup waits on these fetches: the
/// client's own timeout is per read, and a server answering a trickle at a time would
/// otherwise hold them up for good. The page names the player; the script is ~4 MB.
const PAGE_TIMEOUT: Duration = Duration::from_secs(20);
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(60);
/// Far longer than preparing a player or a solve takes, even on a slow machine.
const JS_LIMIT: Duration = Duration::from_secs(60);

/// The build of YouTube's player script a client's challenges are solved with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// The web player (`player_ias`) of the version iframe_api names, for YouTube
    /// Music's web client. A 5-digit signature timestamp.
    Web,
    /// The `tcl` build of the version YouTube's TV page loads, for the TV client
    /// (`webmusic::TV_VERSION`), as yt-dlp's `tv_downgraded` takes it. An 8-digit
    /// signature timestamp.
    Tv,
}

impl Variant {
    /// The folder its prepared players are kept in, under the data folder.
    fn dir(self) -> &'static str {
        match self {
            Self::Web => "ejs",
            Self::Tv => "ejs-tv",
        }
    }

    /// Its script, under `/s/player/<version>/`.
    fn script(self) -> &'static str {
        match self {
            Self::Web => "player_ias.vflset/en_US/base.js",
            Self::Tv => "player_ias_tcl.vflset/en_US/base.js",
        }
    }
}

#[derive(Clone)]
pub struct Player {
    pub id: String,
    pub sts: u32,
    variant: Variant,
}

type Reply<T> = oneshot::Sender<anyhow::Result<T>>;

enum Job {
    Preprocess { base: String, reply: Reply<String> },
    Solve { path: PathBuf, n: Option<String>, sig: Option<String>, reply: Reply<(Option<String>, Option<String>)> },
}

/// One variant's current player.
#[derive(Default)]
struct Prepared {
    player: tokio::sync::Mutex<Option<(Player, Instant)>>,
    /// When preparing a player last failed: each song would otherwise download
    /// base.js (~3 MB) and preprocess it again.
    failed: Mutex<Option<Instant>>,
}

pub struct Solver {
    data_dir: PathBuf,
    worker: Mutex<Option<Sender<Job>>>,
    web: Prepared,
    tv: Prepared,
}

impl Solver {
    pub fn new(data_dir: &Path) -> Self {
        Self { data_dir: data_dir.to_owned(), worker: Mutex::new(None), web: Prepared::default(), tv: Prepared::default() }
    }

    fn prepared(&self, variant: Variant) -> &Prepared {
        match variant {
            Variant::Web => &self.web,
            Variant::Tv => &self.tv,
        }
    }

    /// The current web player version, preprocessed and ready to solve with.
    pub async fn player(&self, http: &reqwest::Client) -> anyhow::Result<Player> {
        self.player_of(http, Variant::Web).await
    }

    /// The current TV player version's `tcl` build, preprocessed and ready to solve with.
    pub async fn tv_player(&self, http: &reqwest::Client) -> anyhow::Result<Player> {
        self.player_of(http, Variant::Tv).await
    }

    async fn player_of(&self, http: &reqwest::Client, variant: Variant) -> anyhow::Result<Player> {
        let prepared = self.prepared(variant);
        let mut cached = prepared.player.lock().await;
        if let Some((p, _)) = cached.as_ref().filter(|(_, at)| at.elapsed() < PLAYER_TTL) {
            return Ok(p.clone());
        }
        if prepared.failed.lock().unwrap().is_some_and(|at| at.elapsed() < Duration::from_secs(600)) {
            anyhow::bail!("the {variant:?} player couldn't be prepared a moment ago");
        }
        let res = self.prepare(http, variant).await;
        match &res {
            Ok(p) => *cached = Some((p.clone(), Instant::now())),
            Err(_) => *prepared.failed.lock().unwrap() = Some(Instant::now()),
        }
        res
    }

    async fn prepare(&self, http: &reqwest::Client, variant: Variant) -> anyhow::Result<Player> {
        let id = match variant {
            Variant::Web => {
                let iframe = http.get("https://www.youtube.com/iframe_api").timeout(PAGE_TIMEOUT).send().await?.error_for_status()?.text().await?;
                player_id(&iframe).ok_or_else(|| anyhow::anyhow!("no player version in iframe_api"))?
            }
            // The page a TV opens, as the TV client's own browser asks for it (yt-dlp's
            // `_download_ytcfg`): its player is the one that client's URLs are signed for.
            Variant::Tv => {
                let page = http.get("https://www.youtube.com/tv").header("User-Agent", crate::webmusic::TV_UA).timeout(PAGE_TIMEOUT).send().await?.error_for_status()?.text().await?;
                js_url_player_id(&page).ok_or_else(|| anyhow::anyhow!("no player version on YouTube's TV page"))?
            }
        };
        let dir = self.data_dir.join(variant.dir());
        let script = dir.join(format!("{id}.js"));
        let sts = match std::fs::read_to_string(dir.join(format!("{id}.sts"))).ok().and_then(|s| s.trim().parse().ok()) {
            Some(sts) if script.exists() => sts,
            _ => {
                let t = Instant::now();
                let url = format!("https://www.youtube.com/s/player/{id}/{}", variant.script());
                let base = http.get(url).timeout(SCRIPT_TIMEOUT).send().await?.error_for_status()?.text().await?;
                let sts = signature_timestamp(&base).ok_or_else(|| anyhow::anyhow!("no signatureTimestamp in player {id} ({variant:?})"))?;
                let (reply, rx) = oneshot::channel();
                self.send(Job::Preprocess { base, reply })?;
                let pre = rx.await?.map_err(|e| e.context(format!("preparing player {id} ({variant:?})")))?;
                // Keep only the current player: each is ~4 MB.
                if let Ok(old) = std::fs::read_dir(&dir) {
                    for f in old.flatten() {
                        let _ = std::fs::remove_file(f.path());
                    }
                }
                std::fs::create_dir_all(&dir)?;
                std::fs::write(&script, pre)?;
                std::fs::write(dir.join(format!("{id}.sts")), sts.to_string())?;
                log::info!("player {id} ({variant:?}) preprocessed in {:?}", t.elapsed());
                sts
            }
        };
        Ok(Player { id, sts, variant })
    }

    /// A web player has been prepared, so solving won't wait for a download and
    /// preprocess (an expired one only re-checks the version; a new version is rare).
    pub fn ready(&self) -> bool {
        self.web.player.try_lock().is_ok_and(|p| p.is_some())
    }

    /// Prepare the current web player and load it into the worker ahead of the first song.
    pub async fn warm(&self, http: &reqwest::Client) -> anyhow::Result<()> {
        let player = self.player(http).await?;
        self.solve(&player, None, None).await.map(|_| ())
    }

    pub async fn solve(&self, player: &Player, n: Option<String>, sig: Option<String>) -> anyhow::Result<(Option<String>, Option<String>)> {
        let path = self.data_dir.join(player.variant.dir()).join(format!("{}.js", player.id));
        let (reply, rx) = oneshot::channel();
        self.send(Job::Solve { path: path.clone(), n: n.clone(), sig: sig.clone(), reply })?;
        let res = match rx.await {
            Ok(res) => res,
            // The worker hit its idle timeout just as the job arrived; a new one takes it.
            Err(_) => {
                let (reply, rx) = oneshot::channel();
                self.send(Job::Solve { path, n, sig, reply })?;
                rx.await?
            }
        };
        // Which of YouTube's player versions it failed on: a new one can break the solver
        // (#411), and a report's log should say which (#455).
        res.map_err(|e| e.context(format!("player {} ({:?})", player.id, player.variant)))
    }

    /// Hand a job to the worker, starting it if it has exited.
    fn send(&self, mut job: Job) -> anyhow::Result<()> {
        let mut worker = self.worker.lock().unwrap();
        if let Some(tx) = worker.as_ref() {
            match tx.send(job) {
                Ok(()) => return Ok(()),
                Err(e) => job = e.0, // it went idle and exited
            }
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        std::thread::Builder::new().name("jsc".into()).spawn(move || {
            let mut loaded: Option<(PathBuf, Runtime, Context)> = None;
            loop {
                match rx.recv_timeout(IDLE) {
                    Ok(Job::Preprocess { base, reply }) => {
                        let _ = reply.send(preprocess(&base));
                    }
                    Ok(Job::Solve { path, n, sig, reply }) => {
                        if loaded.as_ref().is_none_or(|(p, ..)| *p != path) {
                            loaded = None;
                            match load(&path) {
                                Ok((rt, ctx)) => loaded = Some((path, rt, ctx)),
                                Err(e) => {
                                    let _ = reply.send(Err(e));
                                    continue;
                                }
                            }
                        }
                        let (_, rt, ctx) = loaded.as_ref().unwrap();
                        watchdog(rt);
                        let _ = reply.send(solve(ctx, n, sig));
                    }
                    Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
                }
            }
        })?;
        tx.send(job).map_err(|_| anyhow::anyhow!("solver thread failed to start"))?;
        *worker = Some(tx);
        Ok(())
    }
}

fn js_err(ctx: &rquickjs::Ctx, e: rquickjs::Error) -> anyhow::Error {
    if matches!(e, rquickjs::Error::Exception) {
        let ex = ctx.catch();
        let msg = ex.as_exception().map(|x| x.to_string()).or_else(|| ex.as_string().and_then(|s| s.to_string().ok()));
        anyhow::anyhow!("js: {}", msg.unwrap_or_else(|| "exception".into()))
    } else {
        anyhow::anyhow!("js: {e}")
    }
}

/// Stop what `rt` runs from now on after `JS_LIMIT`: YouTube's script hanging would
/// otherwise hold up every song's solve for good.
fn watchdog(rt: &Runtime) {
    let deadline = Instant::now() + JS_LIMIT;
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
}

/// Parse the player and extract its solver functions into a standalone script.
fn preprocess(base: &str) -> anyhow::Result<String> {
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    ctx.with(|ctx| {
        let input = serde_json::json!({"type": "player", "player": base, "output_preprocessed": true, "requests": []});
        let (lib, core) = (crate::packed::text(LIB), crate::packed::text(CORE));
        let src = format!("{lib}\n{SETUP}\n{core}\nJSON.stringify(jsc.default({input}))");
        let out: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
        let v: serde_json::Value = serde_json::from_str(&out)?;
        v["preprocessed_player"].as_str().map(str::to_owned).ok_or_else(|| anyhow::anyhow!("solver returned no player: {out:.200}"))
    })
}

fn load(path: &Path) -> anyhow::Result<(Runtime, Context)> {
    let t = std::time::Instant::now();
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    let cached = path.with_extension("qbc");
    let fresh = match std::fs::read(&cached) {
        Ok(bc) => ctx.with(|ctx| run_bytecode(&ctx, &bc)).inspect_err(|e| log::info!("jsc: cached bytecode unusable ({e:#}); recompiling")).is_err(),
        Err(_) => true,
    };
    if fresh {
        let bc = compile(&std::fs::read_to_string(path)?)?;
        ctx.with(|ctx| run_bytecode(&ctx, &bc))?;
        let _ = std::fs::write(&cached, &bc);
    }
    log::debug!("jsc: loaded solver in {:?}", t.elapsed());
    Ok((rt, ctx))
}

/// Compile the preprocessed solver (a function body that fills `_result`) to bytecode
/// that defines the global `_r`.
fn compile(pre: &str) -> anyhow::Result<Vec<u8>> {
    let rt = Runtime::new()?;
    rt.set_max_stack_size(64 << 20);
    watchdog(&rt);
    let ctx = Context::full(&rt)?;
    // QuickJS's parser wants a NUL after the source.
    let src = format!("var _r = {{n: null, sig: null}};\n(function (_result) {{\n{pre}\n}})(_r);\n\0");
    ctx.with(|ctx| unsafe {
        let c = ctx.as_raw().as_ptr();
        let flags = (qjs::JS_EVAL_TYPE_GLOBAL | qjs::JS_EVAL_FLAG_COMPILE_ONLY) as i32;
        let f = qjs::JS_Eval(c, src.as_ptr().cast(), (src.len() - 1) as _, c"solver.js".as_ptr(), flags);
        if qjs::JS_IsException(f) {
            return Err(js_err(&ctx, rquickjs::Error::Exception));
        }
        let mut len = 0;
        let flags = (qjs::JS_WRITE_OBJ_BYTECODE | qjs::JS_WRITE_OBJ_STRIP_SOURCE | qjs::JS_WRITE_OBJ_STRIP_DEBUG) as i32;
        let buf = qjs::JS_WriteObject(c, &mut len, f, flags);
        qjs::JS_FreeValue(c, f);
        anyhow::ensure!(!buf.is_null(), "js: couldn't write bytecode");
        let out = std::slice::from_raw_parts(buf, len as usize).to_vec();
        qjs::js_free(c, buf.cast());
        Ok(out)
    })
}

/// Run bytecode from `compile` in `ctx`.
fn run_bytecode(ctx: &rquickjs::Ctx, bc: &[u8]) -> anyhow::Result<()> {
    unsafe {
        let c = ctx.as_raw().as_ptr();
        let f = qjs::JS_ReadObject(c, bc.as_ptr(), bc.len() as _, qjs::JS_READ_OBJ_BYTECODE as i32);
        if qjs::JS_IsException(f) {
            return Err(js_err(ctx, rquickjs::Error::Exception));
        }
        // Consumes `f`.
        let r = qjs::JS_EvalFunction(c, f);
        if qjs::JS_IsException(r) {
            return Err(js_err(ctx, rquickjs::Error::Exception));
        }
        qjs::JS_FreeValue(c, r);
    }
    Ok(())
}

fn solve(ctx: &Context, n: Option<String>, sig: Option<String>) -> anyhow::Result<(Option<String>, Option<String>)> {
    ctx.with(|ctx| {
        let run = |kind: &str, input: Option<String>| -> anyhow::Result<Option<String>> {
            let Some(input) = input else { return Ok(None) };
            let src = format!("_r.{kind}({})", serde_json::to_string(&input)?);
            let out: String = ctx.eval(src).map_err(|e| js_err(&ctx, e))?;
            Ok(Some(out))
        };
        Ok((run("n", n)?, run("sig", sig)?))
    })
}

/// `player\/5203c085\/` in iframe_api's script: a version is 8 hex digits (or more,
/// as yt-dlp allows).
fn player_id(iframe: &str) -> Option<String> {
    iframe.match_indices("player").find_map(|(i, _)| {
        let rest = iframe[i + 6..].trim_start_matches(['\\', '/']);
        let len = rest.bytes().take_while(u8::is_ascii_hexdigit).count();
        (len >= 8 && rest[len..].starts_with(['\\', '/'])).then(|| rest[..len].to_owned())
    })
}

/// The version in a page's player URL (`"jsUrl":"/s/player/b6fad11a/tv-player-ias…"`, or
/// `PLAYER_JS_URL`), where yt-dlp reads it (`_extract_player_url`).
fn js_url_player_id(page: &str) -> Option<String> {
    ["\"PLAYER_JS_URL\":\"", "\"jsUrl\":\""].iter().find_map(|key| {
        let start = page.find(key)? + key.len();
        let url = page[start..].split('"').next()?.replace("\\/", "/");
        let rest = &url[url.find("/s/player/")? + "/s/player/".len()..];
        let len = rest.bytes().take_while(u8::is_ascii_hexdigit).count();
        (len >= 8 && rest[len..].starts_with('/')).then(|| rest[..len].to_owned())
    })
}

/// `signatureTimestamp:20732` (or `sts:20732`) in the player script: 5 digits in most
/// builds, 8 in the `tcl` ones (`20795001`).
fn signature_timestamp(base: &str) -> Option<u32> {
    ["signatureTimestamp", "sts"].iter().find_map(|key| {
        base.match_indices(key).find_map(|(i, _)| {
            let rest = base[i + key.len()..].trim_start().strip_prefix(':')?.trim_start();
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            (5..=8).contains(&digits.len()).then(|| digits.parse().ok()).flatten()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_player_id_and_sts() {
        assert_eq!(player_id(r"var a='https:\/\/www.youtube.com\/s\/player\/5203c085\/www-widgetapi.vflset'").as_deref(), Some("5203c085"));
        assert_eq!(signature_timestamp("x={a:1,signatureTimestamp:20732,b:2}"), Some(20732));
        assert_eq!(signature_timestamp("sts:123,sts:20733"), Some(20733));
        // A `tcl` build's has 8 digits; more is something else.
        assert_eq!(signature_timestamp("x={signatureTimestamp:20795001}"), Some(20_795_001));
        assert_eq!(signature_timestamp("sts:123456789,sts:20795"), Some(20795));
        // A longer version, as yt-dlp allows; a shorter run of hex isn't one.
        assert_eq!(player_id(r"\/s\/player\/0123456789ab\/www-widgetapi.vflset").as_deref(), Some("0123456789ab"));
        assert_eq!(player_id(r"\/s\/player\/0123abc\/www-widgetapi.vflset"), None);
    }

    #[test]
    fn the_tv_page_names_its_player() {
        // As YouTube's TV page has it, in its player's context config.
        let page = r#"..."WEB_PLAYER_CONTEXT_CONFIGS":{"WEB_PLAYER_CONTEXT_CONFIG_ID_LIVING_ROOM_WATCH":{"jsUrl":"/s/player/b6fad11a/tv-player-ias.vflset/tv-player-ias.js","cssUrl":"/s/player/b6fad11a/tv-player.css"}}..."#;
        assert_eq!(js_url_player_id(page).as_deref(), Some("b6fad11a"));
        // A ytcfg's own key comes first, its slashes escaped.
        let escaped = r#"{"PLAYER_JS_URL":"\/s\/player\/0badc0de\/player_ias.vflset\/en_US\/base.js","jsUrl":"/s/player/b6fad11a/x.js"}"#;
        assert_eq!(js_url_player_id(escaped).as_deref(), Some("0badc0de"));
        assert_eq!(js_url_player_id(r#"{"jsUrl":"/s/desktop/abc/x.js"}"#), None);
    }

    /// A solve that fails says which player version it was, for the log.
    #[tokio::test]
    async fn a_failed_solve_names_the_player() {
        let dir = std::env::temp_dir().join(format!("ytm-solver-test-{}", std::process::id()));
        let player = Player { id: "0badc0de".into(), sts: 0, variant: Variant::Tv };
        // No script for it in `dir`: the worker can't load it.
        let e = Solver::new(&dir).solve(&player, Some("abc".into()), None).await.unwrap_err();
        assert!(format!("{e:#}").contains("player 0badc0de (Tv)"), "{e:#}");
    }

    /// Today's players, both builds, prepared into an empty folder and solved, as the
    /// web and TV clients' URLs need. Signed out, read-only.
    /// `cargo test --locked -- --ignored players_are_solved_live --nocapture`
    #[tokio::test]
    #[ignore]
    async fn players_are_solved_live() {
        let dir = std::env::temp_dir().join(format!("ytm-solver-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (http, solver) = (reqwest::Client::new(), Solver::new(&dir));
        let (n, sig): (String, String) = ("rRp0LD8dS1Lsi1aK".into(), ('A'..='Z').chain('a'..='z').chain('0'..='9').cycle().take(107).collect());
        for player in [solver.player(&http).await.unwrap(), solver.tv_player(&http).await.unwrap()] {
            let (n_out, sig_out) = solver.solve(&player, Some(n.clone()), Some(sig.clone())).await.unwrap();
            let (n_out, sig_out) = (n_out.unwrap(), sig_out.unwrap());
            println!("{} {:?} sts {}: n {n_out}, sig {} chars", player.id, player.variant, player.sts, sig_out.len());
            assert!(!n_out.is_empty() && n_out != n, "{n_out}");
            assert!(sig_out.len() > 90 && sig_out != sig, "{sig_out}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
