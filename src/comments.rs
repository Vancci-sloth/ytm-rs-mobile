//! Now playing's Comments panel (Settings › Content › Show comments), as both apps keep
//! it: the playing song's YouTube comments, Top or Newest, with their replies opening
//! inline. Signed in, a box to comment in, Reply on each comment, and likes. The
//! windows draw it (`ui::comments`, the phone's).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use serde_json::{Value, json};

use crate::backend::{Backend, Req};

#[derive(Clone)]
pub struct Comment {
    pub id: String,
    pub author: String,
    pub avatar: String,
    pub published: String,
    pub text: String,
    pub likes: String,
    /// The count once liked (YouTube sends both).
    pub likes_liked: String,
    pub replies: String,
    pub creator: bool,
    pub hearted: bool,
    pub liked: bool,
    /// Top-level only: the token for its replies.
    pub replies_token: Option<String>,
    /// Signed in only: what `comment/create_comment_reply` needs to answer it.
    pub reply_params: Option<String>,
    /// Signed in only: the `comment/perform_comment_action` actions to like and unlike it.
    pub like_action: Option<String>,
    pub unlike_action: Option<String>,
    /// Bytes of `text` that are a leading @mention (YouTube shows it as a link, with no
    /// space after it in the text itself).
    pub mention: usize,
}

#[derive(Clone)]
pub enum Node {
    Comment(Box<Comment>, u8),
    /// "Show more": the next page of this list.
    More { token: String, label: String, depth: u8 },
}

#[derive(Default, PartialEq)]
pub enum Load {
    #[default]
    Loading,
    Ready,
    /// The song has comments turned off.
    Off,
    Failed,
}

#[derive(Default)]
pub struct State {
    /// The song these are for: another one starts over.
    pub video: Option<String>,
    pub load: Load,
    pub count: String,
    /// Signed in only: what `comment/create_comment` needs.
    pub create_params: Option<String>,
    /// The tokens for Top and Newest, and which is showing.
    pub sort: [Option<String>; 2],
    pub newest: bool,
    /// The sort being fetched: its page replaces the list.
    pub sorting: Option<String>,
    pub root: Vec<Node>,
    /// A top-level comment's replies, by its id, once opened.
    pub threads: HashMap<String, Vec<Node>>,
    pub open: HashSet<String>,
    pub pending: HashSet<String>,
    pub failed: HashSet<String>,
    pub draft: String,
    pub reply_to: Option<String>,
    pub reply_draft: String,
    pub note: Option<String>,
    /// A comment or reply is on its way to YouTube.
    pub sending: bool,
    /// Likes clicked here, by comment id, over what YouTube sent.
    pub liked: HashMap<String, bool>,
}

