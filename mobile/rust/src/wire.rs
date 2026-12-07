//! Requests and answers as JSON, between the core and the Expo app. The shapes follow
//! `backend::Req`/`Resp` and `audio::AudioCmd`/`AudioEvent`, named by `type`.

use serde_json::{Value, json};

use crate::backend::{Req, Resp};

fn str_of(v: &Value, key: &str) -> anyhow::Result<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| anyhow::anyhow!("`{key}` missing"))
}

fn u64_of(v: &Value, key: &str) -> u64 {
    v.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// A request from the app.
pub fn req(json: &str) -> anyhow::Result<Req> {
    let v: Value = serde_json::from_str(json)?;
    let kind = str_of(&v, "type")?;
    Ok(match kind.as_str() {
        "Home" => Req::Home(v.get("params").and_then(Value::as_str).map(str::to_owned)),
        "Search" => Req::Search(str_of(&v, "query")?),
        "Play" => Req::Play {
            video_id: str_of(&v, "videoId")?,
            generation: u64_of(&v, "generation"),
            at: std::time::Duration::from_millis(u64_of(&v, "atMs")),
            report: v.get("report").and_then(Value::as_bool).unwrap_or(true),
            song_of: None,
            song: v.get("song").cloned().map(serde_json::from_value).transpose()?.map(Box::new),
        },
        other => anyhow::bail!("unknown request {other}"),
    })
}

/// An answer for the app.
pub fn resp(r: &Resp) -> String {
    let v = match r {
        Resp::Search(s) => json!({
            "type": "Search",
            "query": s.query,
            "tracks": s.tracks,
            "videos": s.videos,
            "albums": s.albums,
            "artists": s.artists,
            "playlists": s.playlists,
            "community": s.community,
        }),
        Resp::Home(h) => json!({ "type": "Home", "shelves": h.shelves }),
        Resp::Error(text) => json!({ "type": "Error", "text": text }),
        Resp::PlayError { generation, msg, .. } => json!({ "type": "PlayError", "generation": generation, "msg": msg }),
        _ => json!({ "type": "Unsupported" }),
    };
    v.to_string()
}

/// An audio command from the app.
pub fn audio_cmd(json: &str) -> anyhow::Result<crate::audio::AudioCmd> {
    use crate::audio::AudioCmd;
    let v: Value = serde_json::from_str(json)?;
    Ok(match str_of(&v, "type")?.as_str() {
        "Pause" => AudioCmd::Pause,
        "Resume" => AudioCmd::Resume,
        "Stop" => AudioCmd::Stop,
        "Seek" => AudioCmd::Seek(std::time::Duration::from_millis(u64_of(&v, "ms"))),
        "Volume" => AudioCmd::Volume(v.get("volume").and_then(Value::as_f64).unwrap_or(0.8) as f32),
        other => anyhow::bail!("unknown audio command {other}"),
    })
}

/// An audio engine event for the app.
pub fn audio(e: &crate::audio::AudioEvent) -> String {
    use crate::audio::AudioEvent;
    let v = match e {
        AudioEvent::Finished { generation } => json!({ "type": "Finished", "generation": generation }),
        AudioEvent::Ending { generation } => json!({ "type": "Ending", "generation": generation }),
        AudioEvent::PrepareNext { generation } => json!({ "type": "PrepareNext", "generation": generation }),
        AudioEvent::GaplessAdvanced { generation } => json!({ "type": "GaplessAdvanced", "generation": generation }),
        AudioEvent::Interrupted { generation, at, .. } => json!({ "type": "Interrupted", "generation": generation, "atMs": at.as_millis() as u64 }),
        AudioEvent::Error(text) => json!({ "type": "Error", "text": text }),
    };
    v.to_string()
}
