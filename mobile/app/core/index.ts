// What the screens read of the core: the player (mobile/rust/src/play.rs), the app's
// frame (mobile/rust/src/shell.rs), where the song is, and what the player has to say.
// The core decides; this only keeps its last word where React can watch it.
import { useEffect, useMemo, useState, useSyncExternalStore } from 'react';
import { AppState, Dimensions, Linking, PermissionsAndroid } from 'react-native';
import { getDocumentAsync } from 'expo-document-picker';
import YtmCore, { type CoreEvent } from '../modules/ytm-core';

export type Thumb = { url: string; width: number; height: number };
/** `model::Target`, as serde writes it. */
export type Target = { Song: Track } | { Album: string } | { Playlist: string } | { Artist: string };
/** `model::Card`. */
export type Card = { title: string; subtitle: string; thumbs: Thumb[]; target: Target; round: boolean; links: Link[]; album?: string | null };
export type Link = { name: string; id?: string | null };
/** `model::Track`. */
export type Track = {
  id: string;
  title: string;
  artists: Link[];
  album?: Link | null;
  duration?: number | null;
  thumbs: Thumb[];
  explicit?: boolean;
  video?: boolean;
  music_video?: boolean;
  /** A song version standing in for a music video: the video's id, which is what's rated. */
  stands_for?: string | null;
  track_nr?: number | null;
  plays?: number | null;
  /** Added by the core for rows: the plays as the desktop words them. */
  playsText?: string;
  /** An album's row: its number in the album. */
  number?: number;
  /** An album's row by the album's own artists: no byline. */
  albumArtists?: boolean;
  /** An album's row whose credit names artists with no link (`album_credit_videos`):
   * `at` are those names' places in `artists`, a tap finds theirs from the song `video`. */
  credit?: { video: string; at: number[] } | null;
  /** Downloaded: the row's mark (`download_mark`). */
  dl?: boolean;
};

export type PlayerState = {
  keepScreenOn?: boolean;
  /** The lyrics came, and no source that's on has any: the Lyrics chip is off. */
  noLyrics?: boolean;
  /** A theme's cover fills Now playing's screen, this light (`level × readable`), and
   * crossfades to the next song's after `fade[0]` seconds, in `fade[1]`. */
  fullbleed?: { light: number; fade: [number, number] | null } | null;
  queue: Track[];
  /** More songs are on their way to the queue's end (a radio asked for). */
  moreComing?: boolean;
  /** Picking songs out of Up next: the rows picked, and what the bar says of them. */
  picks?: { rows: number[]; label: string } | null;
  index: number | null;
  generation: number;
  playing: boolean;
  buffering: boolean;
  shuffled: boolean;
  repeat: 'off' | 'all' | 'one';
  cover: { id?: string; accent: string; brightness: number } | null;
  /** The album, playlist or artist playing, while the song playing is one of it. */
  source: Target | null;
  /** The player's settings: Up next's "Play similar songs automatically" is `autoplay`. */
  settings?: { autoplay: boolean };
  /** The music video on show (its id), and Now playing's Song/Video switch: whether it
   * shows and which side it has picked; the height it plays at and the one asked for;
   * whether the cover gets its animated clip. */
  video?: { shown: string | null; picked: boolean; switch: boolean; height: number | null; quality: number; animatedCovers: boolean; fill: boolean };
  /** Now playing's "Play on" button: the speakers' kind, lit while the music goes to them. */
  playOn?: { glyph: string; lit: boolean; label: string };
  /** Each queue row's note: who added it to a jam, or Smart shuffle's. */
  added?: (string | null)[];
  /** Listen together's room. */
  jam?: Jam;
  /** The song version playing for a music video, or the music video for a song. */
  playingAs?: Track | null;
  /** The sleep timer: minutes left, at the song's end, or off. */
  sleep?: { minutes: number } | 'songEnd' | null;
  /** A-B repeat's stretch of the song playing, in seconds: where it starts, and where it
   * goes back from once it has an end. */
  abLoop?: { start: number; end: number | null } | null;
};

/** Listen together's room (mobile/rust/src/play.rs, `jam_json`): the code, who's in it,
 * what guests may do; the name and code typed on its page. */
export type Jam = {
  active: boolean;
  host: boolean;
  guest: boolean;
  code: string | null;
  link: string | null;
  /** Connecting, or reconnecting. */
  status: string | null;
  control: boolean;
  queue: boolean;
  order: 'added' | 'listener';
  /** Songs each guest may have waiting (5, 10, 20), or null for no limit. */
  guestWaiting: number | null;
  members: { name: string; host: boolean }[];
  people: string;
  name: string;
  codeInput: string;
  error: string | null;
};

/** `nav::Page`, as the core writes it. */
export type Page =
  | { kind: 'Home' | 'Explore' | 'Settings' | 'Transfer' | 'Jam' | 'Recap' }
  | { kind: 'Library'; id: LibTab }
  | { kind: 'Mood' | 'Search' | 'Album' | 'Playlist' | 'Artist'; id: string };
