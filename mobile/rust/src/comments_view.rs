//! Now playing's Comments panel for the app to draw (`ui::comments::panel`): what
//! `crate::comments` keeps for the song playing, laid out as the desktop lays it, every
//! word in the interface's language; and what's tapped on it.

use serde_json::{Value, json};

use crate::backend::Backend;
use crate::comments::{Act, Comment, Load, Node, STATE, State};
use crate::tr;

fn comment_row(st: &State, c: &Comment, thread: &str, depth: u8) -> Value {
    let liked = st.liked.get(&c.id).copied().unwrap_or(c.liked);
    let likes = if liked && !c.likes_liked.is_empty() { &c.likes_liked } else { &c.likes };
    // "▾ 11 replies" / "▴ Hide replies" under a top-level comment with replies.
    let toggle = (depth == 0 && c.replies_token.is_some() && !c.replies.is_empty() && c.replies != "0").then(|| {
        let open = st.open.contains(&c.id);
        json!({ "open": open, "label": if open { tr!("comment-hide-replies").to_owned() } else { tr!("comment-reply-count", count = c.replies.as_str()) }, "token": c.replies_token })
    });
    let mention = c.mention.min(c.text.len());
    json!({
        "kind": "comment", "id": c.id, "thread": thread, "depth": depth,
        "author": c.author, "avatar": c.avatar, "published": c.published,
        // A leading @mention, in semibold.
        "lead": &c.text[..mention], "text": &c.text[mention..],
        "creator": c.creator, "hearted": c.hearted, "liked": liked, "likes": likes,
        "likeAction": if liked { c.unlike_action.clone() } else { c.like_action.clone() },
        "replyParams": c.reply_params,
        // Answering a reply starts with its author's handle.
        "prefill": if depth > 0 { format!("{} ", c.author) } else { String::new() },
        "toggle": toggle,
        "replying": st.reply_to.as_deref() == Some(c.id.as_str()),
    })
}

fn more_row(st: &State, token: &str, label: &str, depth: u8) -> Value {
    let state = if st.pending.contains(token) {
        "pending"
    } else if st.failed.contains(token) {
        "failed"
    } else {
        "idle"
    };
    let label = match state {
        "pending" if depth == 0 => tr!("comment-loading").to_owned(),
        "pending" => tr!("comment-loading-replies").to_owned(),
        "failed" => tr!("comment-retry").to_owned(),
        _ if label.is_empty() => tr!("comment-more-replies").to_owned(),
        _ => label.to_owned(),
    };
    json!({ "kind": "more", "token": token, "depth": depth, "state": state, "label": label })
}

/// The panel for `video`, the song playing: its comments are asked for once it shows.
pub(crate) fn view(video: &str, backend: &Backend, signed_in: bool) -> Value {
    crate::comments::show(video, backend);
    let st = STATE.lock().unwrap();
    let load = match st.load {
        Load::Loading => "loading",
        Load::Off => "off",
        Load::Failed => "failed",
        Load::Ready => "ready",
    };
    let mut rows = Vec::new();
    if st.sorting.is_none() {
        for n in &st.root {
            match n {
                Node::Comment(c, d) => {
                    rows.push(comment_row(&st, c, &c.id, *d));
                    if st.open.contains(&c.id) {
                        for r in st.threads.get(&c.id).into_iter().flatten() {
                            rows.push(match r {
                                Node::Comment(r, d) => comment_row(&st, r, &c.id, *d),
                                Node::More { token, label, depth } => more_row(&st, token, label, *depth),
                            });
                        }
                    }
                }
                Node::More { token, label, depth } => rows.push(more_row(&st, token, label, *depth)),
            }
        }
    }
    json!({
        "load": load, "count": st.count, "sortable": st.sort.iter().all(Option::is_some), "newest": st.newest,
        "sorting": st.sorting.is_some(), "signedIn": signed_in, "canCompose": st.create_params.is_some(),
        "draft": st.draft, "replyDraft": st.reply_draft, "sending": st.sending, "note": st.note,
        "rows": rows,
        "texts": {
            "loading": tr!("comment-loading"), "off": tr!("comment-disabled"), "failed": tr!("comment-load-failed"),
            "tryAgain": tr!("ui-try-again"), "empty": tr!("comment-empty"), "top": tr!("comment-top"), "newest": tr!("comment-newest"),
            "signIn": tr!("comment-sign-in"), "signInButton": tr!("nav-sign-in"), "new": tr!("comment-new"), "post": tr!("comment-post"),
            "cancel": tr!("ui-cancel"), "composeOff": tr!("comment-compose-disabled"), "newReply": tr!("comment-new-reply"),
            "reply": tr!("comment-reply"), "signInReply": tr!("comment-sign-in-reply"), "like": tr!("ui-like"), "unlike": tr!("ui-unlike"),
        },
    })
}

/// Something tapped or typed on the panel, as JSON (`{"type": "Toggle", "id", "token"}`…).
/// Whether it asks to sign in.
pub(crate) fn act(json: &str, backend: &Backend, logged_in: bool) -> anyhow::Result<bool> {
    let v: Value = serde_json::from_str(json)?;
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let opt = |k: &str| v[k].as_str().map(str::to_owned);
    let mut st = STATE.lock().unwrap();
    let a = match v["type"].as_str().unwrap_or_default() {
        "Toggle" => Act::Toggle(s("id"), opt("token")),
        "Fetch" => Act::Fetch(s("token")),
        "Sort" => Act::Sort(v["newest"].as_bool().unwrap_or(false)),
        "Reply" => Act::Reply(s("id"), s("prefill")),
        "CancelReply" => Act::CancelReply,
        "SendReply" => Act::SendReply(opt("params"), s("thread")),
        "SendComment" => Act::SendComment,
        "CancelComment" => Act::CancelComment,
        "Like" => Act::Like(s("id"), opt("action"), v["on"].as_bool().unwrap_or(true)),
        "SignIn" => Act::SignIn,
        "Retry" => Act::Retry,
        // What's typed, kept here as the desktop keeps it.
        "Draft" => {
            st.draft = s("text");
            return Ok(false);
        }
        "ReplyDraft" => {
            st.reply_draft = s("text");
            return Ok(false);
        }
        other => anyhow::bail!("unknown comments act {other}"),
    };
    Ok(crate::comments::apply(&mut st, backend, logged_in, a))
}
