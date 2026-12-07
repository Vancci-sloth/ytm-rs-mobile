// What the screens read of the core: the player (mobile/rust/src/play.rs), the app's
// frame (mobile/rust/src/shell.rs), where the song is, and what the player has to say.
// The core decides; this only keeps its last word where React can watch it.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { AppState, Dimensions } from 'react-native';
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
  track_nr?: number | null;
  plays?: number | null;
  /** Added by the core for rows: the plays as the desktop words them. */
  playsText?: string;
  /** An album's row: its number in the album. */
  number?: number;
  /** An album's row by the album's own artists: no byline. */
  albumArtists?: boolean;
};

export type PlayerState = {
  queue: Track[];
  index: number | null;
  generation: number;
  playing: boolean;
  buffering: boolean;
  shuffled: boolean;
  repeat: 'off' | 'all' | 'one';
  cover: { id?: string; accent: string; brightness: number } | null;
  /** The album, playlist or artist playing, while the song playing is one of it. */
  source: Target | null;
};

/** `nav::Page`, as the core writes it. */
export type Page =
  | { kind: 'Home' | 'Explore' | 'Settings' | 'Transfer' | 'Jam' }
  | { kind: 'Library'; id: LibTab }
  | { kind: 'Mood' | 'Search' | 'Album' | 'Playlist' | 'Artist'; id: string };
export type LibTab = 'Playlists' | 'Saved' | 'Songs' | 'Albums' | 'Artists' | 'Podcasts' | 'History' | 'Uploads' | 'Downloads';
export type NpTab = 'Lyrics' | 'UpNext' | 'Related' | 'Comments' | 'Art';

export type Shell = {
  page: Page;
  canGoBack: boolean;
  settingsOpen: boolean;
  npOpen: boolean;
  npTab: NpTab;
  timeLeft: boolean;
  /** Counts: a new one starts the page's transition, or reloads it in place. */
  visits: number;
  refreshes: number;
};

/** A message for the snackbar; `undo`: it has an Undo (a like taken away, told to YouTube
 * Music once the toast goes). */
export type Toast = { text: string; at: number; undo?: boolean };