export type LibTab = 'Playlists' | 'Saved' | 'Songs' | 'Albums' | 'Artists' | 'Podcasts' | 'History' | 'Uploads' | 'Downloads';
export type NpTab = 'Lyrics' | 'UpNext' | 'Related' | 'Comments' | 'Art';

export type Shell = {
  page: Page;
  canGoBack: boolean;
  settingsOpen: boolean;
  /** The Settings category shown, or null for the list of them; and the header's title. */
  settingsTab: string | null;
  settingsTitle: string;
  npOpen: boolean;
  npTab: NpTab;
  timeLeft: boolean;
  /** Settings › Content › Show comments: Now playing has its Comments tab. */
  showComments: boolean;
  /** Counts: a new one starts the page's transition, or reloads it in place. */
  visits: number;
  refreshes: number;
};

/** A message for the snackbar; `undo`: it has an Undo (a like taken away, told to YouTube
 * Music once the toast goes). */
export type Toast = { text: string; at: number; undo?: boolean };

/** `next`, a value just parsed, with every part of it that says what `prev` already said
 * being `prev`'s own: what watches a part that didn't change (a shelf, a row) is handed the
 * very same thing again, and React leaves it as it is. Writes into `next`. */
export function share<T>(prev: unknown, next: T): T {
  if (prev === next || typeof prev !== 'object' || typeof next !== 'object' || prev === null || next === null) return next;
  const list = Array.isArray(next);
  if (Array.isArray(prev) !== list) return next;
  let same = true;
  if (list) {
    const p = prev as unknown[];
    const n = next as unknown[];
    if (p.length !== n.length) same = false;
    for (let i = 0; i < n.length; i++) {
      if (i < p.length) n[i] = share(p[i], n[i]);
      if (i >= p.length || n[i] !== p[i]) same = false;
    }
    return (same ? prev : next) as T;
  }
  const p = prev as Record<string, unknown>;
  const n = next as Record<string, unknown>;
  let count = 0;
  for (const k in n) {
    count++;
    if (!(k in p)) {
      same = false;
      continue;
    }
    n[k] = share(p[k], n[k]);
    if (n[k] !== p[k]) same = false;
  }
  if (same && Object.keys(p).length !== count) same = false;
  return (same ? prev : next) as T;
}

/** Something the core says, as last read: at which revision of the pages, and its JSON. */
type Reading<T> = { revision: number; json: string; view: T };
/** Read again at `revision`: the same JSON as before, as it mostly is, isn't even parsed. */
function reread<T>(was: Reading<T> | null | undefined, revision: number, json: string): Reading<T> {
  if (was && was.json === json) return { ...was, revision };
  return { revision, json, view: share(was?.view, JSON.parse(json) as T) };
}

/** One value React can watch: told only when it changes. */
class Store<T> {
  private subs = new Set<() => void>();
  constructor(private value: T) {}
  get = () => this.value;
  set(v: T) {
    if (v === this.value) return;
    this.value = v;
    this.subs.forEach((f) => f());
  }
  subscribe = (f: () => void) => {
    this.subs.add(f);
    return () => {
      this.subs.delete(f);
    };
  };
}

const readShell = (): Shell => share(shells?.get(), JSON.parse(YtmCore.shell()) as Shell);

const players = new Store<PlayerState | null>(null);
let shells: Store<Shell>;
const toasts = new Store<Toast | null>(null);
const revisions = new Store(0);

/** Recognize song's card (mobile/rust/src/recognizing.rs), null when there's none. */
export type RecognizeCard = {
  title: string;
  line: string;
  /** Rings out from the badge, this many a second, while it hears something. */
  pulse: number | null;
  failed: boolean;
  busy: boolean;
  /** It's the song in the player: no Play. */
  played: boolean;
  /** Explicit songs hidden: it wouldn't play. */
  playable: boolean;
  /** Play or Add to playlist was tapped: it fades away. */
  acted: boolean;
  track: Track | null;
};
const recognizeCards = new Store<RecognizeCard | null>(null);
export const useRecognize = () => useSyncExternalStore(recognizeCards.subscribe, recognizeCards.get);

/** Recognize song's button: asks for the microphone first, then starts listening, or
 * stops what's under way. */
