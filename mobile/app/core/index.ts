// What the screens read of the core: the player (mobile/rust/src/play.rs), the app's
// frame (mobile/rust/src/shell.rs), where the song is, and what the player has to say.
// The core decides; this only keeps its last word where React can watch it.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { AppState, Dimensions } from 'react-native';
import YtmCore, { type CoreEvent } from '../modules/ytm-core';

export type Thumb = { url: string; width: number; height: number };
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

export type Toast = { text: string; at: number };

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
      } else if (p.type === 'Toast') toasts.set({ text: p.text, at: Date.now() });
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

export const usePlayer = () => useSyncExternalStore(players.subscribe, players.get);
export const useShell = () => useSyncExternalStore(shells.subscribe, shells.get);
export const useToast = () => useSyncExternalStore(toasts.subscribe, toasts.get);
export const dismissToast = () => toasts.set(null);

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
    setP(JSON.parse(YtmCore.position()));
    if (!on) return;
    const id = setInterval(() => setP(JSON.parse(YtmCore.position())), 33);
    return () => clearInterval(id);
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