/** One value React can watch. */
class Store<T> {
  private subs = new Set<() => void>();
  constructor(private value: T) {}
  get = () => this.value;
  set(v: T) {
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

const readShell = (): Shell => JSON.parse(YtmCore.shell());

const players = new Store<PlayerState | null>(null);
let shells: Store<Shell>;
const toasts = new Store<Toast | null>(null);
const revisions = new Store(0);
const responses = new Set<(r: any) => void>();

/** Starts the core and listens to it: before anything draws (the look comes from it). */
export function startCore() {
  YtmCore.start('');
  shells = new Store(readShell());
  YtmCore.addListener('onCoreEvent', (e: CoreEvent) => {
    if (e.kind === 'player') {
      const p = JSON.parse(e.json);
      if (p.type === 'State') {
        players.set(p);
        // No song any more: Now playing has nothing to show (`OpenNowPlaying` needs one).
        if (p.index == null && shells.get().npOpen) shell({ type: 'OpenNowPlaying', open: false });
      } else if (p.type === 'Toast') {
        // An Undo toast pushed aside by another: what it could take back stands.
        if (toasts.get()?.undo) act({ type: 'ToastGone' });
        toasts.set({ text: p.text, at: Date.now(), undo: !!p.undo });
      } else if (p.type === 'Frame') {
        // The core went to a page itself (a playlist just made).
        shells.set(readShell());
      } else if (p.type === 'ToastGone') {
        if (toasts.get()?.undo) toasts.set(null);
      }
      else if (p.type === 'LyricMenu') lyricMenus.forEach((f) => f(p.items));
    } else if (e.kind === 'content') {
      revisions.set(e.revision);
    } else if (e.kind === 'response') {
      const r = JSON.parse(e.json);
      responses.forEach((f) => f(r));
    }
  });
  // How the player stands, in case it played on while the JavaScript was away.
  player({ type: 'State' });
  AppState.addEventListener('change', (s) => s !== 'active' && YtmCore.savePlayer());
}

export const player = (cmd: object) => YtmCore.player(JSON.stringify(cmd));
export const request = (req: object) => YtmCore.request(JSON.stringify(req));
export const tr = (id: string) => YtmCore.tr(id);

/** Tell the frame something; whether it did anything (Back with nowhere to go doesn't). */
export function shell(cmd: object): boolean {
  const did = YtmCore.shellCommand(JSON.stringify(cmd));
  shells.set(readShell());
  return did;
}

export const go = (page: Page) => shell({ type: 'Go', page });

/** Something tapped on a page, as the desktop's `ui::Action` (mobile/rust/src/content.rs). */
export function act(a: object) {
  const out = JSON.parse(YtmCore.contentAct(JSON.stringify(a)));
  if (out.copy) YtmCore.copy(out.copy);
  // It may have gone to a page.
  shells.set(readShell());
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
export type MenuItem = { divider: true } | { glyph: string | null; label: string; act: object; choice?: boolean; divider?: undefined };

/** A song's or a card's menu, as the core lists it. */
export const menuOf = (of: { track: Track; album?: string | null } | { card: Card }): MenuItem[] => JSON.parse(YtmCore.menu(JSON.stringify(of)));

export type PageState = { loading: boolean; failed: boolean; offline: boolean; signedIn: boolean };
export type Content<T> = { state: PageState; data: T | null; revision: number };

/** What `page` shows now, read again whenever the core says the pages changed. */
export function useContent<T = any>(page: Page): Content<T> {
  const key = JSON.stringify(page);
  return useSyncExternalStore(revisions.subscribe, () => readContent(key));
}

/** Each page's view, read once per revision of the pages. */
const views = new Map<string, { revision: number; view: Content<any> }>();
function readContent(key: string): Content<any> {
  const revision = revisions.get();
  let v = views.get(key);
  if (!v || v.revision !== revision) {
    v = { revision, view: JSON.parse(YtmCore.content(key)) };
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

let accountView: { revision: number; view: Account } | null = null;
function readAccount(): Account {
  const revision = revisions.get();
  if (!accountView || accountView.revision !== revision) accountView = { revision, view: JSON.parse(YtmCore.account()) };
  return accountView.view;
}
export const useAccount = () => useSyncExternalStore(revisions.subscribe, readAccount);

/** A playlist's row in Add to playlist: `tick` "on" (it has the song: a tap takes it out),
 * "stays" (added here), "off", or "unknown" while YouTube Music is asked. */
export type PickRow = { id: string; title: string; thumbs: Thumb[]; tick: 'on' | 'stays' | 'off' | 'unknown' };
/** The dialog open over the pages (mobile/rust/src/content.rs, `dialog_view`). */
export type Dialog = null | { kind: 'NewPlaylist' } | { kind: 'PickPlaylist'; rows: PickRow[]; empty: boolean };

let dialogView: { revision: number; query: string; view: Dialog } | null = null;
function readDialog(query: string): Dialog {
  const revision = revisions.get();
  if (!dialogView || dialogView.revision !== revision || dialogView.query !== query) dialogView = { revision, query, view: JSON.parse(YtmCore.dialog(query)) };
  return dialogView.view;
}
/** The dialog open, its playlists the ones `query` finds. */
export const useDialog = (query: string) => useSyncExternalStore(revisions.subscribe, () => readDialog(query));

export const usePlayer = () => useSyncExternalStore(players.subscribe, players.get);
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

/** Where the song is, read about 30 times a second while `on` (the desktop bar repaints
 * at that rate while playing); once otherwise. */
export function usePosition(on: boolean): Position {
  const [p, setP] = useState<Position>(() => JSON.parse(YtmCore.position()));
  const state = usePlayer();
  useEffect(() => {
    const read = () => setP(JSON.parse(YtmCore.position()));
    const first = setTimeout(read, 0);
    const id = on ? setInterval(read, 33) : undefined;
    return () => {
      clearTimeout(first);
      clearInterval(id);
    };
  }, [on, state]);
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
    return () => {
      later.forEach(clearTimeout);
      dim.remove();
      app.remove();
    };
  }, []);
  return insets;
}