export async function toggleRecognize() {
  if (!recognizeCards.get()?.busy) {
    const mic = PermissionsAndroid.PERMISSIONS.RECORD_AUDIO;
    const allowed = (await PermissionsAndroid.check(mic)) || (await PermissionsAndroid.request(mic)) === PermissionsAndroid.RESULTS.GRANTED;
    if (!allowed) return YtmCore.recognize(JSON.stringify({ type: 'Denied' }));
  }
  YtmCore.recognize(JSON.stringify({ type: 'Toggle' }));
}
export const recognize = (type: 'Close' | 'Play' | 'Playlist') => YtmCore.recognize(JSON.stringify({ type }));
/** Song ratings as the core has them (`content::Content::ratings_view`). */
export type Ratings = {
  signedIn: boolean;
  icons: boolean;
  dim: boolean;
  player: boolean;
  confirm: boolean;
  holdMs: number;
  rows: Record<string, 'like' | 'dislike' | 'none'>;
  heard: { track: Track; liked: boolean; disliked: boolean } | null;
};
const ratingsStore = new Store<Ratings | null>(null);
/** The rows on show, by their song: what the core asks ratings for. */
const rowsShown = new Map<string, number>();
let ratingsSoon: ReturnType<typeof setTimeout> | null = null;
/** The ratings read again, once things settle (rows come and go as a list scrolls). */
function readRatingsSoon() {
  if (ratingsSoon) return;
  ratingsSoon = setTimeout(() => {
    ratingsSoon = null;
    ratingsStore.set(share(ratingsStore.get(), JSON.parse(YtmCore.ratings([...rowsShown.keys()]))));
  }, 250);
}
/** A song's row is on show while mounted and `shown`: its rating is asked for. */
export function useRowShown(id: string, shown = true) {
  useEffect(() => {
    if (!shown) return;
    rowsShown.set(id, (rowsShown.get(id) ?? 0) + 1);
    readRatingsSoon();
    return () => {
      const n = (rowsShown.get(id) ?? 1) - 1;
      if (n > 0) rowsShown.set(id, n);
      else rowsShown.delete(id);
    };
  }, [id, shown]);
}
export const useRatings = () => useSyncExternalStore(ratingsStore.subscribe, ratingsStore.get);
/** One thing about the ratings (a row's own, a switch): what draws with it is drawn again
 * only when that changes, not at every answer about some other row. `pick` gives a plain
 * value. */
export function useRatingsOf<T extends string | number | boolean | null | undefined>(pick: (r: Ratings | null) => T): T {
  return useSyncExternalStore(ratingsStore.subscribe, () => pick(ratingsStore.get()));
}

/** Counts what changed in Settings that the app didn't ask for (a measure, a test). */
const settingsChanges = new Store(0);
const responses = new Set<(r: any) => void>();

/** The pages' new revision waiting to be read (`tellRevision`), and when the next may be. */
let revisionSoon: ReturnType<typeof setTimeout> | null = null;
let revisionNext = 0;
let revisionLatest = 0;
/** The pages changed: they're read again at once, but several answers coming together (a
 * list's pages, ratings, covers) are read as one. Reading takes as long as the page is big,
 * so the next waits twice what this one took, for the taps and the scroll in between. */
function tellRevision(revision: number) {
  revisionLatest = revision;
  if (revisionSoon) return;
  const read = () => {
    revisionSoon = null;
    const start = performance.now();
    revisions.set(revisionLatest);
    const end = performance.now();
    revisionNext = end + Math.min(400, (end - start) * 2);
  };
  const wait = revisionNext - performance.now();
  if (wait <= 0) read();
  else revisionSoon = setTimeout(read, wait);
}
/** What was just tapped shows at once, however lately the pages were read. */
function readNow() {
  revisionNext = 0;
  if (!revisionSoon) return;
  clearTimeout(revisionSoon);
  revisionSoon = null;
  tellRevision(revisionLatest);
}

/** Starts the core and listens to it: before anything draws (the look comes from it). */
export function startCore() {
  YtmCore.start('');
  shells = new Store(readShell());
  YtmCore.addListener('onCoreEvent', (e: CoreEvent) => {
    if (e.kind === 'player') {
      const p = JSON.parse(e.json);
      playerEvents.forEach((f) => f(p));
      if (p.type === 'State' || p.type === 'Settings' || p.type === 'Ratings') readRatingsSoon();
      if (p.type === 'State') {
        // The queue comes only when it changed (`Play::with_room`): it's the one it was.
        if (!p.queue) {
          const was = players.get();
          // Started again with nothing kept: the whole state asked for below is on its way.
          if (!was) return;
          p.queue = was.queue;
          p.added = was.added;
        }
        // Settings › Playback › Keep screen on, while playing.
        if (!!p.keepScreenOn !== !!players.get()?.keepScreenOn) YtmCore.keepScreenOn(!!p.keepScreenOn);
        players.set(share(players.get(), p));
        // No song any more: Now playing has nothing to show (`OpenNowPlaying` needs one).
        if (p.index == null && shells.get().npOpen) shell({ type: 'OpenNowPlaying', open: false });
      } else if (p.type === 'Toast') {
        // An Undo toast pushed aside by another: what it could take back stands.
        if (toasts.get()?.undo) act({ type: 'ToastGone' });
        toasts.set({ text: p.text, at: Date.now(), undo: !!p.undo });
      } else if (p.type === 'Frame') {
        // The core went to a page itself (a playlist just made).
        shells.set(readShell());
      } else if (p.type === 'Settings') {
        trs.clear();
        settingsChanges.set(settingsChanges.get() + 1);
      } else if (p.type === 'ToastGone') {
        if (toasts.get()?.undo) toasts.set(null);
      }
      else if (p.type === 'SaveText') saveText(p.save);
      else if (p.type === 'LyricMenu') lyricMenus.forEach((f) => f(p.items));
      else if (p.type === 'Recognize') recognizeCards.set(p.card);
    } else if (e.kind === 'openUrl') {
      // A link the core opens (Last.fm's page to allow ytm-rs): the browser has it.
      Linking.openURL(e.url).catch(() => {});
    } else if (e.kind === 'content') {
      tellRevision(e.revision);
      readRatingsSoon();
    } else if (e.kind === 'response') {
      const r = JSON.parse(e.json);
      responses.forEach((f) => f(r));
    }
  });
  // How the player stands, in case it played on while the JavaScript was away.
  player({ type: 'State' });
  // Opened with a link (a jam invite, a song, a playlist), it opens instead of last session's
  // song resuming (`deeplink::take`); one sent while the app runs opens too.
  Linking.getInitialURL()
    .then((link) => act({ type: 'Opened', link }))
    .catch(() => act({ type: 'Opened' }));
  Linking.addEventListener('url', ({ url }) => act({ type: 'OpenLink', text: url }));
  AppState.addEventListener('change', (s) => {
    if (s === 'active') return;
    YtmCore.savePlayer();
    if (s === 'background' && appIconSoon) {
      YtmCore.setAppIcon(appIconSoon.id, appIconSoon.ids);
      appIconSoon = null;
    }
  });
}