pub static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// The first string keyed `key` anywhere under `v`.
fn find_str(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Object(m) => m.get(key).and_then(Value::as_str).map(str::to_owned).or_else(|| m.values().find_map(|x| find_str(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find_str(x, key)),
        _ => None,
    }
}

fn continuation_items(v: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for ep in v["onResponseReceivedEndpoints"].as_array().into_iter().flatten() {
        for k in ["reloadContinuationItemsCommand", "appendContinuationItemsAction"] {
            out.extend(ep[k]["continuationItems"].as_array().into_iter().flatten().cloned());
        }
    }
    out
}

fn mutations(v: &Value) -> Vec<Value> {
    v["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array().cloned().unwrap_or_default()
}

fn token_of(cir: &Value) -> Option<String> {
    cir["continuationEndpoint"]["continuationCommand"]["token"]
        .as_str()
        .or_else(|| cir["button"]["buttonRenderer"]["command"]["continuationCommand"]["token"].as_str())
        .map(str::to_owned)
}

fn comment(vm: &Value, muts: &[Value], replies_token: Option<String>) -> Option<Comment> {
    if vm["commentKey"].is_null() && !vm["commentViewModel"].is_null() {
        return comment(&vm["commentViewModel"], muts, replies_token);
    }
    let by_key = |k: &Value| k.as_str().and_then(|key| muts.iter().find(|m| m["entityKey"] == key)).map(|m| &m["payload"]);
    let e = &by_key(&vm["commentKey"])?["commentEntityPayload"];
    let state = by_key(&vm["toolbarStateKey"]).map(|t| &t["engagementToolbarStateEntityPayload"]);
    // Signed out, the toolbar's commands are sign-ins; signed in, Reply opens a dialog that
    // carries `createReplyParams`, and like / unlike are comment actions.
    let surface = by_key(&vm["toolbarSurfaceKey"]).map(|p| &p["engagementToolbarSurfaceEntityPayload"]);
    let action = |k: &str| surface.and_then(|p| p[k]["innertubeCommand"]["performCommentActionEndpoint"]["action"].as_str()).map(str::to_owned);
    Some(Comment {
        id: s(&vm["commentId"]),
        author: s(&e["author"]["displayName"]),
        avatar: s(&e["author"]["avatarThumbnailUrl"]),
        published: s(&e["properties"]["publishedTime"]),
        text: s(&e["properties"]["content"]["content"]),
        likes: s(&e["toolbar"]["likeCountNotliked"]),
        likes_liked: s(&e["toolbar"]["likeCountLiked"]),
        replies: s(&e["toolbar"]["replyCount"]),
        creator: e["author"]["isCreator"].as_bool().unwrap_or(false),
        hearted: state.is_some_and(|t| t["heartState"] == "TOOLBAR_HEART_STATE_HEARTED"),
        liked: state.is_some_and(|t| t["likeState"] == "TOOLBAR_LIKE_STATE_LIKED"),
        replies_token,
        reply_params: surface.and_then(|p| find_str(&p["replyCommand"], "createReplyParams")),
        like_action: action("likeCommand"),
        unlike_action: action("unlikeCommand"),
        mention: 0,
    })
}

/// `items` as rows at `depth`. A top-level thread keeps its replies behind a token; a
/// reply's own replies (YouTube nests one level deeper) come inline.
fn nodes(items: &[Value], muts: &[Value], depth: u8, out: &mut Vec<Node>) {
    for item in items {
        let t = &item["commentThreadRenderer"];
        let more = &item["continuationItemRenderer"];
        if !t.is_null() {
            let subs = t["replies"]["commentRepliesRenderer"]["subThreads"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let token = if depth == 0 { subs.iter().find_map(|x| token_of(&x["continuationItemRenderer"])) } else { None };
            if let Some(c) = comment(&t["commentViewModel"]["commentViewModel"], muts, token) {
                out.push(Node::Comment(Box::new(c), depth));
            }
            if depth > 0 {
                nodes(subs, muts, depth + 1, out);
            }
        } else if !item["commentViewModel"].is_null() {
            if let Some(c) = comment(&item["commentViewModel"], muts, None) {
                out.push(Node::Comment(Box::new(c), depth));
            }
        } else if let Some(token) = token_of(more) {
            let label = more["button"]["buttonRenderer"]["text"]["runs"][0]["text"].as_str().map(str::to_owned);
            let label = label.unwrap_or_else(|| if depth == 0 { crate::tr!("comment-more") } else { crate::tr!("comment-more-replies") }.to_owned());
            out.push(Node::More { token, label, depth });
        }
    }
}

/// Split a reply's leading @mention of someone in the thread off its text.
fn mark_mentions(list: &mut [Node], authors: &[String]) {
    for n in list {
        let Node::Comment(c, d) = n else { continue };
        if *d == 0 || c.mention > 0 {
            continue;
        }
        let text = c.text.trim_start_matches('\u{200b}');
        let Some(m) = authors.iter().filter(|a| a.len() > 1 && text.starts_with(a.as_str())).max_by_key(|a| a.len()) else { continue };
        let rest = text[m.len()..].trim_start();
        c.text = format!("{m} {rest}");
        c.mention = m.len();
    }
}

/// A first page (the song's, or another sort's): it replaces the list.
fn fill(st: &mut State, v: &Value) {
    let items = continuation_items(v);
    for item in &items {
        let h = &item["commentsHeaderRenderer"];
        if let Some(runs) = h["countText"]["runs"].as_array() {
            st.count = runs.iter().filter_map(|r| r["text"].as_str()).collect();
            st.create_params = find_str(&h["createRenderer"], "createCommentParams");
            let subs = h["sortMenu"]["sortFilterSubMenuRenderer"]["subMenuItems"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            for (slot, sub) in st.sort.iter_mut().zip(subs) {
                *slot = find_str(&sub["continuation"], "continuation").or_else(|| find_str(&sub["serviceEndpoint"], "token"));
            }
        }
    }
    st.root.clear();
    nodes(&items, &mutations(v), 0, &mut st.root);
    st.threads.clear();
    st.open.clear();
    st.reply_to = None;
    st.load = Load::Ready;
}

fn fetch(st: &mut State, backend: &Backend, token: String) {
    st.failed.remove(&token);
    if st.pending.insert(token.clone()) {
        backend.request(Req::CommentsPage { token });
    }
}

fn open_thread(st: &mut State, backend: &Backend, id: &str, token: String) {
    st.open.insert(id.to_owned());
    if !st.threads.contains_key(id) {
        st.threads.insert(id.to_owned(), vec![Node::More { token: token.clone(), label: String::new(), depth: 1 }]);
        fetch(st, backend, token);
    }
}

/// What came back for a `Req::Comments`, `Req::CommentsPage` or `Req::CommentAction`, by
/// its tag (`None`: it failed).
pub fn on_page(tag: &str, page: Option<Value>) {
    let mut guard = STATE.lock().unwrap();
    let st = &mut *guard;
    st.pending.remove(tag);
    if let Some(video) = tag.strip_prefix("video:") {
        if st.video.as_deref() == Some(video) {
            match page {
                None => st.load = Load::Failed,
                Some(v) if v["commentsOff"] == true => st.load = Load::Off,
                Some(v) => fill(st, &v),
            }
        }
        return;
    }
    if st.sorting.as_deref() == Some(tag) {
        st.sorting = None;
        match page {
            Some(v) => fill(st, &v),
            None => st.note = Some(crate::tr!("comment-sort-failed").into()),
        }
        return;
    }
    if let Some(rest) = tag.strip_prefix("like:") {
        let (id, _) = rest.rsplit_once(':').unwrap_or((rest, ""));
        if page.is_none() {
            st.liked.remove(id);
            st.note = Some(crate::tr!("comment-like-failed").into());
        }
        return;
    }
    if tag == "posted" || tag.starts_with("replied:") {
        st.sending = false;
        let thread = tag.strip_prefix("replied:");
        let Some(v) = page else {
            st.note = Some(if thread.is_some() { crate::tr!("comment-reply-failed") } else { crate::tr!("comment-post-failed") }.into());
            return;
        };
        // The new comment comes back under actions[].create…Action.contents.
        let items: Vec<Value> = v["actions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .flat_map(|o| o.values())
            .filter(|x| !x["contents"].is_null())
            .map(|x| x["contents"].clone())
            .collect();
        let mut fresh = Vec::new();
        nodes(&items, &mutations(&v), if thread.is_some() { 1 } else { 0 }, &mut fresh);
        if let Some(thread) = thread {
            st.reply_to = None;
            st.reply_draft.clear();
            if let Some(list) = st.threads.get_mut(thread) {
                list.splice(0..0, fresh);
                st.open.insert(thread.to_owned());
            }
            st.note = Some(crate::tr!("comment-reply-posted").into());
        } else {
            st.draft.clear();
            st.root.splice(0..0, fresh);
            st.note = Some(crate::tr!("comment-posted").into());
        }
        return;
    }
    // A "Show more": the page takes its place.
    let Some(v) = page else {
        st.failed.insert(tag.to_owned());
        return;
    };
    let (items, muts) = (continuation_items(&v), mutations(&v));
    let mut authors: Vec<String> = std::iter::once(&st.root)
        .chain(st.threads.values())
        .flatten()
        .filter_map(|n| if let Node::Comment(c, _) = n { Some(c.author.clone()) } else { None })
        .collect();
    for list in std::iter::once(&mut st.root).chain(st.threads.values_mut()) {
        let Some(i) = list.iter().position(|n| matches!(n, Node::More { token, .. } if token == tag)) else { continue };
        let Node::More { depth, .. } = list[i] else { unreachable!() };
        let mut fresh = Vec::new();
        nodes(&items, &muts, depth, &mut fresh);
        authors.extend(fresh.iter().filter_map(|n| if let Node::Comment(c, _) = n { Some(c.author.clone()) } else { None }));
        mark_mentions(&mut fresh, &authors);
        list.splice(i..=i, fresh);
        return;
    }
}

pub enum Act {
    Toggle(String, Option<String>),
    Fetch(String),
    Sort(bool),
    Reply(String, String),
    CancelReply,
    /// Its params, and the top-level thread it goes under.
    SendReply(Option<String>, String),
    SendComment,
    CancelComment,
    /// The comment, the action to send, and whether it ends up liked.
    Like(String, Option<String>, bool),
    SignIn,
    Retry,
}

/// Start on `video`'s comments, asked for only once the panel shows: another song's go.
pub fn show(video: &str, backend: &Backend) {
    let mut st = STATE.lock().unwrap();
    if st.video.as_deref() != Some(video) {
        *st = State { video: Some(video.to_owned()), ..Default::default() };
        backend.request(Req::Comments { video_id: video.to_owned() });
    }
}

/// Do what was asked of the panel. Whether it asks to sign in.
pub fn apply(st: &mut State, backend: &Backend, logged_in: bool, a: Act) -> bool {
    match a {
        Act::Retry => {
            st.load = Load::Loading;
            backend.request(Req::Comments { video_id: st.video.clone().unwrap_or_default() });
        }
        Act::Toggle(id, token) => {
            if !st.open.remove(&id)
                && let Some(token) = token
            {
                open_thread(st, backend, &id, token);
            }
        }
        Act::Fetch(token) => fetch(st, backend, token),
        Act::Sort(newest) => {
            if let Some(token) = st.sort[usize::from(newest)].clone()
                && st.newest != newest
                && st.sorting.is_none()
            {
                st.newest = newest;
                st.sorting = Some(token.clone());
                backend.request(Req::CommentsPage { token });
            }
        }
        Act::Reply(id, prefill) => {
            if st.reply_to.as_deref() != Some(&id) {
                st.reply_to = Some(id);
                st.reply_draft = prefill;
            }
        }
        Act::CancelReply => {
            st.reply_to = None;
            st.reply_draft.clear();
        }
        Act::SendReply(params, thread) => match params {
            _ if st.sending => {}
            Some(p) if logged_in => {
                st.sending = true;
                let body = json!({ "createReplyParams": p, "commentText": st.reply_draft.trim() });
                backend.request(Req::CommentAction { endpoint: "comment/create_comment_reply".into(), body, tag: format!("replied:{thread}") });
                st.note = Some(crate::tr!("comment-posting-reply").into());
            }
            _ => st.note = Some(crate::tr!("comment-replies-unavailable").into()),
        },
        Act::SendComment => match st.create_params.clone() {
            _ if st.sending => {}
            Some(p) if logged_in => {
                st.sending = true;
                let body = json!({ "createCommentParams": p, "commentText": st.draft.trim() });
                backend.request(Req::CommentAction { endpoint: "comment/create_comment".into(), body, tag: "posted".into() });
                st.note = Some(crate::tr!("comment-posting").into());
            }
            _ => st.note = Some(crate::tr!("comment-unavailable").into()),
        },
        Act::CancelComment => st.draft.clear(),
        Act::Like(id, action, on) => match action {
            _ if !logged_in => st.note = Some(crate::tr!("comment-sign-in-like").into()),
            Some(a) => {
                st.liked.insert(id.clone(), on);
                let body = json!({ "actions": [a] });
                backend.request(Req::CommentAction { endpoint: "comment/perform_comment_action".into(), body, tag: format!("like:{id}:{}", u8::from(on)) });
            }
            None => st.note = Some(crate::tr!("comment-like-unavailable").into()),
        },
        Act::SignIn => return true,
    }
    false
}