export const player = (cmd: object) => YtmCore.player(JSON.stringify(cmd));
export const request = (req: object) => YtmCore.request(JSON.stringify(req));

/** The interface's strings as the core has worded them, each asked for once: a page asks
 * for the same few hundreds of times as it's drawn. A new language starts the app again. */
const trs = new Map<string, string>();
export function tr(id: string): string {
  let s = trs.get(id);
  if (s === undefined) {
    s = YtmCore.tr(id);
    trs.set(id, s);
  }
  return s;
}

const playerEvents = new Set<(p: any) => void>();
/** What the player says, as it says it (the look listens for its own). */
export function onPlayerEvent(f: (p: any) => void) {
  playerEvents.add(f);
  return () => {
    playerEvents.delete(f);
  };
}

/** Tell the frame something; whether it did anything (Back with nowhere to go doesn't). */
export function shell(cmd: object): boolean {
  const did = YtmCore.shellCommand(JSON.stringify(cmd));
  shells.set(readShell());
  return did;
}

export const go = (page: Page) => shell({ type: 'Go', page });

/** Settings, at a category (or the list of them, `null`). */
export const openSettings = (tab: string | null) => shell({ type: 'SettingsTab', tab, open: true });

/** Something tapped on a page, as the desktop's `ui::Action` (mobile/rust/src/content.rs). */
export function act(a: object) {
  const out = byList(a) ?? JSON.parse(YtmCore.contentAct(JSON.stringify(a)));
  readNow();
  if (out.copy) YtmCore.copy(out.copy);
  // It may have gone to a page.
  shells.set(readShell());
}

/** The songs of the lists shown (`readContent`), by the name the core keeps each list under. */
const wholeLists = new WeakMap<object, string>();

/** A whole list played or shuffled, told by its name: the core has its songs, and a long
 * playlist's take a while to write out and read back. Null when it isn't one, or the core's
 * isn't the same one any more. */
function byList(a: { type?: string; tracks?: { id: string }[]; index?: number }) {
  if (a.type !== 'Play' && a.type !== 'Shuffle') return null;
  const list = a.tracks?.length ? wholeLists.get(a.tracks) : undefined;
  if (list === undefined) return null;
  const { tracks, ...rest } = a;
  const out = JSON.parse(YtmCore.contentAct(JSON.stringify({ ...rest, list, count: tracks!.length, song: tracks![a.index ?? 0]?.id })));
  return out.stale ? null : out;
}

const lyricMenus = new Set<(items: MenuItem[]) => void>();

/** A long press on a lyric line asked for its menu (copy the line, or the lyrics): `f`
 * gets its rows, as the core lists them. */
export function onLyricMenu(f: (items: MenuItem[]) => void) {
  lyricMenus.add(f);
  return () => {
    lyricMenus.delete(f);
  };
}

/** A menu row: its glyph's name, label and act; `choice` rows (a sort's) show a tick or nothing. */
export type MenuItem = { divider: true } | { glyph: string | null; label: string; act: object; choice?: boolean; value?: string; divider?: undefined };

/** A song's or a card's menu, or Now playing's seek line's, as the core lists it. */
export const menuOf = (of: MenuOf | SeekMenuOf): MenuItem[] => JSON.parse(YtmCore.menu(JSON.stringify(of)));
/** `of`'s menu kept on show (Now playing's actions): read again as the core's content
 * changes (saved, downloaded). */
export function useMenu(of: MenuOf, key: string): MenuItem[] {
  const revision = useSyncExternalStore(revisions.subscribe, revisions.get);
  // `key` names `of`, which is made anew each time it's drawn.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(() => menuOf(of), [key, revision]);
}
/** Whose menu: a song's (`queued`, its place in Up next; `row`, its row on the playlist
 * page shown; `entry`, its place in the queue, played from a playlist row; `player`, Now
 * playing's own: the song heard, with the sleep timer and the rest; `lyrics`, adding Search
 * lyrics…, for Now playing on a song: mobile/rust/src/play/lyrics.rs), or a card's. */
export type MenuOf = { track: Track; album?: string | null; queued?: number; row?: number; entry?: number; player?: true; lyrics?: boolean } | { card: Card };
/** What a long press at `secs` on Now playing's seek line can do with an A-B loop. */
export type SeekMenuOf = { player: 'loop'; secs: number };

/** Now playing's Comments panel (mobile/rust/src/comments_view.rs). */
export type CommentRow =
  | {
      kind: 'comment';
      id: string;
      thread: string;
      depth: number;
      author: string;
      avatar: string;
      published: string;
      lead: string;
      text: string;
      creator: boolean;
      hearted: boolean;
      liked: boolean;
      likes: string;
      likeAction: string | null;
      replyParams: string | null;
      prefill: string;
      toggle: { open: boolean; label: string; token: string | null } | null;
      replying: boolean;
    }
  | { kind: 'more'; token: string; depth: number; state: 'pending' | 'failed' | 'idle'; label: string };
export type Comments = {
  load: 'loading' | 'off' | 'failed' | 'ready';
  count: string;
  sortable: boolean;
  newest: boolean;
  sorting: boolean;
  signedIn: boolean;
  canCompose: boolean;
  draft: string;
  replyDraft: string;
  sending: boolean;
  note: string | null;
  rows: CommentRow[];
  texts: Record<string, string>;
};
let commentsView: { key: string; view: Comments | null } | null = null;
function readComments(): Comments | null {
  const key = `${revisions.get()}/${players.get()?.generation ?? ''}`;
  if (commentsView?.key !== key) commentsView = { key, view: share(commentsView?.view, JSON.parse(YtmCore.comments())) };
  return commentsView.view;
}
const subscribeComments = (f: () => void) => {
  const a = revisions.subscribe(f);
  const b = players.subscribe(f);
  return () => {
    a();
    b();
  };
};
/** The Comments panel, read again as the pages change. */
export const useComments = () => useSyncExternalStore(subscribeComments, readComments);
/** Something tapped or typed on the Comments panel. */
export const commentsAct = (a: object) => YtmCore.commentsAct(JSON.stringify(a));

/** Now playing's Related panel (mobile/rust/src/content/related.rs): shelves as a mood
 * page's, `text` saying why there are none yet. */
export type Related = { load: 'loading' | 'empty' | 'failed' | 'ready'; text: string | null; retry: string; shelves: { key: string; title: string; strapline?: string | null; strapThumb?: string | null; cards?: Card[]; tracks?: Track[] }[] };
let relatedView: { key: string; view: Related | null } | null = null;
function readRelated(): Related | null {
  const key = `${revisions.get()}/${players.get()?.generation ?? ''}`;
  if (relatedView?.key !== key) relatedView = { key, view: share(relatedView?.view, JSON.parse(YtmCore.related())) };
  return relatedView.view;
}
/** The Related panel, asked for as the song changes and read again as the pages change. */
export const useRelated = () => useSyncExternalStore(subscribeComments, readRelated);
export const relatedRetry = () => YtmCore.relatedRetry();

/** Up next's "Playing from playlist" and its name, which opens it (`App::playing_from`). */
export type PlayingFrom = { label: string; name: string; target: Target; liked: boolean };
let playingFromView: { key: string; view: PlayingFrom | null } | null = null;
function readPlayingFrom(): PlayingFrom | null {
  const p = players.get();
  const key = `${revisions.get()}/${p?.generation ?? ''}/${p?.index ?? ''}/${JSON.stringify(p?.source ?? null)}`;
  if (playingFromView?.key !== key) playingFromView = { key, view: share(playingFromView?.view, JSON.parse(YtmCore.playingFrom())) };
  return playingFromView.view;
}
/** What the queue plays from, read again as the pages and the player change. */
export const usePlayingFrom = () => useSyncExternalStore(subscribeComments, readPlayingFrom);

/** The search box's suggestions (`shell::suggestions`): search terms, a past search with
 * the token that removes it from the account's history, `bold` the typed part that starts
 * each; then the songs, videos, artists and albums the words most likely mean. */
/** `link`, in place of the rest: what picking the link in the box does, its song once known. */
export type Suggestions = {
  terms: { text: string; bold: number; forget: string | null }[];
  hits: { card: Card; line: string }[];
  link?: { card: Card; line: string } | { icon: string; label: string; line: string | null };
};
let suggestionsView: { key: string; view: Suggestions } | null = null;
function readSuggestions(text: string): Suggestions {
  const key = `${revisions.get()}/${text}`;
  if (suggestionsView?.key !== key) suggestionsView = { key, view: share(suggestionsView?.view, JSON.parse(YtmCore.suggestions(text))) };
  return suggestionsView.view;
}
/** The suggestions for what's typed, read again as the pages change. */
export const useSuggestions = (text: string) => useSyncExternalStore(revisions.subscribe, () => readSuggestions(text));
/** Ask for the suggestions for what's typed. */
export const suggest = (text: string) => YtmCore.suggest(text);

/** "Play on" (mobile/rust/src/play_on.rs): this phone, and speakers on the network. */
export type PlayOnSpeaker = { id: string; name: string; kind: string; glyph: string; picked: boolean; connecting: boolean; failed: string | null };
export type PlayOn = {
  phone: { label: string; glyph: string; picked: boolean };
  network: string;
  switch: { label: string; glyph: string; on: boolean };
  speakers: PlayOnSpeaker[];
  note: { text: string; looking: boolean } | null;
};
/** Reads "Play on" afresh; `opened`, it's just been opened and speakers are looked for again. */
export const readPlayOn = (opened: boolean): PlayOn => JSON.parse(YtmCore.playOn(opened));

/** The Spotify transfer's page (mobile/rust/src/transfer_view.rs), read again as the pages change. */
let transferView: Reading<any> | null = null;
function readTransfer(): any {
  const revision = revisions.get();
  if (transferView?.revision !== revision) transferView = reread(transferView, revision, YtmCore.transfer());
  return transferView.view;
}
export const useTransfer = () => useSyncExternalStore(revisions.subscribe, readTransfer);
/** Something tapped or typed on the transfer's page. */
export function transferAct(a: object) {
  const out = JSON.parse(YtmCore.transferAct(JSON.stringify(a)));
  if (out.copy) YtmCore.copy(out.copy);
  // It may have gone to a page, or to Settings.
  shells.set(readShell());
}
/** The card that follows the transfer above the player (`transfer::sidebar_card`), or null. */
export type TransferCard = { title: string; status: string; frac: number; review: boolean; /** With no transfer: a synced playlist that needs a look (`synced_card`). */ synced?: boolean };
let cardView: Reading<TransferCard | null> | null = null;
function readCard(): TransferCard | null {
  const revision = revisions.get();
  if (cardView?.revision !== revision) cardView = reread(cardView, revision, YtmCore.transferCard());
  return cardView.view;
}
export const useTransferCard = () => useSyncExternalStore(revisions.subscribe, readCard);
/** The banner over the search page while a transfer's match is chosen there, or null. */
export type TransferPick = { heading: string; song: string; thumbs: Thumb[]; hint: string; back: string };
let pickView: Reading<TransferPick | null> | null = null;
function readPick(): TransferPick | null {
  const revision = revisions.get();
  if (pickView?.revision !== revision) pickView = reread(pickView, revision, YtmCore.transferPick());
  return pickView.view;
}
export const useTransferPick = () => useSyncExternalStore(revisions.subscribe, readPick);
/** A song tapped on the search page while choosing a match: it becomes the match. */
export function transferUsePick(t: Track) {
  YtmCore.transferUsePick(JSON.stringify(t));
  shells.set(readShell());
}

/** Settings as the core lays it out (mobile/rust/src/settings.rs). */
/** A colour beside a control, its own setting (`key`). */
export type Swatch = { color: string; key: string; name: string };
export type ThemeCard = { id: string; name: string; byline: string; cover: boolean; selected: boolean };
export type SettingControl =
  | { kind: 'toggle'; on: boolean; swatch?: Swatch }
  | { kind: 'choice'; value: string; label: string; options: { value: string; label: string }[]; width: number; swatch?: Swatch }
  | { kind: 'stepper'; label: string; more: boolean; less: boolean; moreTip: string; lessTip: string }
  | { kind: 'themes'; cards: ThemeCard[] }
  | { kind: 'eq'; gains: number[]; curve: number[]; max: number; labels: string[]; freqs: string[] }
  | { kind: 'source'; on: boolean; sync: string; up: boolean; down: boolean; tip: string | null; upTip: string; downTip: string }
  | { kind: 'slider'; value: number; min: number; max: number; step: number; fillFrom: number | null; home: number | null; label: string; lo: string; hi: string; labels: string[] }
  | { kind: 'pills'; pills: { label: string; glyph: string | null; primary: boolean; act: string }[] }
  | {
      kind: 'field';
      label: string;
      value: string;
      hint: string;
      /** What Enter sets (true), a Save pill and a note beside it, a link under it. */
      submit?: string;
      save?: { label: string; primary: boolean; key: string };
      note?: string;
      link?: { label: string; url: string };
    }
  | { kind: 'error' }
  | { kind: 'signoff'; icon: string }
  | { kind: 'appicons'; tiles: { id: string; name: string; selected: boolean }[] }
  | { kind: 'busy' }
  | { kind: 'playOn'; label: string }
  /** Sign in with cookies: a pill that opens a sheet to paste them in (ui/CookieSheet.tsx). */
  | { kind: 'cookies'; label: string; title: string; instructions: string; hint: string; submit: string }
  | { kind: 'none' };
export type SettingRow = { key: string; title: string; desc: string | null; enabled: boolean; control: SettingControl; badge?: 'spotify' | null };
export type SettingSection = { title: string; heading: boolean; value: string | null; note: string | null; rows: SettingRow[]; below: string | null };
export type SettingsTabRow = { id: string; label: string; icon: { glyph: string } };
export type SettingsView =
  | { kind: 'list'; groups: { title: string; tabs: SettingsTabRow[] }[]; restart: string[] }
  | { kind: 'page'; tab: string; title: string; sections: SettingSection[]; restart: string[] }
  | { kind: 'search'; noMatch: string; sections: SettingSection[]; restart: string[] };

let settingsCache: { key: string; view: SettingsView } | null = null;
function readSettings(tab: string | null, query: string): SettingsView {
  const key = `${revisions.get()}/${settingsChanges.get()}/${players.get()?.index ?? ''}/${tab}/${query}`;
  if (settingsCache?.key !== key) settingsCache = { key, view: share(settingsCache?.view, JSON.parse(YtmCore.settingsView(tab, query))) };
  return settingsCache.view;
}
const subscribeSettings = (f: () => void) => {
  const a = revisions.subscribe(f);
  const b = settingsChanges.subscribe(f);
  const c = players.subscribe(f);
  return () => {
    a();
    b();
    c();
  };
};
/** Settings at `tab` (null: the categories), or what `query` finds. */
export const useSettings = (tab: string | null, query: string) => useSyncExternalStore(subscribeSettings, () => readSettings(tab, query));

let appIconSoon: { id: string; ids: string[] } | null = null;

/** A setting changed (a row's key, its new value or a pill's act). */
/** A file the core made (a playlist's Export, the settings file), saved where the person
 * picks in Android's own save dialog; how it went goes back to the core as `back`, for
 * its toast. Backed out of, nothing is said. */
export type SaveText = { name: string; mime: string; text: string; back: object };
export function saveText(s: SaveText) {
  YtmCore.saveTextDocument(s.name, s.mime, s.text).then(
    (ok) => ok && act({ ...s.back, ok: true }),
    (e) => act({ ...s.back, ok: false, error: String(e?.message ?? e) }),
  );
}

export function setSetting(key: string, value: unknown) {
  const out = JSON.parse(YtmCore.settingsSet(key, JSON.stringify(value)));
  if (out.copy) YtmCore.copy(out.copy);
  if (out.saveText) saveText(out.saveText);
  // A file to bring in (the settings file): its copy goes back as `key`'s value.
  if (out.pickFile) {
    const { mime, key: then } = out.pickFile as { mime: string[]; key: string };
    getDocumentAsync({ type: mime, copyToCacheDirectory: true })
      .then((r) => {
        const uri = !r.canceled && r.assets?.[0]?.uri;
        if (uri) setSetting(then, uri);
      })
      .catch(() => {});
  }
  if (out.toast) toasts.set({ text: out.toast, at: Date.now() });
  if (out.restart) YtmCore.restart();
  // The launcher's icon switches once the app is in the background: Android closes the
  // app when the icon it was opened from goes.
  if (out.appIcon) appIconSoon = { id: out.appIcon, ids: out.appIcons };
  trs.clear();
  settingsChanges.set(settingsChanges.get() + 1);
  readRatingsSoon();
  // What a page shows may have changed with it (Song info, podcasts).
  shells.set(readShell());
}

export type PageState = {
  loading: boolean;
  failed: boolean;
  offline: boolean;
  signedIn: boolean;
  /** The tab over a search's results: all of YouTube Music, your library or your uploads. */
  scope?: SearchScope | null;
};
export type SearchScope = 'Everywhere' | 'Library' | 'Uploads';
export type Content<T> = { state: PageState; data: T | null };

/** What `page` shows now, read again whenever the core says the pages changed. */
export function useContent<T = any>(page: Page): Content<T> {
  const key = JSON.stringify(page);
  return useSyncExternalStore(revisions.subscribe, () => readContent(key));
}

/** Each page's view, read once per revision of the pages: the same one again when the
 * page isn't what changed, and what did change of it keeping the rest (`share`). */
const views = new Map<string, Reading<Content<any>>>();
function readContent(key: string): Content<any> {
  const revision = revisions.get();
  let v = views.get(key);
  if (!v || v.revision !== revision) {
    v = reread(v, revision, YtmCore.content(key));
    const data = v.view.data;
    if (data?.list && data.tracks) wholeLists.set(data.tracks, data.list);
    views.delete(key);
    views.set(key, v);
    // The pages shown lately, no more.
    if (views.size > 16) views.delete(views.keys().next().value!);
  }
  return v.view;
}

/** The account (mobile/rust/src/content.rs, `account`): signed in, the sign-in page open,
 * its name and picture. */
export type Account = { signedIn: boolean; signingIn: boolean; name: string | null; avatar: string | null };

let accountView: Reading<Account> | null = null;
function readAccount(): Account {
  const revision = revisions.get();
  if (!accountView || accountView.revision !== revision) accountView = reread(accountView, revision, YtmCore.account());
  return accountView.view;
}
export const useAccount = () => useSyncExternalStore(revisions.subscribe, readAccount);

/** A playlist's row in Add to playlist: `tick` "on" (it has the song: a tap takes it out),
 * "stays" (added here), "off", or "unknown" while YouTube Music is asked. */
export type PickRow = { id: string; title: string; sub?: string; thumbs: Thumb[]; tick: 'on' | 'stays' | 'off' | 'unknown' };
/** The dialog open over the pages (mobile/rust/src/content.rs, `dialog_view`). */
export type Dialog =
  | null
  | { kind: 'NewPlaylist' }
  | { kind: 'PickPlaylist'; rows: PickRow[]; empty: boolean }
  | { kind: 'Confirm'; title: string; body: string; ok: string; name: string; act: object; danger?: boolean; middle?: { label: string; act: object } }
  | { kind: 'SongInfo'; title: string; artists: string; duration: string | null; credits: Credit[] | 'none' | 'loading' | 'failed' }
  /** Edit playlist: `picked`, a picture picked to replace the cover (a `file://` URL);
   * `removed`, back to YouTube Music's own once saved. */
  | { kind: 'EditPlaylist'; title: string; description: string; thumbs: Thumb[]; picked: string | null; removed: boolean }
  | Collaborate;
/** Collaborate: loading, then its switches, whether there's an invite link to copy, and
 * who has joined; `confirmOff` asks before turning it off. */
export type Collaborate =
  | { kind: 'Collaborate'; loading: true }
  | { kind: 'Collaborate'; loading: false; busy: boolean; confirmOff: boolean; on: boolean; allowNew: boolean; allowDesc: string; invite: boolean; collaborators: string[] };
/** A credited role on Song info, and who it credits. */
export type Credit = { role: string; names: string[] };

let dialogView: (Reading<Dialog> & { query: string }) | null = null;
function readDialog(query: string): Dialog {
  const revision = revisions.get();
  if (!dialogView || dialogView.revision !== revision || dialogView.query !== query) dialogView = { ...reread(dialogView, revision, YtmCore.dialog(query)), query };
  return dialogView.view;
}
/** The dialog open, its playlists the ones `query` finds. */
export const useDialog = (query: string) => useSyncExternalStore(revisions.subscribe, () => readDialog(query));

export const usePlayer = () => useSyncExternalStore(players.subscribe, players.get);
/** The player as it stands now, for what's done on a tap. */
export const getPlayer = () => players.get();
/** One thing about the player (whether this row's song is the one playing): what draws
 * with it is drawn again only when that changes, not whenever the player says anything.
 * `pick` gives a plain value. */
export function usePlayerOf<T extends string | number | boolean | null | undefined>(pick: (p: PlayerState | null) => T): T {
  return useSyncExternalStore(players.subscribe, () => pick(players.get()));
}
export const useShell = () => useSyncExternalStore(shells.subscribe, shells.get);
export const useToast = () => useSyncExternalStore(toasts.subscribe, toasts.get);
/** The toast went (its time ran out): an Undo it had is gone, and the core is told. */
export function dismissToast() {
  const was = toasts.get();
  toasts.set(null);
  if (was?.undo) act({ type: 'ToastGone' });
}
/** The toast's Undo. */
export function undoToast() {
  toasts.set(null);
  act({ type: 'Undo' });
}

/** The song now playing. */
export function useCurrent(): Track | undefined {
  const p = usePlayer();
  return p?.index != null ? p.queue[p.index] : undefined;
}

/** Backend answers, while mounted. */
export function useResponses(f: (r: any) => void) {
  useEffect(() => {
    responses.add(f);
    return () => {
      responses.delete(f);
    };
  }, [f]);
}

export type Position = { pos: number; total: number; playing: boolean; buffering: boolean };

/** Where the song is, for the time beside a line: read twice a second while `on`; otherwise
 * it's only how long the song is, and where it was some time ago. The line itself goes on
 * without the JavaScript (`SongLine`). `px`: something drawn here moves along a line that
 * many screen pixels long, and it's read as often as the line gains one. */
export function usePosition(on: boolean, px?: number): Position {
  const [p, setP] = useState<Position>(() => JSON.parse(YtmCore.position()));
  const state = usePlayer();
  const every = !on ? 2000 : px && p.total > 0 ? Math.round(Math.min(500, Math.max(33, (p.total * 1000) / px))) : 500;
  // Paused, nothing goes on, and what changes the song says so.
  const reads = on || !!state?.playing;
  useEffect(() => {
    const read = () => setP((was) => share(was, JSON.parse(YtmCore.position())));
    const first = setTimeout(read, 0);
    // A song's length can come some time after the song.
    const again = on ? read : () => setP((was) => ((now: Position) => (now.total === was.total ? was : now))(JSON.parse(YtmCore.position())));
    const id = reads ? setInterval(again, every) : undefined;
    return () => {
      clearTimeout(first);
      clearInterval(id);
    };
  }, [on, reads, state, every]);
  return p;
}

export type Insets = { top: number; bottom: number; left: number; right: number };

/** What the system's bars cover of the edge-to-edge window, in dp: read again when the
 * window changes (turned, resized) and in case the first read came before Android said. */
export function useInsets(): Insets {
  const [insets, setInsets] = useState<Insets>(() => YtmCore.insets());
  useEffect(() => {
    const read = () =>
      setInsets((was) => {
        const now = YtmCore.insets();
        return now.top === was.top && now.bottom === was.bottom && now.left === was.left && now.right === was.right ? was : now;
      });
    const later = [100, 500, 1500].map((ms) => setTimeout(read, ms));
    const dim = Dimensions.addEventListener('change', () => setTimeout(read, 50));
    const app = AppState.addEventListener('change', (s) => s === 'active' && read());
    // A navigation bar showing later than all those (the app started behind the lock
    // screen, say) says so itself.
    const changed = YtmCore.addListener('onInsets', read);
    return () => {
      later.forEach(clearTimeout);
      dim.remove();
      app.remove();
      changed.remove();
    };
  }, []);
  return insets;
}
